//! Render frames never wait for the local clock or a disk operation.
use super::*;
use game_session::map_view::{MapOutcome, MapReply, MapWorker, StrategyOrder};
use std::time::Duration;

pub(super) struct Driver {
    worker: MapWorker,
    speed: u8,
    due: u64,
    barrier: bool,
    failed: bool,
    probe: Option<Probe>,
}
impl Board {
    pub(super) fn start_worker(&mut self) {
        let g = &mut self.games[self.current];
        let probe = std::env::args().nth(1).as_deref() == Some("campaign-thread-probe");
        let worker = if probe {
            let ms = std::env::var("IF_WORKER_DELAY_MS")
                .unwrap_or_default()
                .parse::<u64>()
                .unwrap_or(0);
            let threads = std::env::var("IF_WORKER_THREADS")
                .unwrap_or_default()
                .parse::<usize>()
                .unwrap_or(0);
            if ms == 0 && threads == 0 {
                MapWorker::start(&mut g.host, g.save.clone(), true)
            } else {
                MapWorker::probe(
                    &mut g.host,
                    g.save.clone(),
                    Duration::from_millis(ms),
                    threads,
                )
            }
        } else {
            MapWorker::start(&mut g.host, g.save.clone(), self.autosave)
        }
        .expect("start local simulation");
        self.worker = Some(Driver {
            worker,
            speed: 0,
            due: 0,
            barrier: false,
            failed: false,
            probe: probe.then(Probe::new),
        });
    }
    pub(super) fn dispatch(&mut self, job: MapJob) {
        let driver = self.worker.as_mut().unwrap();
        let barrier = matches!(job, MapJob::Cycle | MapJob::Load(_) | MapJob::Advance(_));
        let pending = match &job {
            MapJob::Order(_, label) => format!("{label} · 提交中"),
            MapJob::Advance(_) => "正在结算".into(),
            MapJob::Save => "保存中".into(),
            MapJob::Load(_) => "读档中".into(),
            MapJob::Cycle => "正在换席".into(),
            MapJob::Pulse(..) => String::new(),
        };
        if driver.failed {
            self.message = "模拟线程已停止，请重新打开战役".into();
        } else if driver.barrier && !matches!(job, MapJob::Save) {
            self.message = "前一操作尚未完成，请稍后重试".into();
        } else if driver
            .worker
            .send(&self.games[self.current].host, job)
            .is_err()
        {
            self.message = "队列繁忙，本次操作未提交".into();
        } else {
            driver.barrier |= barrier;
            if !pending.is_empty() {
                self.message = pending;
            }
        }
        self.dirty = true;
    }
    pub(super) fn drive_clock(&mut self, now: u64) {
        let d = self.worker.as_mut().unwrap();
        if d.failed || d.worker.busy() {
            return;
        }
        let speed = self.speed as u8;
        if d.speed != speed || (speed > 0 && now >= d.due) {
            d.speed = speed;
            d.due = now + 1000 / u64::from(speed.max(1));
            self.dispatch(MapJob::Pulse(speed, now));
        }
    }
    fn accept(&mut self, reply: MapReply) {
        let before = self.view().tick;
        let switched = matches!(reply.result, Ok(MapOutcome::Switched));
        let reset = matches!(reply.result, Ok(MapOutcome::Switched | MapOutcome::Loaded));
        let msg = match reply.result {
            Ok(MapOutcome::Idle) => return,
            Ok(MapOutcome::Saved) => {
                self.message = if self.host().pending() > 0 {
                    "已保存待结算命令"
                } else {
                    "已保存当前开局"
                }
                .into();
                self.dirty = true;
                return;
            }
            Ok(MapOutcome::Loaded) => {
                self.speed = 0;
                self.worker.as_mut().unwrap().speed = 0;
                "已重新加载".to_owned()
            }
            Ok(MapOutcome::Order(label, t)) => t.map_or_else(
                || format!("{label} 已选择政府"),
                |t| format!("{label} #{} 已排队 · 句点结算", t.request),
            ),
            Ok(MapOutcome::Advanced) => reply
                .snapshot
                .as_ref()
                .and_then(|(h, _)| office::receipts(h, before))
                .unwrap_or_else(|| "时间已推进".into()),
            Ok(MapOutcome::Switched) => "已切换席位".into(),
            Err(e) => {
                self.speed = 0;
                if e.contains("decision required") {
                    "待决事项 · 请检查各席事件或条约".into()
                } else if e == "stale map selection" {
                    "时刻或席位已改变，请重新下令".into()
                } else {
                    format!("操作未完成 · {e}")
                }
            }
        };
        if let Some((host, view)) = reply.snapshot {
            self.games[self.current].host = host;
            if reset {
                self.office = default();
                self.objectives.open = false;
            }
            self.present(view, Ok(()), &msg);
            if switched {
                self.init_strategy();
            }
            if reset || self.formation().is_none() {
                self.reset_army();
            }
            self.sync_office();
        } else {
            self.message = msg;
            self.dirty = true;
        }
    }
}
pub(super) fn update(mut board: ResMut<Board>, mut exit: MessageWriter<AppExit>) {
    let b = &mut *board;
    let Some(driver) = b.worker.as_ref() else {
        return;
    };
    if driver.failed {
        return;
    }
    loop {
        let d = b.worker.as_mut().unwrap();
        match d.worker.poll() {
            Ok(Some(reply)) => {
                if let Some(p) = &mut d.probe {
                    p.received(&reply);
                }
                if !d.worker.busy() {
                    d.barrier = false;
                }
                b.accept(reply);
            }
            Ok(None) => break,
            Err(e) => {
                d.failed = true;
                b.speed = 0;
                b.message = e;
                b.dirty = true;
                if d.probe.is_some() {
                    exit.write(AppExit::error());
                }
                return;
            }
        }
    }
    if let Some(mut p) = b.worker.as_mut().unwrap().probe.take() {
        p.frame(b, &mut exit);
        b.worker.as_mut().unwrap().probe = Some(p);
    }
}

