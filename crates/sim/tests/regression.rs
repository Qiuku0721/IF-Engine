use game_content::{Validated, load_packs, read_fixture};
use game_sim::{Execution, Simulation, allocate};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn fixture() -> Validated {
    read_fixture(&root().join("docs/examples/world-case.json"))
        .unwrap()
        .0
}

#[test]
fn eight_day_regression_and_threads() {
    let (content, expected) = read_fixture(&root().join("docs/examples/world-case.json")).unwrap();
    let mut serial = Simulation::new(content.clone()).unwrap();
    let mut hashes = Vec::new();
    for tick in 0..192 {
        let result = serial.step(Execution::Serial).unwrap();
        if tick % 24 == 23 {
            assert_eq!(result.as_ref(), Some(&expected[(tick / 24) as usize]));
        } else {
            assert!(result.is_none());
        }
        hashes.push(serial.state_digest());
    }
    for threads in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let mut sim = Simulation::new(content.clone()).unwrap();
        for hash in &hashes {
            pool.install(|| sim.step(Execution::Parallel)).unwrap();
            assert_eq!(&sim.state_digest(), hash);
        }
    }
}

#[test]
fn snapshots_mid_event_and_in_transit() {
    for checkpoint in [1, 24, 48, 72, 145, 168, 192] {
        let mut sim = Simulation::new(fixture()).unwrap();
        for _ in 0..checkpoint {
            sim.step(Execution::Serial).unwrap();
        }
        let json = sim.save_json().unwrap();
        let mut restored = Simulation::restore_json(&json, &sim.content_digest()).unwrap();
        assert_eq!(sim.state_digest(), restored.state_digest());
        while sim.next_tick() < 192 {
            assert_eq!(
                sim.step(Execution::Serial).unwrap(),
                restored.step(Execution::Parallel).unwrap()
            );
            assert_eq!(sim.state_digest(), restored.state_digest());
        }
        assert!(Simulation::restore_json(&json, "wrong-content").is_err());
        let bad = json.replace("\"format\": 1", "\"format\": 9");
        assert!(Simulation::restore_json(&bad, &sim.content_digest()).is_err());
    }
}

#[test]
fn ordering_and_pack_loader() {
    let original = fixture();
    let mut s = original.scenario().clone();
    let mut c = original.commands().to_vec();
    s.regions.reverse();
    s.lanes.reverse();
    s.contracts.reverse();
    s.countries.reverse();
    c.reverse();
    let reverse = Validated::new(s, c).unwrap();
    assert_eq!(original.digest(), reverse.digest());
    let packs = vec![
        root().join("packs/sample.harvest"),
        root().join("packs/base"),
    ];
    let loaded = load_packs(&packs).unwrap();
    let expected = Validated::new(original.scenario().clone(), Vec::new()).unwrap();
    assert_eq!(loaded.digest(), expected.digest());
    let base = load_packs(&[root().join("packs/base")]).unwrap();
    let mut no_mod = Simulation::new(base).unwrap();
    let mut with_mod = Simulation::new(loaded).unwrap();
    let mut a = None;
    let mut b = None;
    for _ in 0..24 {
        a = no_mod.step(Execution::Serial).unwrap();
        b = with_mod.step(Execution::Serial).unwrap();
    }
    assert_eq!(a.unwrap().output, 100);
    assert_eq!(b.unwrap().output, 110);
    assert!(load_packs(&[root().join("packs/sample.harvest")]).is_err());
}

#[test]
fn validation_and_atomic_overflow() {
    let original = fixture();
    let mut bad = original.scenario().clone();
    bad.regions[0].repair_bp = 10001;
    assert!(Validated::new(bad, Vec::new()).is_err());
    let mut bad = original.scenario().clone();
    bad.regions[0].pick = bad.regions[1].pick;
    assert!(Validated::new(bad, Vec::new()).is_err());
    let mut bad = original.scenario().clone();
    bad.modifiers[0].when.campaign_day.min = 8;
    assert!(Validated::new(bad, Vec::new()).is_err());
    let mut bad = original.scenario().clone();
    bad.cells[0].opening = u64::MAX;
    let mut sim = Simulation::new(Validated::new(bad, Vec::new()).unwrap()).unwrap();
    for _ in 0..23 {
        sim.step(Execution::Serial).unwrap();
    }
    let before = sim.state_digest();
    assert!(sim.step(Execution::Parallel).is_err());
    assert_eq!(before, sim.state_digest());
    assert_eq!(sim.next_tick(), 23);
}

#[test]
fn integer_allocation_properties() {
    for a in 0..30 {
        for b in 0..30 {
            for c in 0..30 {
                let out = allocate(a, &[b, c]).unwrap();
                assert_eq!(out.iter().sum::<u64>(), a.min(b + c));
                assert!(out[0] <= b && out[1] <= c);
            }
        }
    }
    assert_eq!(allocate(51, &[40, 40]).unwrap(), vec![26, 25]);
    assert_eq!(allocate(50, &[26, 25]).unwrap(), vec![25, 25]);
    assert_eq!(allocate(1001, &[3000, 2000]).unwrap(), vec![601, 400]);
    assert_eq!(
        allocate(u64::MAX, &[u64::MAX, u64::MAX])
            .unwrap()
            .iter()
            .map(|&x| u128::from(x))
            .sum::<u128>(),
        u128::from(u64::MAX)
    );
}

#[test]
fn thousand_region_parallel_batches() {
    let original = fixture();
    let mut s = original.scenario().clone();
    s.days = 2;
    s.contracts.clear();
    s.lanes.clear();
    s.events.clear();
    s.regions.clear();
    s.cells.clear();
    for i in 0..1000u32 {
        let id = format!("base:r{i:04}");
        s.regions.push(game_content::Region {
            id: id.clone(),
            pick: i + 1,
            owner: "base:alder".into(),
            controller: "base:alder".into(),
            repair_bp: (i % 10001) as u16,
        });
        s.cells.push(game_content::Cell {
            region: id,
            resource: "base:grain".into(),
            opening: u64::from(i),
            base_output: 100,
            daily_need: 50,
        });
    }
    let content = Validated::new(s, Vec::new()).unwrap();
    let mut serial = Simulation::new(content.clone()).unwrap();
    let mut hashes = Vec::new();
    for _ in 0..48 {
        serial.step(Execution::Serial).unwrap();
        hashes.push(serial.state_digest());
    }
    for threads in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let mut sim = Simulation::new(content.clone()).unwrap();
        for expected in &hashes {
            pool.install(|| sim.step(Execution::Parallel)).unwrap();
            assert_eq!(&sim.state_digest(), expected);
        }
    }
}
