use game_content::load_packs;
use game_session::map_view::MapHost;
use game_sim::{Execution, hourly::*};
use std::path::Path;

fn play(path: &str, country: &str, region: &str, resource: &str, stocks: [u64; 2]) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(path);
    let c = load_packs(&[source]).unwrap();
    let mut host = MapHost::new(c.clone()).unwrap();
    host.switch(country).unwrap();
    let view = host.view().unwrap();
    assert_eq!(view.primary, resource);
    assert_eq!(view.regions[region].controller, country);
    let seat = SeatId(
        c.scenario()
            .countries
            .iter()
            .position(|k| k == country)
            .unwrap() as u32,
    );
    let mut initial = Engine::new(c.clone()).unwrap();
    initial.step(&[], None).unwrap();
    let pending = initial
        .view(seat)
        .unwrap()
        .events
        .unwrap()
        .pending
        .remove(0);
    assert_eq!(pending.options.len(), stocks.len());
    let checkpoint = initial.save_json().unwrap();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    for (option, stock) in pending.options.iter().zip(stocks) {
        let mut serial = initial.clone();
        let mut parallel = Engine::restore_json(c.clone(), &checkpoint).unwrap();
        let order = [(
            seat,
            Intent::Event(ChooseEvent {
                request: 1,
                government: serial.view(seat).unwrap().government,
                instance: pending.instance,
                option: option.index,
            }),
        )];
        for hour in 1..48 {
            let commands = if hour == 1 { &order[..] } else { &[] };
            let results = serial.step_batch(commands, Execution::Serial).unwrap();
            assert!(results.iter().all(|r| r.decision == Decision::Applied));
            assert_eq!(
                results,
                pool.install(|| parallel.step_batch(commands, Execution::Parallel))
                    .unwrap()
            );
            assert_eq!(
                serial.state_digest().unwrap(),
                parallel.state_digest().unwrap(),
                "{country} hour {hour}"
            );
            if hour == 23 {
                parallel = Engine::restore_json(c.clone(), &parallel.save_json().unwrap()).unwrap();
            }
        }
        assert!(serial.save_json().unwrap() == parallel.save_json().unwrap());
        let view = serial.view(seat).unwrap();
        let site = view.regions.iter().find(|r| r.name == region).unwrap();
        assert_eq!(site.industry.as_ref().unwrap().stock, stock);
    }
}

#[test]
fn channel_branches_match_hourly_after_restore() {
    play(
        "sample.northsea/channel.toml",
        "ns:fra",
        "ns:r_lille",
        "ns:grain",
        [92, 88],
    );
}

#[test]
fn islands_branches_match_hourly_after_restore() {
    play(
        "ember.isles",
        "ember.isles:aurora",
        "ember.isles:mist",
        "ember.isles:water",
        [34, 40],
    );
}
