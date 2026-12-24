use game_content::{Validated, load_packs};
use game_sim::hourly::*;
use std::path::Path;

const LOCAL: SeatId = SeatId(0);
fn scenario(harvest: bool) -> Validated {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let mut paths = vec![root.join("sample.cabinet"), root.join("base")];
    if harvest {
        paths.push(root.join("sample.harvest"));
    }
    load_packs(&paths).unwrap()
}
fn advance(e: &mut Engine, n: u64) {
    for _ in 0..n {
        e.step(&[], None).unwrap();
    }
}

#[test]
fn split_preserves_assets_and_restricts_side_selection() {
    let c = scenario(false);
    let mut e = Engine::new(c.clone()).unwrap();
    advance(&mut e, 24);
    let initial = e.view(LOCAL).unwrap();
    assert_eq!(initial.authority.available, 1001);
    assert_eq!(initial.authority.units.len(), 3);
    let stocks = |v: &View| {
        v.regions
            .iter()
            .filter_map(|r| r.industry.as_ref())
            .map(|d| d.stock)
            .sum::<u64>()
    };
    let adults = |v: &View| v.regions.iter().filter_map(|r| r.adults).sum::<u64>();
    assert_eq!(stocks(&initial), 181);
    assert_eq!(e.events_log()[1].quantity, 5);
    let totals = e.audit();
    let checkpoint = e.save_json().unwrap();
    let mut e = Engine::restore_json(c.clone(), &checkpoint).unwrap();
    advance(&mut e, 1);
    let old = e.view(LOCAL).unwrap();
    assert_eq!(e.audit().neutral_units, 1);
    let mut after = e.audit();
    after.neutral_units = totals.neutral_units;
    assert_eq!(after, totals);

    assert_eq!(old.authority.available, 601);
    assert_eq!(old.authority.units[0].personnel, 1200);
    assert_eq!(old.authority.holdings, initial.authority.holdings);
    assert_eq!(
        (
            old.authority.holdings[0].escrow,
            old.authority.holdings[0].in_transit
        ),
        (20, 8)
    );
    assert!(old.regions[2].industry.is_none());
    let other = old.authority.choices[1];
    assert!(e.choose_side(SeatId(1), other).is_err());
    let saved = e.save_json().unwrap();
    let mut e = Engine::restore_json(c.clone(), &saved).unwrap();
    e.choose_side(LOCAL, other).unwrap();
    let new = e.view(LOCAL).unwrap();
    assert!(new.authority.generation > old.authority.generation);
    assert_eq!(new.authority.available, 400);
    assert_eq!(new.authority.units[0].equipment, 20);
    assert!(new.authority.holdings.is_empty());
    assert_eq!(new.authority.country, old.authority.country);
    assert!(new.regions[0].industry.is_none());
    assert_eq!(adults(&old) + adults(&new), adults(&initial));
    assert_eq!(stocks(&old) + stocks(&new), stocks(&initial));
    assert_eq!(new.regions[2].owner, initial.regions[2].owner);
    assert!(e.choose_side(LOCAL, old.government).is_err());
    let cmd = SetRepair {
        request: 2,
        region: RegionId(0),
        government: old.government,
        value_bp: 0,
    };
    assert_eq!(
        e.step(&[(LOCAL, cmd)], None).unwrap()[0].decision,
        Decision::Unauthorized
    );
    advance(&mut e, 46);
    assert_eq!(e.events_log().len(), 4);
    let before = e.view(LOCAL).unwrap();
    assert_eq!(
        before.regions[2].industry.as_ref().unwrap().last_output,
        Some(50)
    );
    let mut e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    advance(&mut e, 1);
    let successor = e.view(LOCAL).unwrap();
    assert_eq!(successor.government.generation, 2);
    assert_eq!(successor.authority.units, before.authority.units);
    assert_eq!(successor.authority.available, before.authority.available);
    assert_eq!(e.events_log().len(), 4);
    assert!(e.choose_side(LOCAL, old.government).is_err());
}

