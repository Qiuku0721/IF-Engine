//! One writable local world. At most eight requests (including unread replies)
//! can be outstanding. No waits on the render path, including during disk I/O.
use super::*;
use std::{
    path::PathBuf,
    sync::{Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

const CAPACITY: usize = 8;
pub enum MapJob {
    Order(Box<StrategyOrder>, String),
    Advance(u32),
    Pulse(u8, u64),
    Cycle,
    Save,
    Load(PathBuf),
}
pub enum MapOutcome {
    Order(String, Option<Ticket>),
    Advanced,
    Idle,
    Switched,
    Saved,
    Loaded,
}
pub struct MapReply {
    pub result: Result<MapOutcome>,
    pub snapshot: Option<(MapHost, MapView)>,
    pub sent: Instant,
    pub spent: Duration,
}
struct Request {
    job: MapJob,
    seat: SeatId,
    tick: u64,
    sent: Instant,
}
pub struct MapWorker {
    tx: Option<mpsc::SyncSender<Request>>,
    rx: Mutex<mpsc::Receiver<MapReply>>,
    thread: Option<thread::JoinHandle<()>>,
    outstanding: usize,
}
impl MapHost {
    fn snapshot(&self) -> Result<Self> {
        let Runtime::Clock(clock) = &self.engine else {
            return Err("expected local clock".into());
        };
        Ok(Self {
            seat: self.seat,
            content: self.content.clone(),
            engine: Runtime::Snapshot {
                engine: Box::new(clock.engine().clone()),
                pending: clock.pending(),
                tickets: clock.tickets().rev().cloned().collect(),
                next: clock.next_request()?,
            },
        })
    }
    fn execute(&mut self, request: Request, path: &Path, autosave: bool) -> Result<MapOutcome> {
        let before = self.tick();
        let mut result = match request.job {
            MapJob::Order(order, label) => {
                if self.seat != request.seat || before != request.tick {
                    return Err("stale map selection".into());
                }
                self.submit(*order).map(|t| MapOutcome::Order(label, t))
            }
            MapJob::Advance(hours) => self.step(hours).map(|_| MapOutcome::Advanced),
            MapJob::Pulse(speed, now) => self.pulse(speed, now).map(|_| {
                if self.tick() == before {
                    MapOutcome::Idle
                } else {
                    MapOutcome::Advanced
                }
            }),
            MapJob::Cycle => {
                self.cycle();
                Ok(MapOutcome::Switched)
            }
            MapJob::Save => self.save(path).map(|_| MapOutcome::Saved),
            MapJob::Load(file) => self.load(&file).map(|_| MapOutcome::Loaded),
        };
        // A day jump may stop early at a mandatory decision.
        if autosave
            && self.tick() / 24 > before / 24
            && matches!(result, Ok(MapOutcome::Advanced) | Err(_))
            && let Err(e) = self.save(&path.with_extension("auto.json"))
        {
            result = Err(format!("autosave: {e}"));
        }
        result
    }
}
impl MapWorker {
    pub fn start(host: &mut MapHost, path: PathBuf, autosave: bool) -> Result<Self> {
        Self::spawn(host, path, autosave, Duration::ZERO, None)
    }
    /// Controlled latency for the hidden graphical responsiveness probe only.
    pub fn probe(
        host: &mut MapHost,
        path: PathBuf,
        delay: Duration,
        threads: usize,
    ) -> Result<Self> {
        let pool = if threads == 0 {
            None
        } else {
            Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .map_err(|e| e.to_string())?,
            )
        };
        Self::spawn(host, path, true, delay, pool)
    }
    fn spawn(
        host: &mut MapHost,
        path: PathBuf,
        autosave: bool,
        delay: Duration,
        pool: Option<rayon::ThreadPool>,
    ) -> Result<Self> {
        let (tx, requests) = mpsc::sync_channel::<Request>(CAPACITY);
        let (replies, rx) = mpsc::sync_channel(CAPACITY);
        let initial = host.snapshot()?;
        let mut world = std::mem::replace(host, initial);
        let handle = thread::Builder::new()
            .name("strategy-simulation".into())
            .spawn(move || {
                for request in requests {
                    let sent = request.sent;
                    let start = Instant::now();
                    if !delay.is_zero() && matches!(request.job, MapJob::Advance(_) | MapJob::Save)
                    {
                        thread::sleep(delay);
                    }
                    let mut result = if let Some(pool) = &pool {
                        if let Runtime::Clock(c) = &mut world.engine {
                            c.set_execution(game_sim::Execution::Parallel);
                        }
                        pool.install(|| world.execute(request, &path, autosave))
                    } else {
                        world.execute(request, &path, autosave)
                    };
                    let snapshot = if matches!(result, Ok(MapOutcome::Idle | MapOutcome::Saved)) {
                        None
                    } else {
                        match world.snapshot().and_then(|h| Ok((h, world.view()?))) {
                            Ok(pair) => Some(pair),
                            Err(e) => {
                                result = Err(e);
                                None
                            }
                        }
                    };
                    if replies
                        .send(MapReply {
                            result,
                            snapshot,
                            sent,
                            spent: start.elapsed(),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            tx: Some(tx),
            rx: Mutex::new(rx),
            thread: Some(handle),
            outstanding: 0,
        })
    }
    pub fn busy(&self) -> bool {
        self.outstanding > 0
    }
    pub fn send(&mut self, display: &MapHost, job: MapJob) -> Result<()> {
        if self.outstanding >= CAPACITY {
            return Err("map queue full".into());
        }
        self.tx
            .as_ref()
            .unwrap()
            .try_send(Request {
                job,
                seat: display.seat,
                tick: display.tick(),
                sent: Instant::now(),
            })
            .map_err(|e| e.to_string())?;
        self.outstanding += 1;
        Ok(())
    }
    pub fn poll(&mut self) -> Result<Option<MapReply>> {
        match self.rx.get_mut().unwrap().try_recv() {
            Ok(reply) => {
                self.outstanding -= 1;
                Ok(Some(reply))
            }
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err("simulation worker disconnected".into()),
        }
    }
}
impl Drop for MapWorker {
    fn drop(&mut self) {
        // Every accepted job has a reserved reply slot. Drain accepted saves on exit.
        self.tx.take();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn start(name: &str) -> (MapHost, MapWorker, PathBuf) {
        let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.relief");
        let content = game_content::load_packs(&[pack]).unwrap();
        let mut host = MapHost::open_campaign(content, "tide:north", None).unwrap();
        let path = std::env::temp_dir().join(format!("if-{name}-{}.json", std::process::id()));
        let worker = MapWorker::start(&mut host, path.clone(), false).unwrap();
        (host, worker, path)
    }
    fn receive(worker: &mut MapWorker) -> MapReply {
        let start = Instant::now();
        loop {
            if let Some(r) = worker.poll().unwrap() {
                return r;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(1));
        }
    }
    fn order(display: &MapHost) -> MapJob {
        MapJob::Order(
            Box::new(StrategyOrder::Repair(
                display.region("earth:r_fra").unwrap(),
                3000,
            )),
            "repair".into(),
        )
    }
    #[test]
    fn bounded_fifo_drains_accepted_save_on_shutdown() {
        let (mut display, mut worker, path) = start("worker-drain");
        assert!(display.step(1).is_err());
        assert!(display.save(&path).is_err());
        for _ in 0..CAPACITY - 1 {
            worker.send(&display, order(&display)).unwrap();
        }
        worker.send(&display, MapJob::Save).unwrap();
        assert!(worker.send(&display, MapJob::Advance(1)).is_err());
        drop(worker);
        let mut loaded =
            MapHost::open_campaign(display.definitions().clone(), "tide:north", Some(&path))
                .unwrap();
        assert_eq!((loaded.tick(), loaded.pending()), (0, CAPACITY - 1));
        loaded.step(1).unwrap();
        assert!(
            loaded
                .tickets()
                .iter()
                .all(|t| t.receipt.unwrap().tick == 0)
        );
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn stale_orders_and_failed_load_leave_the_last_confirmed_world_intact() {
        let (display, mut worker, path) = start("worker-errors");
        worker.send(&display, MapJob::Advance(1)).unwrap();
        worker.send(&display, order(&display)).unwrap();
        worker.send(&display, MapJob::Cycle).unwrap();
        worker.send(&display, order(&display)).unwrap();
        worker.send(&display, MapJob::Load(path)).unwrap();
        let step = receive(&mut worker);
        assert_eq!(step.snapshot.unwrap().1.tick, 1);
        assert!(receive(&mut worker).result.is_err());
        let (south, view) = receive(&mut worker).snapshot.unwrap();
        assert_eq!(view.seat, "tide:south");
        for _ in 0..2 {
            let r = receive(&mut worker);
            assert!(r.result.is_err());
            assert_eq!(r.snapshot.unwrap().1, view);
        }
        assert_eq!(south.pending(), 0);
        assert_eq!(display.tick(), 0);
        worker.send(&south, MapJob::Pulse(4, 100)).unwrap();
        assert!(matches!(receive(&mut worker).result, Ok(MapOutcome::Idle)));
        worker.send(&south, MapJob::Pulse(4, 350)).unwrap();
        assert_eq!(receive(&mut worker).snapshot.unwrap().1.tick, 2);
        assert!(!worker.busy());
    }
}
