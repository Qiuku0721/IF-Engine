//! Headless scale and five-year regression. Run via scripts/verify-soak.ps1.
mod network;
use game_content::{Result, Validated};
use game_sim::{Execution, hourly::*};
use serde_json::json;
use std::{
    env, fs,
    path::Path,
    time::{Duration, Instant},
};

const YEARS: u32 = 1827; // 1939-09-01 inclusive through 1944-09-01 exclusive.
fn scenario(regions: u32, units: u32, seats: u32, growth: bool) -> Result<Validated> {
    let country = |i: u32| format!("scale:c{:02}", i % seats);
    let region = |i| format!("scale:r{i:05}");
    let rows = (0..regions).map(|i| json!({"id":region(i),"pick":i+1,"owner":country(i),"controller":country(i),"repair_bp":0})).collect::<Vec<_>>();
    let cells = (0..regions).map(|i| json!({"region":region(i),"resource":"scale:food","opening":100,"base_output":20+i%10,"daily_need":0})).collect::<Vec<_>>();
    let roster = (0..units).map(|i|json!({"id":format!("scale:u{i:05}"),"region":region(i),"personnel":1000,"equipment":50})).collect::<Vec<_>>();
    let events = (1..=YEARS).filter(|day| growth && day % 30 == 0).map(|day|json!({"id":format!("scale:e{day}"),"day":day,"region":region(0),"effect":{"type":"transfer","to":region(seats),"amount":10}})).collect::<Vec<_>>();
    serde_json::from_value::<Validated>(json!({
        "scenario":{"start":"1939-09-01","days":YEARS,"seed":42,"countries":(0..seats).map(country).collect::<Vec<_>>(),
        "resources":["scale:food"],"regions":rows,"cells":cells,"lanes":[],"contracts":[],"modifiers":[],"events":[]},
        "commands":[],"extensions":{"units":roster,"triggers":events}
    })).map_err(|e|e.to_string())?.revalidate()
}

