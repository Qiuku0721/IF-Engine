use game_content::{
    DamageCause, Validated,
    joint::{JointPack, Weather},
    map::{Compiled, compile_file},
};
use game_sim::{Execution, hourly::*};
use std::{path::PathBuf, sync::OnceLock};

const A: SeatId = SeatId(0);
const B: SeatId = SeatId(1);
const WEST: &str = "demo:west";
const EAST: &str = "demo:east";
const BEACH: &str = "demo:beach";
const BAY: &str = "demo:bay";
const SOUND: &str = "demo:sound";
const GULF: &str = "demo:gulf";
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.joint")
}
fn base() -> Compiled {
    static MAP: OnceLock<Compiled> = OnceLock::new();
    MAP.get_or_init(|| compile_file(&root().join("map.json"), "1939-09-01", 4, None).unwrap())
        .clone()
}
fn pack() -> JointPack {
    JointPack::load(&root().join("joint.json")).unwrap()
}
fn content(p: JointPack) -> Validated {
    base().with_joint(p).unwrap().opening
}
fn play(p: JointPack) -> Engine {
    Engine::new(content(p)).unwrap()
}
fn start() -> Engine {
    play(pack())
}
fn task(file: &str) -> JointOrder {
    serde_json::from_str(&std::fs::read_to_string(root().join(format!("{file}.json"))).unwrap())
        .unwrap()
}
fn launch(k: &str, m: Mission, hours: u32) -> JointOrder {
    JointOrder::Launch {
        units: vec![format!("demo:{k}")],
        mission: m,
        hours,
        intensity_bp: 10000,
        reserve: 0,
    }
}
fn cmd(e: &Engine, s: SeatId, order: JointOrder) -> SetJoint {
    SetJoint {
        order,
        government: e.view(s).unwrap().government,
        request: e.next_request(s).unwrap(),
    }
}
fn send(e: &mut Engine, s: SeatId, o: JointOrder) -> Decision {
    e.step_joint(s, cmd(e, s, o)).unwrap().decision
}
fn issue(e: &mut Engine, s: SeatId, o: JointOrder) {
    assert_eq!(send(e, s, o), Decision::Applied);
}
fn at(e: &mut Engine, end: u64) {
    let t = e.view(A).unwrap().next_tick;
    assert!(end >= t);
    for _ in t..end {
        e.step(&[], None).unwrap();
    }
}
fn v(e: &Engine, s: SeatId) -> JointView {
    e.joint_view(s).unwrap().unwrap()
}
fn r(e: &Engine, k: &str) -> RegionId {
    e.view(A)
        .unwrap()
        .regions
        .iter()
        .find(|r| r.name == k)
        .unwrap()
        .id
}
fn ship(e: &Engine) -> OrderView {
    e.view(A).unwrap().orders.remove(0)
}
fn marines(e: &Engine) -> FormationView {
    e.army_view(A)
        .unwrap()
        .unwrap()
        .units
        .into_iter()
        .find(|u| u.key == "demo:marines")
        .unwrap()
}
fn reload(e: &Engine, p: JointPack) -> Engine {
    Engine::restore_json(content(p), &e.save_json().unwrap()).unwrap()
}