#[test]
fn save_binds_packs_and_protects_queued_input() {
    let c = scenario(true);
    let mut e = Engine::new(c.clone()).unwrap();
    let g = e.view(LOCAL).unwrap().government;
    let cmd = SetRepair {
        request: 18,
        government: g,
        region: RegionId(2),
        value_bp: 9000,
    };
    e.queue(24, LOCAL, cmd).unwrap();
    e.queue(24, LOCAL, cmd).unwrap();
    assert!(e.queue(23, LOCAL, cmd).is_err());
    assert!(
        e.queue(24, LOCAL, SetRepair { value_bp: 0, ..cmd })
            .is_err()
    );
    assert_eq!(e.next_request(LOCAL).unwrap(), 19);
    advance(&mut e, 1);
    let json = e.save_json().unwrap();
    let info = Engine::inspect_json(&json).unwrap().unwrap();
    assert_eq!(info.packs.len(), 3);
    assert_eq!(info.regions[2], "base:vale");
    assert_eq!(info.units.len(), 3);
    assert!(
        Engine::restore_json(scenario(false), &json)
            .err()
            .unwrap()
            .contains("sample.harvest")
    );
    let modified = json.replace("\"value_bp\":9000", "\"value_bp\":300");
    assert!(
        Engine::restore_json(c.clone(), &modified)
            .err()
            .unwrap()
            .contains("checksum")
    );
    assert!(Engine::inspect_json(&json[..json.len() / 2]).is_err());
    let mut restored = Engine::restore_json(c.clone(), &json).unwrap();
    for run in [&mut e, &mut restored] {
        advance(run, 23);
        let v = run.view(LOCAL).unwrap();
        assert_eq!(
            v.regions[2].industry.as_ref().unwrap().last_output,
            Some(60)
        );
        let replies = run.step(&[], None).unwrap();
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].decision, Decision::Unauthorized);
        run.queue(24, LOCAL, cmd).unwrap();
        assert!(run.step(&[], None).unwrap().is_empty());
        advance(run, 70);
    }
    assert_eq!(e.save_json().unwrap(), restored.save_json().unwrap());
    assert_eq!(e.state_digest().unwrap(), restored.state_digest().unwrap());
}

#[test]
fn malformed_decision_is_atomic() {
    let mut e = Engine::new(scenario(false)).unwrap();
    advance(&mut e, 23);
    let g = e.view(LOCAL).unwrap().government;
    let before = e.save_json().unwrap();
    // The pack already planned the split at the start of the day.
    assert!(e.step(&[], Some(Transition::Succeed(g))).is_err());
    assert_eq!(before, e.save_json().unwrap());
    advance(&mut e, 24);
    let before = e.save_json().unwrap();
    assert!(
        e.step(
            &[],
            Some(Transition::Partition {
                from: g,
                regions: vec![RegionId(0), RegionId(0)],
                units: vec![]
            })
        )
        .is_err()
    );
    assert_eq!(before, e.save_json().unwrap());
}