fn authority(slot: u32) -> GovernmentId {
    GovernmentId {
        slot,
        generation: 1,
    }
}
fn delegate(slot: u32) -> Intent {
    Intent::Control(SetControl {
        request: 1,
        government: authority(slot),
        order: ControlOrder::National(Mandate {
            stock_target: Some(50),
            repair_max_bp: 1000,
            ..Default::default()
        }),
    })
}
fn repair(slot: u32, request: u64, value_bp: u16) -> Intent {
    Intent::Repair(SetRepair {
        request,
        government: authority(slot),
        region: RegionId(slot),
        value_bp,
    })
}
fn save(path: &Path, name: &str, data: impl AsRef<[u8]>) -> Result<()> {
    fs::write(path.join(name), data).map_err(|e| e.to_string())
}
fn rate(days: u32, d: Duration) -> f64 {
    f64::from(days) / d.as_secs_f64()
}
fn run(
    path: &Path,
    name: &str,
    c: &Validated,
    days: u32,
    growth: bool,
    rep: u32,
) -> Result<(f64, String)> {
    let mut e = Engine::new(c.clone())?;
    let seats = c.scenario().countries.len() as u32;
    let grants = (0..seats)
        .map(|i| (SeatId(i), delegate(i)))
        .collect::<Vec<_>>();
    let mut times = [Duration::ZERO; 11];
    let mut total = Duration::ZERO;
    let mut first = Duration::ZERO;
    let mut last = Duration::ZERO;
    let mut daily = String::new();
    for day in 1..=days {
        let mut inputs = vec![];
        if day == 1 {
            inputs = grants.clone();
        }
        if growth && day > 1 {
            let i = day % seats;
            let seat = SeatId(i);
            inputs.push((seat, repair(i, e.next_request(seat)?, (day % 1500) as u16)));
        }
        let start = Instant::now();
        for hour in 0..24 {
            let mut phase_start = Instant::now();
            let r = e
                .advance_observed(
                    if hour == 0 { &inputs } else { &[] },
                    None,
                    Execution::Serial,
                    |p| {
                        let now = Instant::now();
                        times[p as usize] += now - phase_start;
                        phase_start = now;
                    },
                )
                .map_err(|err| format!("{name} day {day} hour {hour}: {err}"))?;
            if r.iter().any(|x| x.decision != Decision::Applied) {
                return Err(format!("unexpected receipt day {day}: {r:?}"));
            }
        }
        let elapsed = start.elapsed();
        total += elapsed;
        if day <= 30 {
            first += elapsed
        }
        if day + 30 > days {
            last += elapsed
        }
        if days == YEARS {
            daily.push_str(&format!("{day} {}\n", e.state_digest()?));
            if day == 1 || day % 365 == 0 || day == days {
                let world = e.save_json()?;
                let info = Engine::inspect_json(&world)?.unwrap();
                let v: serde_json::Value = serde_json::from_str(&world).unwrap();
                let orders: usize = v["state"]["seats"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| s["history"].as_object().unwrap().len())
                    .sum();
                println!(
                    "sample {name} day={day} units={} events={} repair_receipts={orders} save_bytes={}",
                    info.units.len(),
                    e.events_log().len(),
                    world.len()
                );
                if day == days {
                    save(path, &format!("{name}.json"), &world)?;
                }
                if rep == 2 && day == 730 {
                    e = Engine::restore_json(c.clone(), &world)?;
                }
            }
        }
    }
    if days == YEARS {
        save(path, &format!("{name}.days"), daily)?;
        if e.events_log().len() != if growth { 60 } else { 0 }
            || e.events_log().iter().any(|r| r.quantity != 10)
        {
            return Err("unexpected events".into());
        }
    }
    let world = e.save_json()?;
    let digest = e.state_digest()?;
    let speed = rate(days, total);
    println!(
        "{name} run={rep} days={days} dps={speed:.3} first={:.3} last={:.3} change={:.2}% bytes={} digest={digest} phase_us/day={:?}",
        rate(days.min(30), first),
        rate(days.min(30), last),
        (first.as_secs_f64() / last.as_secs_f64() - 1.) * 100.,
        world.len(),
        times.map(|v| v.as_micros() / u128::from(days))
    );
    if Engine::restore_json(c.clone(), &world)?.save_json()? != world {
        return Err("final roundtrip".into());
    }
    Ok((speed, digest))
}
fn main() -> Result<()> {
    let args = env::args().collect::<Vec<_>>();
    let [_, mode, dir] = args.as_slice() else {
        return Err("usage: soak scale|fixed|growth|room DIR".into());
    };
    let path = Path::new(dir);
    match mode.as_str() {
        "room" => network::measure(path)?,
        "scale" => {
            for (name, n, u, k, days) in [
                ("S", 50, 30, 3, 90),
                ("M", 1000, 500, 20, 30),
                ("L", 10000, 5000, 80, 3),
            ] {
                let c = scenario(n, u, k, false)?;
                run(path, name, &c, 2, false, 0)?;
                let mut samples = vec![];
                let mut previous = None;
                for rep in 1..=5 {
                    let (speed, digest) = run(path, name, &c, days, false, rep)?;
                    if previous
                        .replace(digest.clone())
                        .is_some_and(|d| d != digest)
                    {
                        return Err(format!("diverged {name} {rep}"));
                    }
                    samples.push(speed);
                }
                samples.sort_by(f64::total_cmp);
                println!(
                    "summary {name} regions={n} units={u} ai={k} median={:.3} worst={:.3}",
                    samples[2], samples[0]
                );
            }
        }
        "fixed" | "growth" => {
            let growth = mode == "growth";
            let c = scenario(1000, 500, 20, growth)?;
            run(path, "warmup", &c, 10, growth, 0)?;
            run(path, mode, &c, YEARS, growth, 1)?;
            let resumed = format!("{mode}-resumed");
            run(path, &resumed, &c, YEARS, growth, 2)?;
            let read =
                |file: String| fs::read_to_string(path.join(file)).map_err(|e| e.to_string());
            let a = read(format!("{mode}.days"))?;
            let b = read(format!("{resumed}.days"))?;
            if let Some((x, y)) = a.lines().zip(b.lines()).find(|(x, y)| x != y) {
                return Err(format!("first daily mismatch {x} vs {y}"));
            }
            if a != b || read(format!("{mode}.json"))? != read(format!("{resumed}.json"))? {
                return Err("long replay length or final save mismatch".into());
            }
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(())
}