struct Probe {
    last: Instant,
    frames: u32,
    stage: u32,
    advance_frames: u32,
    save_frames: u32,
    intervals: Vec<f64>,
    latencies: Vec<f64>,
}
impl Probe {
    fn new() -> Self {
        Self {
            last: Instant::now(),
            frames: 0,
            stage: 0,
            advance_frames: 0,
            save_frames: 0,
            intervals: vec![],
            latencies: vec![],
        }
    }
    fn received(&mut self, r: &MapReply) {
        let latency = r.sent.elapsed().as_secs_f64() * 1000.;
        let spent = r.spent.as_secs_f64() * 1000.;
        if let Err(e) = &r.result {
            panic!("stage {}: {e}", self.stage)
        }
        if matches!(r.result, Ok(MapOutcome::Order(..))) {
            self.latencies.push(latency);
        }
        println!(
            "stage={} worker_ms={spent:.3} ack_ms={latency:.3}",
            self.stage
        );
    }
    fn frame(&mut self, b: &mut Board, exit: &mut MessageWriter<AppExit>) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f64() * 1000.;
        self.last = now;
        self.frames += 1;
        if self.frames < 60 {
            return;
        }
        self.intervals.push(dt);
        if b.worker.as_ref().unwrap().worker.busy() {
            let at = b.map_area().center();
            let old = b.cam.scale;
            let factor = if self.frames.is_multiple_of(2) {
                1.02
            } else {
                1. / 1.02
            };
            b.cam.zoom(at, factor);
            b.cam.pan(Vec2::new(1., -1.));
            let layer = self.frames as usize % 4;
            assert!(b.click_control(Vec2::new(60. + 120. * layer as f32, 695.)));
            assert_eq!(b.layer, layer);
            if b.cam.scale != old {
                match self.stage {
                    2 | 6 => self.save_frames += 1,
                    4 | 7 => self.advance_frames += 1,
                    _ => {}
                }
            }
            b.dirty = true;
            return;
        }
        self.stage += 1;
        match self.stage {
            1 => {
                b.cam.zoom(b.map_area().center(), 2.);
                let id = b.host().region("earth:r_fra").unwrap();
                for bp in [3000, 6000] {
                    b.queue_order(StrategyOrder::Repair(id, bp), "维修");
                }
            }
            2 => {
                assert_eq!((b.view().tick, b.host().pending()), (0, 2));
                b.save_key(KeyCode::F5);
            }
            3 => b.dispatch(MapJob::Cycle),
            4 => {
                assert!(b.host().tickets().is_empty());
                b.advance(24);
            }
            5 => {
                assert_eq!(b.view().tick, 24);
                b.save_key(KeyCode::F9);
            }
            6 => {
                assert_eq!((b.view().tick, b.host().pending()), (0, 2));
                b.save_key(KeyCode::F5);
            }
            7 => b.advance(24),
            8 => {
                assert_eq!((b.view().tick, b.host().pending()), (24, 0));
                b.dispatch(MapJob::Cycle);
            }
            9 => {
                assert_eq!(b.host().tickets().len(), 2);
                assert_eq!(b.view().relief.as_ref().unwrap().local_bp, 6000);
                b.save_key(KeyCode::F6);
            }
            10 => {
                assert_eq!(b.view().tick, 24);
                b.save_key(KeyCode::F5);
            }
            11..=30 => b.advance(1),
            31 => {
                assert_eq!(b.view().tick, 44);
                b.save_key(KeyCode::F9);
            }
            _ => {
                assert_eq!(b.view().tick, 24);
                self.intervals.sort_by(f64::total_cmp);
                let n = self.intervals.len();
                println!(
                    "worker_probe tick=24 frames={n} advance_interactions={} save_interactions={} p95_ms={:.3} max_ms={:.3} order_ack_max_ms={:.3}",
                    self.advance_frames,
                    self.save_frames,
                    self.intervals[(n * 95).div_ceil(100) - 1],
                    self.intervals[n - 1],
                    self.latencies.iter().copied().fold(0., f64::max)
                );
                exit.write(AppExit::Success);
            }
        }
    }
}