#[test]
fn topology_types_authority_and_reservations() {
    let mut e = start();
    let c = content(pack());
    let g = c.geography().unwrap();
    assert_eq!(g.water_edges.len(), 2);
    assert_eq!(
        c.joint().unwrap().route(&c, BAY, GULF).unwrap(),
        [BAY, SOUND, GULF]
    );
    assert!(v(&e, A).groups.keys().all(|k| k.starts_with("demo:a_")));
    assert!(v(&e, A).tracks.is_empty());
    assert_eq!(send(&mut e, B, task("landing")), Decision::Unauthorized);
    assert_eq!(
        send(
            &mut e,
            A,
            launch("a_fighter", Mission::Control(SOUND.into()), 8)
        ),
        Decision::InvalidOrder
    );
    assert_eq!(
        send(
            &mut e,
            A,
            launch("a_fighter", Mission::Superiority(SOUND.into()), 8)
        ),
        Decision::UnknownRegion
    );
    assert_eq!(
        send(
            &mut e,
            A,
            launch("a_cruiser", Mission::Search(GULF.into()), 79)
        ),
        Decision::NoRoute
    );
    assert_eq!(
        send(
            &mut e,
            A,
            launch(
                "a_transport",
                Mission::Landing {
                    unit: "demo:marines".into(),
                    target: BEACH.into()
                },
                4
            )
        ),
        Decision::MissingSupport
    );
    issue(&mut e, A, task("convoy"));
    assert_eq!(send(&mut e, A, task("landing")), Decision::Busy);
}
#[test]
fn frozen_inputs_dedup_and_succession() {
    let mut e = start();
    let c = cmd(&e, A, task("recon"));
    let reply = e.step_joint(A, c.clone()).unwrap();
    let h = e.state_digest().unwrap();
    assert_eq!(e.step_joint(A, c.clone()).unwrap(), reply);
    assert_eq!(e.state_digest().unwrap(), h);
    assert_eq!(
        e.step_joint(
            A,
            SetJoint {
                order: JointOrder::Recall(1),
                ..c.clone()
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    assert_eq!(
        e.step_budget(
            A,
            SetBudget {
                request: c.request,
                government: c.government,
                policy: Policy {
                    production_limit: 1,
                    research_first: true
                }
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    at(&mut e, 22);
    issue(&mut e, A, task("convoy"));
    e.step(&[], Some(Transition::Succeed(c.government)))
        .unwrap();
    let stale = cmd(&e, A, task("escort"));
    assert_eq!(
        e.step_joint(A, stale).unwrap().decision,
        Decision::StaleGovernment
    );
    assert!(v(&e, A).groups.values().all(|f| f.owner.generation == 2));
    assert_eq!(v(&e, A).missions[0].stage, Stage::Returning);
}
#[test]
fn ground_crew_weather_fuel_and_airport_capacity() {
    let mut p = pack();
    p.rules.bases.get_mut(WEST).unwrap().ground_crew = 4;
    p.rules
        .sectors
        .get_mut(SOUND)
        .unwrap()
        .weather
        .push(Weather {
            start: 0,
            end: 5,
            coverage_bp: 5000,
        });
    let mut e = play(p.clone());
    let fly = launch(
        "a_fighter",
        Mission::Superiority("demo:sound_air".into()),
        6,
    );
    assert_eq!(e.preview_joint(A, &fly).unwrap().group[0].launched, 4);
    issue(&mut e, A, fly);
    assert_eq!(send(&mut e, A, task("recon")), Decision::Capacity);
    assert_eq!(v(&e, A).groups["demo:a_fighter"].active, 2);
    at(&mut e, 6);
    assert_eq!(v(&e, A).groups["demo:a_fighter"].active, 4);
    p.industry
        .cells
        .iter_mut()
        .find(|v| v.region == WEST && v.resource == "demo:fuel")
        .unwrap()
        .opening = 0;
    let mut e = play(p.clone());
    assert_eq!(send(&mut e, A, task("recon")), Decision::Capacity);
    p.rules.bases.get_mut(WEST).unwrap().stands = 2;
    assert!(base().with_joint(p).is_err());
}
#[test]
fn tracks_expire_reacquire_and_drop_on_separation() {
    let mut e = start();
    issue(&mut e, A, task("recon"));
    issue(
        &mut e,
        B,
        launch("b_recon", Mission::Recon("demo:sound_air".into()), 20),
    );
    at(&mut e, 4);
    let x = v(&e, A).tracks.remove(0);
    assert_eq!(x.zone, SOUND);
    assert_eq!(x.expires - x.seen, 6);
    assert_eq!(x.target, "demo:b_recon");
    at(&mut e, x.expires - 1);
    let mut restored = reload(&e, pack());
    at(&mut restored, x.expires);
    assert!(!v(&restored, A).tracks.contains(&x));
    at(&mut restored, 11);
    assert!(v(&restored, A).tracks.iter().all(|y| y.seen >= x.expires));
    issue(&mut restored, A, JointOrder::Recall(1));
    assert!(v(&restored, A).tracks.is_empty());
    assert!(v(&restored, B).tracks.is_empty());
}
#[test]
fn no_detection_no_damage_and_directional_visibility() {
    let mut p = pack();
    p.rules.platforms.get_mut("demo:cruiser").unwrap().detection = 0;
    let mut e = play(p.clone());
    issue(
        &mut e,
        A,
        launch("a_cruiser", Mission::Control(SOUND.into()), 8),
    );
    issue(
        &mut e,
        B,
        launch("b_cruiser", Mission::Control(SOUND.into()), 8),
    );
    at(&mut e, 8);
    for s in [A, B] {
        let a = v(&e, s);
        assert!(a.tracks.is_empty());
        assert!(a.groups.values().all(|u| u.damage == 0 && u.lost == 0));
    }
    let mut e = play(p);
    issue(
        &mut e,
        A,
        launch("a_cruiser", Mission::Search(SOUND.into()), 8),
    );
    issue(
        &mut e,
        B,
        launch("b_destroyer", Mission::Search(SOUND.into()), 8),
    );
    at(&mut e, 5);
    assert!(v(&e, A).tracks.is_empty());
    assert_eq!(v(&e, B).tracks.len(), 1);
    assert!(v(&e, B).groups.keys().all(|k| !k.starts_with("demo:a_")));
}
#[test]
fn transport_capacity_gates_real_freight_and_single_interception_refunds() {
    let mut none = start();
    at(&mut none, 24);
    assert_eq!(ship(&none).sent, 0);
    let mut safe = start();
    issue(&mut safe, A, task("convoy"));
    at(&mut safe, 24);
    assert_eq!(ship(&safe).sent, 60);
    assert_eq!(ship(&safe).escrow, 120);
    assert_eq!(send(&mut safe, A, JointOrder::Recall(1)), Decision::Busy);
    at(&mut safe, 32);
    assert_eq!(ship(&safe).accepted, 60);
    assert_eq!(ship(&safe).lost, 0);
    let mut e = start();
    issue(&mut e, A, task("convoy"));
    issue(&mut e, A, task("escort"));
    at(&mut e, 24);
    issue(&mut e, B, task("raid"));
    at(&mut e, 32);
    let delivery = ship(&e);
    assert_eq!(delivery.escrow, 0);
    assert!(delivery.lost > 0);
    assert_eq!(delivery.lost + delivery.accepted, 60);
    let a = v(&e, A);
    let mut contacts = std::collections::BTreeSet::new();
    assert!(
        a.reports
            .iter()
            .filter(|r| r.event == "contact")
            .all(|r| contacts.insert((r.tick, &r.subject)))
    );
    assert_eq!(
        a.reports
            .iter()
            .filter(|r| r.event == "cargo_lost")
            .map(|r| r.amount)
            .sum::<u64>(),
        delivery.lost
    );
    let tr = &a.groups["demo:a_transport"];
    assert_eq!(tr.dead + tr.wounded, 6 * u64::from(tr.lost));
    assert_eq!(tr.dead, tr.wounded);
    assert_eq!(e.audit().free_cash, safe.audit().free_cash);
}
#[test]
fn landing_must_prepare_and_army_identity_is_not_copied() {
    let mut e = start();
    let before = e.audit();
    issue(&mut e, A, task("landing"));
    assert_eq!(v(&e, A).missions[0].stage, Stage::Preparing);
    at(&mut e, 3);
    assert!(!marines(&e).embarked);
    at(&mut e, 4);
    assert!(marines(&e).embarked);
    let id = marines(&e).id;
    assert_eq!(
        e.preview_march(A, Force::Unit(id), r(&e, BEACH)),
        Err(Decision::Unauthorized)
    );
    at(&mut e, 6);
    assert_eq!(marines(&e).position, r(&e, WEST));
    at(&mut e, 7);
    assert!(!marines(&e).embarked);
    assert_eq!(marines(&e).position, r(&e, BEACH));
    assert_eq!(e.audit().personnel, before.personnel);
    assert_eq!(e.audit().equipment, before.equipment);
    assert_eq!(e.controller_country(r(&e, BEACH)).unwrap().0, 1);
    at(&mut e, 8);
    assert!(
        e.army_view(A).unwrap().unwrap().battle.unwrap().units[0]
            .contact
            .is_some()
    );
}
#[test]
fn bad_weather_prevents_landing_and_returns_passenger() {
    let mut p = pack();
    p.rules
        .sectors
        .get_mut(GULF)
        .unwrap()
        .weather
        .push(Weather {
            start: 0,
            end: 30,
            coverage_bp: 0,
        });
    let mut e = play(p.clone());
    issue(&mut e, A, task("landing"));
    at(&mut e, 18);
    assert_eq!(v(&e, A).missions[0].stage, Stage::Returning);
    assert!(marines(&e).embarked);
    e = reload(&e, p);
    at(&mut e, 21);
    assert_eq!(marines(&e).position, r(&e, WEST));
    assert!(!marines(&e).embarked);
    assert!(v(&e, A).missions.is_empty());
}
#[test]
fn strike_reduces_industrial_capacity_and_ordinary_repair_restores_it() {
    let mut e = start();
    issue(&mut e, A, task("strike"));
    at(&mut e, 10);
    let index = r(&e, EAST).0 as usize;
    let f = e.view(B).unwrap().regions[index].facility.clone().unwrap();
    assert!(f.damage[&DamageCause::Combat] > 0);
    assert!(f.available < f.machines);
    let view = e.view(B).unwrap();
    let project = view
        .engineering
        .unwrap()
        .projects
        .into_iter()
        .find(|p| p.key == "demo:east_repair")
        .unwrap();
    let receipt = e
        .step_engineering(
            B,
            SetEngineering {
                request: e.next_request(B).unwrap(),
                government: view.government,
                order: EngineeringOrder::Start(project.id),
            },
        )
        .unwrap();
    assert_eq!(receipt.decision, Decision::Applied);
    at(&mut e, 24);
    let after = e.view(B).unwrap().regions[index].facility.clone().unwrap();
    assert_eq!(after.available, f.available + 1);
}
#[test]
fn simultaneous_zones_replay_on_all_worker_counts() {
    let c = content(pack());
    let mut e = Engine::new(c.clone()).unwrap();
    issue(&mut e, A, task("convoy"));
    issue(&mut e, A, task("escort"));
    at(&mut e, 24);
    issue(&mut e, B, task("raid"));
    issue(&mut e, B, task("patrol"));
    issue(&mut e, A, task("strike"));
    let saved = e.save_json().unwrap();
    assert_eq!(Engine::inspect_json(&saved).unwrap().unwrap().format, 12);
    let mut snapshots = vec![];
    for _ in 0..25 {
        e.step(&[], None).unwrap();
        snapshots.push(e.state_digest().unwrap());
    }
    for n in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        let mut replay = Engine::restore_json(c.clone(), &saved).unwrap();
        pool.install(|| {
            for h in &snapshots {
                replay.step_with(&[], None, Execution::Parallel).unwrap();
                assert_eq!(&replay.state_digest().unwrap(), h);
            }
        });
        assert_eq!(replay.save_json().unwrap(), e.save_json().unwrap());
    }
}

#[test]
fn when_base_is_taken_flight_diverts_or_waits_for_a_legal_field() {
    for stranded in [false, true] {
        let mut p = pack();
        if stranded {
            let h = p.rules.bases.get_mut("demo:haven").unwrap();
            h.stands = 0;
            h.runway = 0;
        }
        let mut e = play(p.clone());
        issue(
            &mut e,
            A,
            launch("a_recon", Mission::Recon("demo:gulf_air".into()), 32),
        );
        at(&mut e, 23);
        let old = e.view(A).unwrap().government;
        e.step(
            &[],
            Some(Transition::Split {
                from: old,
                region: r(&e, WEST),
            }),
        )
        .unwrap();
        at(&mut e, 25);
        let op = &v(&e, A).missions[0];
        if stranded {
            assert_eq!(op.stage, Stage::Stranded);
        } else {
            assert_eq!(op.stage, Stage::Returning);
            assert_eq!(op.return_base.as_deref(), Some("demo:haven"));
            assert_eq!(v(&e, A).groups["demo:a_recon"].base, WEST);
        }
        let mut restored = reload(&e, p);
        at(&mut restored, 28);
        assert_eq!(
            v(&restored, A).groups["demo:a_recon"].base,
            if stranded { WEST } else { "demo:haven" }
        );
        assert_eq!(v(&restored, A).missions.is_empty(), !stranded);
        let side = e
            .view(A)
            .unwrap()
            .authority
            .choices
            .into_iter()
            .find(|x| *x != old)
            .unwrap();
        e.choose_side(A, side).unwrap();
        assert!(
            v(&e, A).missions.is_empty()
                && v(&e, A).groups.is_empty()
                && v(&e, A).tracks.is_empty()
        );
    }
}
#[test]
fn ceasefire_at_boundary_cancels_strike_before_damage_and_returns_in_steps() {
    let mut p = pack();
    p.battle.rules.end_tick = 3;
    let mut e = play(p);
    issue(&mut e, A, task("strike"));
    at(&mut e, 3);
    assert_eq!(v(&e, A).missions[0].zone.as_deref(), Some(GULF));
    at(&mut e, 4);
    assert_eq!(v(&e, A).missions[0].stage, Stage::Returning);
    assert!(v(&e, B).reports.is_empty());
    at(&mut e, 6);
    assert!(v(&e, A).missions.is_empty());
    assert_eq!(send(&mut e, A, task("strike")), Decision::Unauthorized);
}
#[test]
fn interceptors_limit_raid_survivors_and_crew_losses() {
    let mut p = pack();
    p.rules.platforms.get_mut("demo:fighter").unwrap().fire = 1000;
    let mut protected = play(p.clone());
    let mut open = play(p);
    issue(&mut protected, B, task("patrol"));
    at(&mut open, 1);
    for e in [&mut protected, &mut open] {
        issue(e, A, task("strike"));
        at(e, 11);
    }
    let air = &v(&protected, A).groups["demo:a_bomber"];
    assert!(air.lost > 0);
    assert_eq!(air.dead + air.wounded, u64::from(air.lost) * 3);
    let left = |e: &Engine| {
        e.view(B).unwrap().regions[r(e, EAST).0 as usize]
            .facility
            .as_ref()
            .unwrap()
            .available
    };
    assert!(left(&protected) > left(&open));
}
#[test]
fn blockade_prevents_dispatch_without_creating_phantom_losses() {
    let mut p = pack();
    p.rules.platforms.get_mut("demo:capital").unwrap().fire = 0;
    p.rules.platforms.get_mut("demo:capital").unwrap().detection = 100;
    let mut e = play(p);
    issue(&mut e, A, task("convoy"));
    at(&mut e, 20);
    issue(
        &mut e,
        B,
        launch("b_capital", Mission::Blockade(SOUND.into()), 32),
    );
    at(&mut e, 24);
    assert!(
        v(&e, B)
            .tracks
            .iter()
            .any(|v| v.target == "demo:a_transport")
    );
    let o = ship(&e);
    assert_eq!((o.sent, o.lost, o.escrow), (0, 0, 0));
}
#[test]
fn repair_needs_dock_industry_and_spares() {
    let mut p = pack();
    p.rules.platforms.get_mut("demo:cruiser").unwrap().fire = 3;
    let mut no_dock = p.clone();
    no_dock.rules.bases.get_mut(WEST).unwrap().dockyard = false;
    let mut a = play(p);
    let mut b = play(no_dock);
    for e in [&mut a, &mut b] {
        issue(e, A, launch("a_capital", Mission::Search(SOUND.into()), 7));
        issue(
            e,
            B,
            launch("b_cruiser", Mission::Intercept(SOUND.into()), 6),
        );
        at(e, 12);
        assert!(v(e, A).groups["demo:a_capital"].damage > 0);
        at(e, 24);
    }
    assert_eq!(v(&a, A).groups["demo:a_capital"].damage, 0);
    assert!(v(&b, A).groups["demo:a_capital"].damage > 0);
    let stock = |e: &Engine| {
        e.view(A).unwrap().regions[r(e, WEST).0 as usize]
            .industry
            .as_ref()
            .unwrap()
            .other_stocks["ns:parts"]
    };
    assert_eq!(stock(&b), stock(&a) + 1);
    assert_eq!(a.audit().free_cash + 2, b.audit().free_cash);
}
fn tech(e: &mut Engine, order: TechOrder) {
    let c = SetTechnology {
        request: e.next_request(A).unwrap(),
        government: e.view(A).unwrap().government,
        order,
    };
    assert_eq!(e.step_technology(A, c).unwrap().decision, Decision::Applied);
}
#[test]
fn researched_naval_model_uses_real_production_stock_and_training() {
    let mut e = start();
    let line = "demo:west_line".to_owned();
    let model = "demo:destroyer_ii".to_owned();
    let change = JointOrder::Refit {
        unit: "demo:a_destroyer".into(),
        model: model.clone(),
    };
    assert_eq!(send(&mut e, A, change.clone()), Decision::Capacity);
    at(&mut e, 24 * 31);
    assert!(
        e.technology_view(A).unwrap().unwrap().program.progress["ns:marine"]
            .completed
            .is_some()
    );
    tech(
        &mut e,
        TechOrder::Pilot {
            line: line.clone(),
            model: model.clone(),
        },
    );
    at(&mut e, 24 * 33);
    tech(
        &mut e,
        TechOrder::Produce {
            line,
            model: model.clone(),
            batches: 1,
        },
    );
    at(&mut e, 24 * 36);
    assert_eq!(
        e.technology_view(A).unwrap().unwrap().stock[WEST][&model],
        2
    );
    issue(&mut e, A, change);
    assert_eq!(
        e.technology_view(A).unwrap().unwrap().stock[WEST][&model],
        0
    );
    assert_eq!(v(&e, A).groups["demo:a_destroyer"].model, "demo:destroyer");
    e = reload(&e, pack());
    at(&mut e, 24 * 36 + 9);
    assert_eq!(v(&e, A).groups["demo:a_destroyer"].model, model);
    assert_eq!(
        e.technology_view(A).unwrap().unwrap().stock[WEST]["demo:destroyer"],
        2
    );
}
#[test]
fn malformed_joint_catalogs_fail_before_running() {
    for k in 0..7 {
        let mut p = pack();
        match k {
            0 => p.rules.bases.get_mut(WEST).unwrap().sea = GULF.into(),
            1 => {
                p.rules
                    .platforms
                    .get_mut("demo:submarine")
                    .unwrap()
                    .concealment = 0
            }
            2 => p.rules.sectors.get_mut(BAY).unwrap().airspace = "demo:sound_air".into(),
            3 => p.rules.platforms.get_mut("demo:transport").unwrap().lift = 0,
            4 => p.rules.forces.get_mut("demo:a_fighter").unwrap().count = 200,
            5 => p.rules.sectors.get_mut(BAY).unwrap().weather.push(Weather {
                start: 1,
                end: 0,
                coverage_bp: 100,
            }),
            _ => {
                p.rules.shipping.insert("demo:missing".into(), SOUND.into());
            }
        }
        assert!(base().with_joint(p).is_err(), "{k}");
    }
}

#[test]
fn ground_support_requires_real_wings_after_arrival() {
    let mut supported = start();
    let mut other = start();
    let mut operation = task("landing");
    if let JointOrder::Launch { units, .. } = &mut operation {
        units.retain(|key| key != "demo:a_support");
    }
    issue(&mut supported, A, task("landing"));
    issue(&mut other, A, operation);
    let mut hits = [0, 0];
    // Freeze the comparison at the first retreat. Further hours only add damage to the slower battle.
    for hour in 8..=12 {
        for (i, e) in [&mut supported, &mut other].into_iter().enumerate() {
            at(e, hour);
            let a = e.army_view(B).unwrap().unwrap();
            let guard = a.units.iter().find(|v| v.key == "demo:guard").unwrap();
            hits[i] += a
                .battle
                .unwrap()
                .units
                .iter()
                .find(|v| v.id == guard.id)
                .unwrap()
                .hit;
        }
    }
    assert_eq!(
        supported
            .controller_country(r(&supported, BEACH))
            .unwrap()
            .0,
        0
    );
    assert_eq!(other.controller_country(r(&other, BEACH)).unwrap().0, 1);
    assert!(hits[0] > hits[1], "{hits:?}");
}
#[test]
fn sinking_amphibious_lift_removes_passenger_once_and_balances_personnel() {
    let mut p = pack();
    p.rules.platforms.get_mut("demo:capital").unwrap().fire = 10000;
    p.rules.platforms.get_mut("demo:capital").unwrap().detection = 100;
    let mut e = play(p.clone());
    issue(&mut e, A, task("landing"));
    issue(
        &mut e,
        B,
        launch("b_capital", Mission::Control(GULF.into()), 14),
    );
    at(&mut e, 14);
    let u = marines(&e);
    assert_eq!(u.personnel, 0);
    assert!(!u.embarked);
    let l = e
        .army_view(A)
        .unwrap()
        .unwrap()
        .battle
        .unwrap()
        .units
        .into_iter()
        .find(|r| r.id == u.id)
        .unwrap()
        .losses;
    assert_eq!((l.dead, l.wounded, l.destroyed), (500, 500, 50));
    assert_eq!(v(&e, A).groups["demo:a_transport"].lost, 3);
    assert_eq!(e.controller_country(r(&e, BEACH)).unwrap().0, 1);
    let mut restored = reload(&e, p);
    at(&mut restored, 360);
    assert_eq!(marines(&restored).personnel, 0);
}
#[test]
fn crossed_sector_invalidates_track_and_recall_during_preparation_refunds() {
    let mut e = start();
    issue(&mut e, A, task("recon"));
    issue(
        &mut e,
        B,
        launch("b_cruiser", Mission::Search(BAY.into()), 6),
    );
    at(&mut e, 3);
    assert_eq!(v(&e, A).tracks.len(), 1);
    at(&mut e, 4);
    assert!(v(&e, A).tracks.is_empty());
    let mut e = start();
    let before = e.audit().resources["demo:fuel"];
    issue(&mut e, A, task("landing"));
    assert!(e.audit().resources["demo:fuel"] < before);
    issue(&mut e, A, JointOrder::Recall(1));
    assert_eq!(e.audit().resources["demo:fuel"], before);
    assert!(v(&e, A).missions.is_empty());
    assert!(!marines(&e).embarked);
}