#[test]
fn seeded_party_acts_without_a_player_and_replays_after_restart() {
    let root = std::env::temp_dir().join(format!("politics-demo-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut s = scenario(false).scenario().clone();
    s.days = 200;
    std::fs::write(
        root.join("scenario.json"),
        serde_json::to_string(&s).unwrap(),
    )
    .unwrap();
    std::fs::write(
        root.join("manifest.toml"),
        "id='demo'\nversion='1.0.0'\napi_version=1\nscenario='scenario.json'\nextensions='e.json'",
    )
    .unwrap();
    std::fs::write(root.join("e.json"),r#"{
        "units":[{"id":"demo:one","region":"base:mill","personnel":5,"equipment":1,"loyalty":"demo:party"},
            {"id":"demo:two","region":"base:vale","personnel":8,"equipment":2}],
        "parties":[{"id":"demo:party","country":"base:alder","capital":"base:mill","regions":["base:mill"],"grievance":100,"organization":100,"armed_backing":100}]
    }"#).unwrap();
    let c = load_packs(std::slice::from_ref(&root)).unwrap();
    std::fs::remove_dir_all(root).unwrap();
    let mut e = Engine::new(c.clone()).unwrap();
    assert_eq!(e.view(LOCAL).unwrap().authority.warnings, ["demo:party"]);
    for _ in 0..199 {
        advance(&mut e, 24);
        if e.save_json().unwrap().contains("\"preparation\":0") {
            break;
        }
    }
    let json = e.save_json().unwrap();
    assert!(json.contains("\"preparation\":0"));
    let mut restored = Engine::restore_json(c, &json).unwrap();
    let ticks = 4800 - e.view(LOCAL).unwrap().next_tick;
    advance(&mut e, ticks);
    advance(&mut restored, ticks);
    assert_eq!(e.events_log().len(), 1);
    assert_eq!(e.events_log()[0].outcome, "partition");
    assert_eq!(e.view(LOCAL).unwrap().authority.choices.len(), 2);
    assert_eq!(e.state_digest().unwrap(), restored.state_digest().unwrap());
}

#[test]
fn two_governments_can_change_at_one_boundary_and_keep_claims() {
    let c = scenario(false);
    let mut e = Engine::new(c.clone()).unwrap();
    advance(&mut e, 23);
    let foreign = SeatId(1);
    let old = e.view(foreign).unwrap().government;
    e.step(&[], Some(Transition::Succeed(old))).unwrap();
    let mut restored = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    advance(&mut restored, 1);
    let view = restored.view(foreign).unwrap();
    assert_eq!(view.government.generation, 2);
    let home = restored.view(LOCAL).unwrap();
    assert_eq!(home.authority.choices.len(), 2);
    assert_eq!(home.authority.holdings[0].recipient, view.government);
    assert_eq!(view.authority.holdings[0].escrow, 20);
    assert_eq!(view.authority.holdings[0].in_transit, 8);
    restored
        .choose_side(LOCAL, home.authority.choices[1])
        .unwrap();
    assert_eq!(
        restored.view(LOCAL).unwrap().regions[2].local_modifiers,
        vec![("sample.cabinet:shift".into(), 2000, Some(60))]
    );
    advance(&mut restored, 47);
    assert!(
        restored.view(LOCAL).unwrap().regions[2]
            .local_modifiers
            .is_empty()
    );
}

#[test]
fn partition_multiple_regions_and_replay_the_boundary() {
    let mut s = scenario(false).scenario().clone();
    let mut r = s.regions[2].clone();
    r.id = "base:west".into();
    r.pick = 999;
    s.regions.push(r);
    let c = Validated::new(s, vec![]).unwrap();
    let mut e = Engine::new(c.clone()).unwrap();
    let from = e.view(LOCAL).unwrap().government;
    advance(&mut e, 23);
    e.step(
        &[],
        Some(Transition::Partition {
            from,
            regions: vec![RegionId(2), RegionId(3)],
            units: vec![],
        }),
    )
    .unwrap();
    let mut restored = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    for run in [&mut e, &mut restored] {
        advance(run, 1);
        let view = run.view(LOCAL).unwrap();
        let new = view.authority.choices[1];
        assert_eq!(view.regions[2].controller, new);
        assert_eq!(view.regions[3].controller, new);
        assert_eq!(view.regions[0].controller, from);
        run.choose_side(LOCAL, new).unwrap();
        assert_eq!(
            run.view(LOCAL)
                .unwrap()
                .regions
                .iter()
                .filter(|r| r.industry.is_some())
                .count(),
            2
        );
    }
    assert_eq!(e.state_digest().unwrap(), restored.state_digest().unwrap());
}

#[test]
fn rejected_effect_logs_reasons_once_and_never_spends_incoming_stock() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("mod-effects-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let mut s = scenario(false).scenario().clone();
    s.cells[1].opening = 0;
    s.cells[0].base_output = 0;
    s.cells[0].opening = 11;
    fs::write(
        root.join("scenario.json"),
        serde_json::to_string(&s).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("manifest.toml"),
        "id='effects'
version='1.0.0'
api_version=1
scenario='scenario.json'
extensions='data.json'",
    )
    .unwrap();
    fs::write(root.join("data.json"),r#"{
        "triggers":[
            {"id":"effects:first","day":1,"region":"base:mill","effect":{"type":"transfer","to":"base:vale","amount":80}},
            {"id":"effects:second","day":1,"region":"base:mill","effect":{"type":"transfer","to":"base:vale","amount":80}},
            {"id":"effects:return","day":1,"region":"base:vale","effect":{"type":"transfer","to":"base:mill","amount":10}},
            {"id":"effects:foreign","day":1,"region":"base:mill","effect":{"type":"transfer","to":"base:port","amount":5}},
            {"id":"effects:missing","day":1,"region":"base:mill","min_stock":100,"effect":{"type":"production","basis_points":1000,"days":2}},
            {"id":"effects:skip","day":2,"region":"base:mill","after":"effects:missing","effect":{"type":"production","basis_points":1000,"days":2}}
        ]
    }"#).unwrap();
    let c = load_packs(std::slice::from_ref(&root)).unwrap();
    fs::remove_dir_all(root).unwrap();
    let mut e = Engine::new(c.clone()).unwrap();
    e.step(&[], None).unwrap();
    let events = e.events_log();
    assert_eq!(
        events
            .iter()
            .find(|r| r.id == "effects:first")
            .unwrap()
            .quantity,
        6
    );
    assert_eq!(
        events
            .iter()
            .find(|r| r.id == "effects:second")
            .unwrap()
            .quantity,
        5
    );
    assert_eq!(
        events
            .iter()
            .find(|r| r.id == "effects:return")
            .unwrap()
            .quantity,
        0
    );
    assert_eq!(e.audit().stock, 11);
    assert_eq!(
        events
            .iter()
            .find(|r| r.id == "effects:foreign")
            .unwrap()
            .outcome,
        "foreign destination"
    );
    let mut e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    advance(&mut e, 24);
    assert_eq!(e.events_log().len(), 6);
    assert_eq!(
        e.events_log().last().unwrap().outcome,
        "prerequisite not fulfilled"
    );
}

#[test]
fn political_support_is_exclusive_population_weighted_and_control_scoped() {
    let c = scenario(false);
    let e = Engine::new(c.clone()).unwrap();
    let alder = e.view(SeatId(0)).unwrap();
    let mill = alder
        .regions
        .iter()
        .find(|r| r.name == "base:mill")
        .unwrap();
    assert_eq!(
        mill.political_support.as_ref().unwrap().shares["sample.cabinet:alder_reform"],
        620_000
    );
    assert_eq!(
        mill.political_support.as_ref().unwrap().unaffiliated,
        100_000
    );
    assert!(
        alder
            .regions
            .iter()
            .find(|r| r.name == "base:port")
            .unwrap()
            .political_support
            .is_none()
    );
    let national = alder.authority.national_support.as_ref().unwrap();
    assert_eq!(national.adult_population, 30_000);
    assert_eq!(national.shares["sample.cabinet:alder_reform"], 620_000);
    assert_eq!(national.unaffiliated, 100_000);

    let birch = e.view(SeatId(1)).unwrap();
    assert!(
        birch
            .regions
            .iter()
            .find(|r| r.name == "base:mill")
            .unwrap()
            .political_support
            .is_none()
    );
    assert_eq!(
        birch.authority.national_support.as_ref().unwrap().shares["sample.cabinet:birch_reform"],
        710_000
    );
    let restored = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    assert_eq!(restored.view(SeatId(0)).unwrap(), alder);
    assert_eq!(
        Engine::inspect_json(&restored.save_json().unwrap())
            .unwrap()
            .unwrap()
            .format,
        8
    );
}

#[test]
fn cabinet_person_affects_support_once_per_day_and_survives_reload() {
    let c = scenario(false);
    let mut e = Engine::new(c.clone()).unwrap();
    let initial = e.view(LOCAL).unwrap();
    assert_eq!(
        initial
            .authority
            .cabinet
            .iter()
            .find(|a| a.role == game_content::CabinetRole::EconomyIndustry)
            .unwrap()
            .person
            .as_deref(),
        Some("sample.cabinet:alder_reformer")
    );
    advance(&mut e, 24);
    let view = e.view(LOCAL).unwrap();
    let mill = view
        .regions
        .iter()
        .find(|r| r.name == "base:mill")
        .unwrap()
        .political_support
        .as_ref()
        .unwrap();
    assert_eq!(mill.shares["sample.cabinet:alder_reform"], 620_200);
    assert_eq!(mill.unaffiliated, 99_800);
    assert_eq!(
        e.support_log().iter().map(|r| r.transferred).sum::<u32>(),
        200
    );
    let saved = e.save_json().unwrap();
    let restored = Engine::restore_json(c, &saved).unwrap();
    assert_eq!(restored.view(LOCAL).unwrap(), view);
    assert_eq!(restored.support_log(), e.support_log());
}
