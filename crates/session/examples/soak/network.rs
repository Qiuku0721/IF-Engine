//! Four in-process seats. Time room operations separately from TCP and UI.
use super::*;
use game_session::room::{Cache, Command, Room, Settings, proof};

fn timed<T>(values: &mut Vec<u128>, task: impl FnOnce() -> Result<T>) -> Result<T> {
    let start = Instant::now();
    let v = task()?;
    values.push(start.elapsed().as_micros());
    Ok(v)
}
fn report(name: &str, mut samples: Vec<u128>) {
    samples.sort_unstable();
    let n = samples.len();
    println!(
        "{name} n={n} median={} p95={} max={}",
        samples[n / 2],
        samples[(95 * n).div_ceil(100) - 1],
        samples[n - 1]
    );
}
fn size<T: serde::Serialize>(item: &T) -> Result<u128> {
    serde_json::to_vec(item)
        .map(|v| v.len() as u128)
        .map_err(|e| e.to_string())
}
pub(super) fn measure(path: &Path) -> Result<()> {
    let c = scenario(1000, 500, 20, false)?;
    let invites = (0..4)
        .map(|i| {
            (
                c.scenario().countries[i].clone(),
                proof(&format!("sample{i}")),
            )
        })
        .collect();
    let mut room = Room::new(c.clone(), invites, Settings::default(), "host".into(), None)?;
    for i in 0..4 {
        room.join(
            i + 1,
            &c.scenario().countries[i as usize],
            &format!("sample{i}"),
            &room.manifest().clone(),
            0,
        )?;
        room.command(i + 1, room.version(), Command::Ready(true), 0)?;
    }
    room.command(1, room.version(), Command::Start, 0)?;
    let mut direct = Engine::new(c.clone())?;
    let mut server: [Cache; 4] = Default::default();
    let mut clients: [Cache; 4] = Default::default();
    let mut trial = vec![];
    let mut burst = vec![];
    let mut settle = vec![];
    let mut full = vec![];
    let mut delta = vec![];
    let mut sync = vec![];
    let mut disk = vec![];
    let mut encode = vec![];
    let mut cold = vec![];
    let mut down = [0u128; 4];
    let checkpoint = path.join("scale-room.json");
    for tick in 0..365 * 24 {
        let mut batch = vec![];
        if tick % 24 == 0 {
            for j in 0..if tick == 24 { 128 } else { 4 } {
                let i = j % 4;
                let seat = SeatId(i);
                let cmd = if tick == 0 {
                    delegate(i)
                } else {
                    repair(
                        i,
                        direct.next_request(seat)? + u64::from(j / 4),
                        (tick % 1000) as u16,
                    )
                };
                let order = Command::Submit {
                    tick,
                    intent: Box::new(cmd.clone()),
                };
                timed(if tick == 24 { &mut burst } else { &mut trial }, || {
                    room.command(u64::from(i) + 1, room.version(), order, 0)
                })?;
                batch.push((seat, cmd));
            }
        }
        timed(&mut settle, || {
            room.command(1, room.version(), Command::Step, 0)
        })?;
        if direct
            .step_batch(&batch, Execution::Serial)?
            .iter()
            .any(|r| r.decision != Decision::Applied)
        {
            return Err("unexpected stress receipt".into());
        }
        if tick % 24 != 23 {
            continue;
        }
        let day = tick / 24 + 1;
        let world = room.world()?;
        if world != direct.save_json()? {
            return Err(format!("first room mismatch day {day}"));
        }
        // Sample one poll per seat per day. Check every patch against a newly generated full frame.
        for i in 0..4 {
            let id = i as u64 + 1;
            let frame = timed(&mut sync, || {
                room.frame(id, tick, &mut server[i], clients[i].stamp.as_ref())
            })?;
            let bytes = size(&frame)?;
            if frame.base.is_some() {
                delta.push(bytes)
            }
            down[i] += bytes;
            clients[i].apply(frame)?;
            let fresh = room.frame(id, tick, &mut Cache::default(), None)?;
            full.push(size(&fresh)?);
            if fresh.changed != clients[i].data {
                return Err(format!("frame mismatch seat {i} day {day}"));
            }
        }
        if [1, 30, 90, 180, 365].contains(&day) {
            let bytes = timed(&mut encode, || room.checkpoint())?;
            timed(&mut disk, || room.save(&checkpoint))?;
            if fs::read(&checkpoint).map_err(|e| e.to_string())? != bytes {
                return Err("disk mismatch".into());
            }
            let restored = timed(&mut cold, || {
                Room::restore(c.clone(), "resumed".into(), &bytes)
            })?;
            if restored.world()? != world {
                return Err(format!("replay mismatch day {day}"));
            }
            println!(
                "room day={day} world={} checkpoint={} encode_us={} save_us={} cold_us={} full_bytes={:?}",
                world.len(),
                bytes.len(),
                encode.last().unwrap(),
                disk.last().unwrap(),
                cold.last().unwrap(),
                &full[full.len() - 4..]
            );
        }
    }
    if full.iter().chain(&delta).any(|&n| n >= 8 * 1024 * 1024) {
        return Err("oversized frame".into());
    }
    for (k, v) in [
        ("trial_us", trial),
        ("burst_trial_us", burst),
        ("step_us", settle),
        ("frame_us", sync),
        ("delta_bytes", delta),
        ("full_bytes", full),
        ("encode_us", encode),
        ("save_us", disk),
        ("cold_us", cold),
    ] {
        report(k, v)
    }
    println!(
        "room one_frame_per_day_bytes={down:?} digest={}",
        direct.state_digest()?
    );
    Ok(())
}
