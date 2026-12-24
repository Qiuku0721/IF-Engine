use game_content::{
    Population, Validated, diplomacy::DiplomacyBook, joint::JointPack, map::Source,
};
use game_session::room::{Command, Room, Settings, proof};
use game_sim::{Execution, hourly::*};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
const A: SeatId = SeatId(0);
const B: SeatId = SeatId(1);
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}
fn read<T: serde::de::DeserializeOwned>(name: &str) -> T {
    serde_json::from_slice(&fs::read(root().join(name)).unwrap()).unwrap()
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    Peace,
    Raid,
    Split,
}
fn content(case: Case, days: u32, seed: u64) -> Validated {
    let p = root().join("sample.joint");
    let mut src = Source::load(&p.join("map.json")).unwrap();
    src.days = days.max(90);
    let base = src
        .compile(&p, "1939-09-01", 4)
        .unwrap()
        .with_joint_population(
            JointPack::load(&p.join("joint.json")).unwrap(),
            Some(read("sample.joint/population.json")),
        )
        .unwrap();
    let mut rules: DiplomacyBook = read("sample.diplomacy/rules.json");
    if case == Case::Raid {
        rules.opening_goal = Some("protect shipping".into());
    }
    let mut data = serde_json::to_value(base.with_diplomacy(rules).unwrap().opening).unwrap();
    data["scenario"]["seed"] = seed.into();
    if case == Case::Split {
        data["extensions"]["triggers"] = json!([{"id":"demo:split","day":1,"region":"demo:west",
            "effect":{"type":"split","regions":["demo:haven"],"units":[]}}]);
    }
    serde_json::from_value::<Validated>(data)
        .unwrap()
        .revalidate()
        .unwrap()
}
fn inputs(case: Case, e: &Engine) -> Vec<(SeatId, Intent)> {
    use DiplomaticOrder::*;
    let tick = e.next_tick();
    let seat = match (case, tick) {
        (Case::Peace, 16 | 19) | (Case::Raid, 24) => B,
        _ => A,
    };
    let government = e.view(seat).unwrap().government;
    let request = e.next_request(seat).unwrap();
    let diplomatic = |order| {
        Intent::Diplomacy(SetDiplomacy {
            government,
            request,
            order,
        })
    };
    let launch = |name: &str| {
        Intent::Joint(SetJoint {
            government,
            request,
            order: read(&format!("sample.joint/{name}.json")),
        })
    };
    let control = |order| {
        Intent::Control(SetControl {
            government,
            request,
            order,
        })
    };
    let cmd = match (case, tick) {
        (Case::Peace, 0) => diplomatic(read("sample.diplomacy/declare.json")),
        (Case::Peace, 1) => launch("landing"),
        (Case::Peace, 14) => diplomatic(read("sample.diplomacy/truce.json")),
        (Case::Peace, 17) => diplomatic(read("sample.diplomacy/peace.json")),
        (Case::Peace, 15 | 16 | 18 | 19) => {
            let t = e
                .diplomacy_view(A)
                .unwrap()
                .unwrap()
                .treaties
                .pop()
                .unwrap();
            let (revision, digest) = (t.revision, t.digest);
            diplomatic(if seat == A {
                Propose { revision, digest }
            } else {
                Approve { revision, digest }
            })
        }
        (Case::Raid | Case::Split, 0) => launch("convoy"),
        (Case::Raid, 1) => launch("escort"),
        (Case::Raid, 24) => launch("raid"),
        (_, 36 | 96) => control(ControlOrder::National(Mandate {
            stock_target: Some(50),
            repair_max_bp: 800,
            production_limit: Some(10),
            research_limit: Some(8),
            ..Default::default()
        })),
        (_, 72) => control(ControlOrder::Manual),
        _ => return vec![],
    };
    vec![(seat, cmd)]
}
fn connect(room: &mut Room, c: &Validated, start: bool) {
    for (i, k) in ["one", "two"].into_iter().enumerate() {
        let id = i as u64 + 1;
        room.join(
            id,
            &c.scenario().countries[i],
            k,
            &room.manifest().clone(),
            0,
        )
        .unwrap();
        if start {
            room.command(id, room.version(), Command::Ready(true), 0)
                .unwrap();
        }
    }
    if start {
        room.command(1, room.version(), Command::Start, 0).unwrap();
    }
}
fn amount(v: &Value) -> u128 {
    u128::from(v.as_u64().unwrap_or(0))
}
// Independently sum the published ledgers. These exercises issue no refits
// and carry only crates under the freight contract.
fn daily(e: &Engine, world: &str, previous: &Audit, case: Case, carried: &mut [u128; 3]) {
    let a = e.audit();
    let census = e.population_audit().unwrap();
    let snapshot: Value = serde_json::from_str(world).unwrap();
    assert_eq!(snapshot["info"]["format"], 15);
    let s = &snapshot["state"];
    let army = s["army"]["battle"]["units"].as_array().unwrap();
    let groups = s["joint"]["groups"].as_object().unwrap();
    let killed = army
        .iter()
        .map(|u| amount(&u["loss"]["dead"]))
        .sum::<u128>()
        + groups.values().map(|g| amount(&g["dead"])).sum::<u128>();
    assert_eq!(census.military_deaths, killed);
    assert_eq!(census.living + killed, 14000);
    assert_eq!(a.adults + killed, 10000);
    let reserved = s["people"]["mobilized"]
        .as_array()
        .unwrap()
        .iter()
        .map(amount)
        .sum::<u128>();
    assert_eq!(reserved + killed, 2900);
    assert!(a.personnel <= reserved);
    let mut incoming = previous.free_cash + previous.escrow;
    let mut outgoing = a.free_cash + a.escrow;
    for g in s["accounts"]["fiscal"].as_array().unwrap() {
        let f = &g["last"];
        incoming += amount(&f["income"]);
        for k in ["service", "upkeep", "research", "production", "engineering"] {
            outgoing += amount(&f[k]);
        }
    }
    assert_eq!(incoming, outgoing, "cash at hour {}", e.next_tick());
    let order = &s["transport"]["orders"]["0"];
    let outside = [
        amount(&s["army"]["battle"]["drawn"]),
        amount(&s["joint"]["drawn"]) - amount(&s["joint"]["returned"]),
        a.in_transit + amount(&order["lost"]),
    ];
    for (i, key) in [
        "demo:food",
        "demo:fuel",
        "demo:crates",
        "ns:parts",
        "ns:steel",
    ]
    .iter()
    .copied()
    .enumerate()
    {
        let mut sources = previous.resources[key] + carried.get(i).copied().unwrap_or(0);
        let mut sinks = a.resources[key] + outside.get(i).copied().unwrap_or(0);
        for site in s["accounts"]["sites"].as_array().unwrap() {
            let flow = &site["last"]["flows"][key];
            sources += amount(&flow["produced"]) + amount(&flow["project_returns"]);
            for name in [
                "consumed",
                "inputs",
                "maintenance",
                "transport_fuel",
                "projects",
            ] {
                sinks += amount(&flow[name]);
            }
        }
        assert_eq!(sources, sinks, "{key} at hour {}", e.next_tick());
    }
    *carried = outside;
    let installed = s["army"]["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| amount(&u["equipment"]))
        .sum::<u128>();
    assert_eq!(
        125 + amount(&s["technology"]["made"]["ns:kit"]),
        installed + a.resources["ns:kit"] + amount(&s["technology"]["lost"]["ns:kit"])
    );
    let delivered = ["accepted", "lost", "returned", "seized"]
        .iter()
        .map(|k| amount(&order[k]))
        .sum::<u128>();
    assert_eq!(delivered + a.in_transit, amount(&order["sent"]));
    assert_eq!(a.escrow, 2 * a.in_transit);
    if case != Case::Peace && e.next_tick() == 24 {
        assert_eq!((a.in_transit, a.escrow), (60, 120));
    }
    if case == Case::Raid && e.next_tick() == 48 {
        assert_eq!(delivered, 60);
        if snapshot["info"]["seed"] == 42 {
            assert!(amount(&order["lost"]) > 0);
        }
    }
    if case == Case::Split && e.next_tick() == 48 {
        assert_eq!((a.in_transit, a.escrow), (60, 120));
        let order = &e.view(A).unwrap().orders[0];
        assert!(order.batches[0].detained && order.owner.slot == 0);
    }
    if case == Case::Peace && e.next_tick() == 72 {
        let d = e.diplomacy_view(A).unwrap().unwrap();
        assert_eq!((d.debts[0].paid, d.payments.len()), (600, 3));
        assert!(killed > 0);
    }
}
fn compare(case: Case, days: u32, seed: u64, threads: usize) {
    compare_opening(content(case, days, seed), case, days, seed, threads);
}
#[test]
fn locked_manifest_matches_room_replay_and_parallel_at_each_hour() {
    let paths = [
        "sample.diplomacy",
        "sample.joint/population.toml",
        "sample.joint",
    ]
    .map(|p| root().join(p));
    let c = game_content::load_packs(&paths).unwrap();
    assert_eq!(c.profile().packs.len(), 3);
    compare_opening(c, Case::Peace, 4, 42, 4);
}
#[test]
fn external_industry_and_cabinet_survive_parallel_room_replay() {
    let paths = [
        "sample.balance",
        "sample.diplomacy",
        "sample.joint/population.toml",
        "sample.foundry",
        "sample.joint",
    ]
    .map(|p| root().join(p));
    let c = game_content::load_packs(&paths).unwrap();
    let mut e = Engine::new(c.clone()).unwrap();
    for _ in 0..96 {
        e.step(&[], None).unwrap();
    }
    let save: Value = serde_json::from_str(&e.save_json().unwrap()).unwrap();
    let state = &save["state"];
    assert_eq!(state["admin"]["cash"][2], 750);
    assert_eq!(
        state["admin"]["cabinet"][2][1]["person"],
        "sample.balance:minister"
    );
    assert_eq!(state["works"]["tasks"][4]["spent"], 400);
    assert_eq!(state["works"]["sites"][3]["machines"], 10);
    assert_eq!(e.audit().resources["sample.foundry:radio"], 15);
    compare_opening(c, Case::Peace, 4, 42, 4);
}
fn compare_opening(c: Validated, case: Case, days: u32, seed: u64, threads: usize) {
    let mut direct = Engine::new(c.clone()).unwrap();
    let mut parallel = direct.clone();
    let invites = ["one", "two"]
        .iter()
        .enumerate()
        .map(|(i, k)| (c.scenario().countries[i].clone(), proof(k)))
        .collect();
    let mut room = Room::new(
        c.clone(),
        invites,
        Settings::default(),
        "first".into(),
        None,
    )
    .unwrap();
    connect(&mut room, &c, true);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap();
    let mut previous = direct.audit();
    let mut carried = [0; 3];
    let mut trace = String::new();
    for tick in 0..u64::from(days) * 24 {
        let label = || format!("{case:?} seed={seed} threads={threads} hour={tick}");
        if case == Case::Split && tick == 25 {
            let choices = direct.view(A).unwrap().authority.choices;
            assert_eq!(choices.len(), 2);
            for e in [&mut direct, &mut parallel] {
                e.choose_side(A, choices[0]).unwrap();
            }
            room.command(1, room.version(), Command::Side(choices[0]), 0)
                .unwrap();
        }
        let batch = inputs(case, &direct);
        for (seat, intent) in &batch {
            let cmd = Command::Submit {
                tick,
                intent: Box::new(intent.clone()),
            };
            let id = u64::from(seat.0) + 1;
            let t = room.command(id, room.version(), cmd.clone(), 0).unwrap();
            assert_eq!(room.command(id, room.version(), cmd, 0).unwrap(), t);
        }
        if matches!(tick, 15 | 24 | 37 | 73) || tick == u64::from(days) * 12 {
            parallel = Engine::restore_json(c.clone(), &parallel.save_json().unwrap()).unwrap();
            room = Room::restore(c.clone(), label(), &room.checkpoint().unwrap()).unwrap();
            connect(&mut room, &c, false);
        }
        let receipts = direct
            .step_batch(&batch, Execution::Serial)
            .unwrap_or_else(|err| panic!("{}: {err}", label()));
        assert!(
            receipts.iter().all(|r| r.decision == Decision::Applied),
            "{} {receipts:?}",
            label()
        );
        assert_eq!(
            receipts,
            pool.install(|| parallel.step_batch(&batch, Execution::Parallel))
                .unwrap(),
            "{}",
            label()
        );
        room.command(1, room.version(), Command::Step, 0)
            .unwrap_or_else(|err| panic!("{}: {err}", label()));
        if case == Case::Peace && (tick == 13 || tick == 20) {
            assert_eq!(
                direct.controller_country(RegionId(0)).unwrap(),
                CountryId(u32::from(tick == 20))
            );
        }
        if tick == 73 {
            assert!(direct.ai_view(A).unwrap().active.is_none())
        }
        if tick < 100 || tick % 24 == 23 {
            let digest = direct.state_digest().unwrap();
            assert_eq!(digest, parallel.state_digest().unwrap(), "{}", label());
            let world = direct.save_json().unwrap();
            assert!(world == room.world().unwrap(), "room diverged {}", label());
            if tick % 24 == 23 {
                assert!(
                    world == parallel.save_json().unwrap(),
                    "save diverged {}",
                    label()
                );
                daily(&direct, &world, &previous, case, &mut carried);
                previous = direct.audit();
                trace.push_str(&format!("{} {digest}\n", direct.next_tick() / 24));
            }
        }
    }
    if let Some(dir) = std::env::var_os("WORKSERVER_SOAK") {
        let name = format!("{case:?}-{seed}-{threads}");
        let path = PathBuf::from(dir);
        fs::write(path.join(format!("{name}.days")), trace).unwrap();
        fs::write(path.join(format!("{name}.json")), room.world().unwrap()).unwrap();
        println!(
            "{name} hours={} digest={}",
            room.tick(),
            direct.state_digest().unwrap()
        );
    }
}
#[test]
fn peace_occupation_payments_and_ai_handoff() {
    compare(Case::Peace, 5, 42, 2)
}
#[test]
fn transport_interception_crew_and_escrow() {
    compare(Case::Raid, 5, 42, 4)
}
#[test]
fn partition_keeps_home_cohorts_and_detained_goods() {
    compare(Case::Split, 5, 42, 1)
}
#[test]
fn crews_cannot_be_double_booked_or_killed_by_a_second_source() {
    let c = content(Case::Peace, 90, 42);
    let mut data = serde_json::to_value(&c).unwrap();
    data["extensions"]["population"]["regions"]["demo:west"]["ages"][1] = 1200.into();
    assert!(
        serde_json::from_value::<Validated>(data)
            .unwrap()
            .revalidate()
            .unwrap_err()
            .contains("army and crews")
    );
    let mut e = Engine::new(c).unwrap();
    let before = e.save_json().unwrap();
    assert!(
        e.rule_population(
            1,
            PopulationChange::Casualties {
                unit: UnitId(1),
                killed: 1,
                wounded: 0
            }
        )
        .is_err()
    );
    assert_eq!(before, e.save_json().unwrap());
    let receipt = e
        .step_people(
            A,
            SetPeople {
                government: e.view(A).unwrap().government,
                request: 1,
                order: PeopleOrder::Recruit {
                    unit: UnitId(1),
                    count: 1,
                },
            },
        )
        .unwrap();
    assert_eq!(receipt.decision, Decision::InvalidRequest);
    assert_eq!(e.audit().personnel, 2900);
}
#[test]
fn field_industry_cannot_consume_models_or_borrow_agricultural_workers() {
    let c = content(Case::Peace, 90, 42);
    let mut data = serde_json::to_value(&c).unwrap();
    let p = &mut data["extensions"]["population"];
    p["needs"]["ns:kit"] = 1.into();
    assert!(
        serde_json::from_value::<Validated>(data.clone())
            .unwrap()
            .revalidate()
            .is_err()
    );
    let p = &mut data["extensions"]["population"];
    p["needs"].as_object_mut().unwrap().remove("ns:kit");
    for row in p["regions"].as_object_mut().unwrap().values_mut() {
        row["jobs"] = json!([900, 0, 100, 100]);
    }
    for (config, enabled) in [(c, true), (serde_json::from_value(data).unwrap(), false)] {
        let mut e = Engine::new(config).unwrap();
        e.step_control(
            A,
            SetControl {
                government: e.view(A).unwrap().government,
                request: 1,
                order: read("sample.ai/national.json"),
            },
        )
        .unwrap();
        for _ in 1..72 {
            e.step(&[], None).unwrap();
        }
        let v = e.view(A).unwrap();
        assert_eq!(v.fiscal.unwrap().research > 0, enabled);
        assert_eq!(e.audit().resources["ns:kit"] > 0, enabled);
    }
}
#[test]
fn equipment_is_not_in_both_warehouse_and_convoy() {
    let p = root().join("sample.joint");
    let base = Source::load(&p.join("map.json"))
        .unwrap()
        .compile(&p, "1939-09-01", 4)
        .unwrap();
    let mut pack = JointPack::load(&p.join("joint.json")).unwrap();
    pack.contracts[0].resource = "ns:kit".into();
    assert!(base.clone().with_joint(pack.clone()).is_err());
    let population: Population = read("sample.joint/population.json");
    let c = base
        .with_joint_population(pack, Some(population))
        .unwrap()
        .opening;
    let mut e = Engine::new(c.clone()).unwrap();
    for tick in 0..48 {
        let batch = inputs(Case::Raid, &e);
        let receipts = e.step_batch(&batch, Execution::Serial).unwrap();
        assert!(receipts.iter().all(|r| r.decision == Decision::Applied));
        if tick == 23 {
            assert!(e.audit().cargo["ns:kit"] > 0);
            e = Engine::restore_json(c.clone(), &e.save_json().unwrap()).unwrap();
        }
    }
    let o = &e.view(A).unwrap().orders[0];
    assert_eq!((o.lost, o.accepted), (30, 0));
    assert_eq!(o.sent, o.lost + o.accepted);
    assert_eq!(e.audit().escrow, 0);
    let mut safe = Engine::new(c).unwrap();
    for _ in 0..40 {
        let batch = inputs(Case::Split, &safe);
        safe.step_batch(&batch, Execution::Serial).unwrap();
    }
    let o = &safe.view(A).unwrap().orders[0];
    assert_eq!((o.lost, o.accepted), (0, 30));
    assert_eq!(
        safe.view(A).unwrap().regions[2]
            .industry
            .as_ref()
            .unwrap()
            .other_stocks["ns:kit"],
        30
    );
}
#[test]
fn campaign_matrix() {
    let long = std::env::var_os("WORKSERVER_SOAK").is_some();
    for threads in [1, 2, 4, 8] {
        compare(Case::Raid, if long { 365 } else { 2 }, 42, threads);
    }
    if long {
        compare(Case::Raid, 365, 7, 1);
        compare(Case::Raid, 365, 1939, 4);
        compare(Case::Peace, 365, 42, 4);
        compare(Case::Split, 365, 42, 4);
    }
}

#[test]
fn policy_choice_replays_across_ticket_and_delayed_settlement_checkpoints() {
    policy_replay(PolicyContent::Plain);
}

#[test]
fn appearance_changes_between_room_and_parallel_restores_preserve_every_hour() {
    policy_replay(PolicyContent::Source);
}

#[test]
fn managed_profiles_preserve_policy_replay_across_room_and_parallel_restores() {
    policy_replay(PolicyContent::Managed);
}

enum PolicyContent {
    Plain,
    Source,
    Managed,
}

fn policy_replay(mode: PolicyContent) {
    let paths = [
        "sample.balance",
        "sample.diplomacy",
        "sample.joint/population.toml",
        "sample.foundry",
        "sample.joint",
        "sample.relief",
    ]
    .map(|p| root().join(p));
    let c = game_content::load_packs(&paths).unwrap();
    let mut local = paths.to_vec();
    let mut variants = vec![c.clone()];
    if matches!(mode, PolicyContent::Managed) {
        let catalog = game_content::mods::Catalog::discover(&root()).unwrap();
        let plain = catalog.resolve(&["sample.relief".into()]).unwrap();
        assert_eq!(plain.content.opening, c);
        let day = catalog
            .edit(&plain.profile, &["+sample.bulletin".into()])
            .unwrap();
        let dusk = catalog
            .edit(&day.profile, &["+sample.dusk".into()])
            .unwrap();
        variants.extend([day.content.opening, dusk.content.opening]);
    } else if matches!(mode, PolicyContent::Source) {
        for pack in ["sample.bulletin", "sample.dusk"] {
            local.push(root().join(pack));
            variants.push(game_content::load_locked(&local, Some(&c.profile().packs)).unwrap());
        }
    }
    let mut direct = Engine::new(c.clone()).unwrap();
    let mut parallel = Engine::new(variants.last().unwrap().clone()).unwrap();
    let invites = ["one", "two"]
        .iter()
        .enumerate()
        .map(|(i, k)| (c.scenario().countries[i].clone(), proof(k)))
        .collect();
    let mut room = Room::new(
        c.clone(),
        invites,
        Settings::default(),
        "policy".into(),
        None,
    )
    .unwrap();
    assert_eq!(room.manifest().rules, "rules-v1.0/mod-16");
    connect(&mut room, &c, true);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    for tick in 0..96 {
        let mut batch = vec![];
        let mut retry = None;
        if tick == 1 {
            assert!(room.command(1, room.version(), Command::Step, 0).is_err());
            let v = direct.view(A).unwrap();
            let intent = Intent::Event(ChooseEvent {
                request: 1,
                government: v.government,
                instance: v.events.unwrap().pending[0].instance,
                option: 0,
            });
            let cmd = Command::Submit {
                tick,
                intent: Box::new(intent.clone()),
            };
            let ticket = room.command(1, room.version(), cmd.clone(), 0).unwrap();
            retry = Some((cmd, ticket));
            batch.push((A, intent));
        }
        if matches!(tick, 1 | 2 | 25 | 47 | 48 | 49) {
            let index = tick as usize;
            let variant = |offset: usize| variants[(index + offset) % variants.len()].clone();
            room = Room::restore(
                variant(0),
                format!("recovery-{tick}"),
                &room.checkpoint().unwrap(),
            )
            .unwrap();
            connect(&mut room, &c, false);
            parallel = Engine::restore_json(variant(1), &parallel.save_json().unwrap()).unwrap();
        }
        if let Some((cmd, ticket)) = retry {
            assert_eq!(room.command(1, room.version(), cmd, 0).unwrap(), ticket);
        }
        let receipts = direct.step_batch(&batch, Execution::Serial).unwrap();
        assert!(receipts.iter().all(|r| r.decision == Decision::Applied));
        assert_eq!(
            receipts,
            pool.install(|| parallel.step_batch(&batch, Execution::Parallel))
                .unwrap()
        );
        room.command(1, room.version(), Command::Step, 0).unwrap();
        let world = direct.save_json().unwrap();
        assert!(
            world == room.world().unwrap() && world == parallel.save_json().unwrap(),
            "hour {tick}"
        );
    }
    assert_eq!(direct.rule_records().len(), 3);
}
