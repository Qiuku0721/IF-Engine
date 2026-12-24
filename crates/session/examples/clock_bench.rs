use game_content::{Result, load_packs};
use game_protocol::{Decision, StrategyOrder};
use game_session::room::{Command, LocalClock};
use game_sim::{Execution, hourly::RegionId};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn run() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let name = args.next().ok_or("expected pack")?;
    let threads: usize = args
        .next()
        .ok_or("expected threads")?
        .parse()
        .map_err(|_| "bad count")?;
    let c = load_packs(&[PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(&name)])?;
    let seats = c.playable().cloned().collect::<Vec<_>>();
    let days = c.scenario().days;
    let mut clock = LocalClock::new(c, seats, None)?;
    let region = clock
        .view()?
        .regions
        .iter()
        .find(|r| r.industry.is_some())
        .ok_or("no repair target")?
        .id;
    if threads > 0 {
        clock.set_execution(Execution::Parallel);
    }
    let mut work = move || -> Result<()> {
        let mut elapsed = Duration::ZERO;
        let mut latencies = vec![];
        let mut trace = vec![];
        for day in 1..=days {
            let start = Instant::now();
            let order = clock.prepare(StrategyOrder::Repair(
                RegionId(region.0),
                if day % 2 == 0 { 2000 } else { 3000 },
            ))?;
            let t = clock.command(order, 0)?.ok_or("missing ticket")?;
            clock.command(Command::Step, 0)?;
            let receipt = clock
                .ticket(t.request)
                .and_then(|t| t.receipt)
                .ok_or("no receipt")?;
            assert_eq!(receipt.decision, Decision::Applied);
            latencies.push(start.elapsed().as_micros());
            for _ in 1..24 {
                clock.command(Command::Step, 0)?;
            }
            elapsed += start.elapsed();
            trace.push(format!(
                "{day} {} {} {}",
                receipt.tick,
                receipt.request,
                clock.state_digest()?
            ));
        }
        latencies.sort_unstable();
        println!("{}", trace.join("\n"));
        eprintln!(
            "days={days} hours_s={:.2} receipt_us_p95={}",
            days as f64 * 24. / elapsed.as_secs_f64(),
            latencies[(latencies.len() * 95).div_ceil(100) - 1]
        );
        Ok(())
    };
    if threads == 0 {
        work()
    } else {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| e.to_string())?
            .install(work)
    }
}
fn main() {
    run().unwrap()
}
