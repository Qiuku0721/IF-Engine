use game_content::{
    Validated,
    army::ArmyPack,
    map::{Compiled, compile_file},
};
use game_sim::{Execution, hourly::*};
use std::{path::Path, sync::OnceLock};
fn scenario() -> &'static Validated {
    static S: OnceLock<Validated> = OnceLock::new();
    S.get_or_init(|| {
        let (m, a) = inputs();
        m.with_army(a).unwrap().opening
    })
}
fn inputs() -> (Compiled, ArmyPack) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea");
    (
        compile_file(&root.join("map.json"), "1939-09-01", 128, None).unwrap(),
        ArmyPack::load(&root.join("army.json")).unwrap(),
    )
}
fn engine() -> Engine {
    Engine::new(scenario().clone()).unwrap()
}
fn seat() -> SeatId {
    SeatId(
        scenario()
            .scenario()
            .countries
            .iter()
            .position(|k| k == "ns:gbr")
            .unwrap() as u32,
    )
}
fn region(k: &str) -> RegionId {
    RegionId(
        scenario()
            .geography()
            .unwrap()
            .land
            .binary_search(&format!("ns:r_{k}"))
            .unwrap() as u32,
    )
}
fn unit(n: u32) -> UnitId {
    UnitId(
        scenario()
            .extensions()
            .units
            .iter()
            .position(|u| u.id == format!("ns:unit_{n}"))
            .unwrap() as u32,
    )
}
fn field(e: &Engine, n: u32) -> FormationView {
    e.army_view(seat())
        .unwrap()
        .unwrap()
        .units
        .into_iter()
        .find(|u| u.id == unit(n))
        .unwrap()
}
fn group() -> Force {
    Force::Command("ns:first".into())
}
fn march() -> ArmyOrder {
    ArmyOrder::March {
        force: group(),
        to: region("dover"),
        garrison: true,
    }
}
fn command(e: &Engine, order: ArmyOrder) -> SetArmy {
    SetArmy {
        request: e.next_request(seat()).unwrap(),
        government: e.view(seat()).unwrap().government,
        order,
    }
}
fn send(e: &mut Engine, order: ArmyOrder) -> Decision {
    e.step_army(seat(), command(e, order)).unwrap().decision
}
fn step(e: &mut Engine, n: usize) {
    for _ in 0..n {
        e.step(&[], None).unwrap();
    }
}
fn reload(e: &Engine) -> Engine {
    Engine::restore_json(scenario().clone(), &e.save_json().unwrap()).unwrap()
}

#[test]
fn v05_size_is_establishment_not_name_strength_or_parent() {
    let mut e = engine();
    let v = e.army_view(seat()).unwrap().unwrap();
    let a = v.commands.iter().find(|a| a.id == "ns:first").unwrap();
    assert_eq!(a.members.len(), 2);
    assert_eq!(a.largest, Some(unit(23)));
    assert_eq!(a.speed_kmh, Some(4));
    assert_eq!((a.personnel, a.equipment), (7680, 624));
    let under = field(&e, 24);
    assert_eq!(under.personnel, 3000);
    assert_eq!(under.establishment, 12000);
    assert_eq!(under.strength_bp, 2500);
    assert_eq!(under.scale.coordination_bp, 9000);
    assert_eq!(
        send(
            &mut e,
            ArmyOrder::Post {
                force: Force::Unit(unit(24)),
                posture: Posture::Ready
            }
        ),
        Decision::Applied
    );
    let p = e
        .preview_march(seat(), group(), region("southend"))
        .unwrap();
    assert_eq!(p.largest, unit(24));
    assert_eq!(p.legs[0].depart, 7);
    assert_eq!(
        send(
            &mut e,
            ArmyOrder::Assign {
                unit: unit(24),
                hq: None
            }
        ),
        Decision::Applied
    );
    assert_eq!(
        e.preview_march(seat(), group(), region("southend"))
            .unwrap()
            .largest,
        unit(23)
    );
    assert_eq!(
        e.preview_march(
            seat(),
            Force::Command("ns:front".into()),
            region("southend")
        ),
        Err(Decision::NotTogether)
    );
}
#[test]
fn speed_muster_arrival_fatigue_and_garrison_are_hourly() {
    let mut e = engine();
    let p = e
        .preview_march(seat(), group(), region("southend"))
        .unwrap();
    assert_eq!(p.legs.len(), 1);
    assert_eq!(p.legs[0].depart, 4);
    assert_eq!(p.legs[0].arrive, 19);
    assert_eq!(
        send(
            &mut e,
            ArmyOrder::March {
                force: group(),
                to: region("southend"),
                garrison: true
            }
        ),
        Decision::Applied
    );
    step(&mut e, 3);
    assert_eq!(field(&e, 22).fatigue_bp, 0);
    step(&mut e, 14);
    assert_eq!(field(&e, 22).position, region("london"));
    assert_eq!(field(&e, 22).fatigue_bp, 420);
    let mut restored = reload(&e);
    step(&mut e, 1);
    step(&mut restored, 1);
    assert_eq!(e.save_json().unwrap(), restored.save_json().unwrap());
    for n in [22, 23] {
        let u = field(&e, n);
        assert_eq!(u.position, region("southend"));
        assert_eq!(u.posture, Posture::Garrison);
        assert_eq!(u.since, 19);
        assert_eq!(u.fatigue_bp, 450);
        assert!(u.march.is_none());
    }
    assert_eq!(field(&e, 24).position, region("london"));
    step(&mut e, 24);
    assert_eq!(field(&e, 22).organization_bp, 9000);
    assert_eq!(field(&e, 23).organization_bp, 8900);
    assert_eq!(field(&e, 22).fatigue_bp, 0);
}
#[test]
fn replay_dedup_busy_stop_and_conflicting_commands() {
    let mut e = engine();
    let cmd = command(&e, march());
    let receipt = e.step_army(seat(), cmd.clone()).unwrap();
    assert_eq!(receipt.decision, Decision::Applied);
    assert_eq!(field(&e, 23).march.unwrap().legs.len(), 3);
    e = reload(&e);
    let before = e.state_digest().unwrap();
    assert_eq!(e.step_army(seat(), cmd.clone()).unwrap(), receipt);
    assert_eq!(
        e.step_army(
            seat(),
            SetArmy {
                order: ArmyOrder::Stop(unit(22)),
                ..cmd.clone()
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    assert_eq!(before, e.state_digest().unwrap());
    let repair = SetRepair {
        government: cmd.government,
        request: cmd.request,
        region: region("london"),
        value_bp: 0,
    };
    assert!(e.queue(12, seat(), repair).is_err());
    assert_eq!(
        e.step(&[(seat(), repair)], None).unwrap()[0].decision,
        Decision::Conflict
    );
    assert_eq!(send(&mut e, march()), Decision::Busy);
    step(&mut e, 10);
    assert_eq!(field(&e, 22).position, region("gbr3"));
    assert_eq!(send(&mut e, ArmyOrder::Stop(unit(23))), Decision::Applied);
    step(&mut e, 40);
    assert_eq!(field(&e, 22).position, region("gbr3"));
    assert!(field(&e, 22).march.is_none());
}
#[test]
fn reformation_split_merge_and_tie_conserve_roster() {
    let mut e = engine();
    let before = e.audit();
    let split = ArmyOrder::Transfer {
        from: unit(22),
        to: unit(30),
        personnel: 1200,
        equipment: 60,
    };
    assert_eq!(send(&mut e, split), Decision::Applied);
    step(&mut e, 22);
    assert_eq!(field(&e, 30).personnel, 0);
    e = reload(&e);
    step(&mut e, 1);
    assert_eq!(
        (field(&e, 30).personnel, field(&e, 30).equipment),
        (1200, 60)
    );
    assert_eq!(
        send(
            &mut e,
            ArmyOrder::Transfer {
                from: unit(30),
                to: unit(22),
                personnel: 1200,
                equipment: 60
            }
        ),
        Decision::Applied
    );
    step(&mut e, 23);
    assert_eq!(field(&e, 30).personnel, 0);
    assert_eq!(
        send(
            &mut e,
            ArmyOrder::Reform {
                unit: unit(22),
                template: "ns:mobile_v1".into()
            }
        ),
        Decision::Applied
    );
    step(&mut e, 22);
    assert_eq!(field(&e, 22).establishment, 3600);
    step(&mut e, 1);
    let p = e
        .preview_march(seat(), group(), region("southend"))
        .unwrap();
    assert_eq!(p.largest, unit(22));
    assert_eq!(p.speed_kmh, 8);
    assert_eq!(before.personnel, e.audit().personnel);
    assert_eq!(before.equipment, e.audit().equipment);
    assert_eq!(
        send(
            &mut e,
            ArmyOrder::Transfer {
                from: unit(22),
                to: unit(30),
                personnel: u64::MAX,
                equipment: 0
            }
        ),
        Decision::InvalidOrder
    );
}
#[test]
fn authority_closed_crossings_and_split_in_transit() {
    let mut e = engine();
    let seat = seat();
    assert!(
        e.army_view(seat)
            .unwrap()
            .unwrap()
            .units
            .iter()
            .all(|u| u.id != unit(12))
    );
    assert_eq!(
        send(&mut e, ArmyOrder::Stop(unit(12))),
        Decision::Unauthorized
    );
    assert_eq!(
        e.preview_march(seat, Force::Unit(unit(9)), region("calais")),
        Err(Decision::NoRoute)
    );
    assert_eq!(
        e.preview_march(seat, group(), RegionId(999)),
        Err(Decision::UnknownRegion)
    );
    step(&mut e, 19);
    let g = e.view(seat).unwrap().government;
    assert_eq!(send(&mut e, march()), Decision::Applied);
    step(&mut e, 2);
    e.step(
        &[],
        Some(Transition::Partition {
            from: g,
            regions: vec![region("london")],
            units: vec![unit(22)],
        }),
    )
    .unwrap();
    e = reload(&e);
    step(&mut e, 1);
    assert!(field(&e, 23).march.is_none());
    assert_eq!(send(&mut e, march()), Decision::Unauthorized);
    let side = e
        .view(seat)
        .unwrap()
        .authority
        .choices
        .into_iter()
        .find(|x| *x != g)
        .unwrap();
    e.choose_side(seat, side).unwrap();
    let u = field(&e, 22);
    assert_eq!(u.position, region("london"));
    assert!(u.march.is_none() && u.hq.is_none());
    assert_eq!(e.army_view(seat).unwrap().unwrap().units.len(), 1);
}
#[test]
fn succession_invalidates_old_orders_and_replays_deterministically() {
    let mut e = engine();
    step(&mut e, 22);
    let g = e.view(seat()).unwrap().government;
    assert_eq!(send(&mut e, march()), Decision::Applied);
    e.step(&[], Some(Transition::Succeed(g))).unwrap();
    let cmd = command(&e, march());
    assert_eq!(
        e.step_army(seat(), cmd).unwrap().decision,
        Decision::StaleGovernment
    );
    assert!(field(&e, 22).march.is_none());
    assert_eq!(send(&mut e, march()), Decision::Applied);
    let mut b = reload(&e);
    for _ in 0..48 {
        e.step(&[], None).unwrap();
        b.step_with(&[], None, Execution::Parallel).unwrap();
        assert_eq!(e.state_digest().unwrap(), b.state_digest().unwrap());
    }
    assert_eq!(field(&b, 22).position, region("dover"));
}
#[test]
fn invalid_rosters_command_cycles_and_bad_paths_rejected() {
    let (base, a) = inputs();
    for i in 0..7 {
        let mut p = a.clone();
        match i {
            0 => p.army.commands.get_mut("ns:front").unwrap().parent = Some("ns:first".into()),
            1 => p.army.roads[0].km = 0,
            2 => p.army.roads[0].to = "ns:r_calais".into(),
            3 => p.units[0].personnel = u64::MAX,
            4 => p.army.templates.get_mut("ns:line_v1").unwrap().speed_kmh = 0,
            5 => p.army.postings.get_mut("ns:unit_2").unwrap().template = "unknown".into(),
            _ => p.army.templates.get_mut("ns:line_v1").unwrap().until = "1938-01-01".into(),
        }
        let bad = base.clone();
        assert!(bad.with_army(p).is_err());
    }
}

#[test]
fn crossing_requires_explicit_permission_and_respects_direction() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples/map-sample.json");
    let mut src = game_content::map::Source::load(&p).unwrap();
    src.crossings[0].bidirectional = false;
    let base = src.compile(p.parent().unwrap(), "1939-09-01", 3).unwrap();
    let (_, mut pack) = inputs();
    pack.units.truncate(1);
    pack.units[0].region = "demo:central".into();
    pack.army.postings.retain(|k, _| k == "ns:unit_0");
    pack.army.roads.clear();
    let e = Engine::new(base.clone().with_army(pack.clone()).unwrap().opening).unwrap();
    let who = SeatId(0);
    let v = e.view(who).unwrap();
    let id = |name: &str| v.regions.iter().find(|r| r.name == name).unwrap().id;
    let force = Force::Unit(UnitId(0));
    let to = id("demo:island");
    assert_eq!(
        e.preview_march(who, force.clone(), to),
        Err(Decision::NoRoute)
    );
    pack.army.open_crossings.insert("demo:crossing".into(), 5);
    let mut e = Engine::new(base.with_army(pack).unwrap().opening).unwrap();
    let cmd = SetArmy {
        government: v.government,
        request: 1,
        order: ArmyOrder::March {
            force: force.clone(),
            to,
            garrison: true,
        },
    };
    assert_eq!(e.step_army(who, cmd).unwrap().decision, Decision::Applied);
    step(&mut e, 3);
    let a = e.army_view(who).unwrap().unwrap();
    assert_eq!(a.garrisons[0].region, to);
    assert_eq!(a.garrisons[0].personnel, a.units[0].personnel);
    assert_eq!(
        e.preview_march(who, force, id("demo:central")),
        Err(Decision::NoRoute)
    );
}
#[test]
fn assignment_stop_repeated_post_and_reserved_request() {
    let mut e = engine();
    let c = command(&e, march());
    e.queue(
        4,
        seat(),
        SetRepair {
            request: c.request,
            government: c.government,
            region: region("london"),
            value_bp: 1000,
        },
    )
    .unwrap();
    assert_eq!(e.step_army(seat(), c).unwrap().decision, Decision::Conflict);
    let post = ArmyOrder::Post {
        force: group(),
        posture: Posture::Garrison,
    };
    assert_eq!(send(&mut e, post.clone()), Decision::Applied);
    step(&mut e, 4);
    assert_eq!(send(&mut e, post), Decision::Applied);
    assert_eq!(field(&e, 22).since, 1);
    let guard = e.army_view(seat()).unwrap().unwrap().garrisons.remove(0);
    assert_eq!((guard.personnel, guard.equipment), (7680, 624));
    assert_eq!(send(&mut e, march()), Decision::Applied);
    assert!(e.army_view(seat()).unwrap().unwrap().garrisons.is_empty());
    assert_eq!(
        send(
            &mut e,
            ArmyOrder::Assign {
                unit: unit(22),
                hq: None
            }
        ),
        Decision::Busy
    );
    assert_eq!(send(&mut e, ArmyOrder::Stop(unit(22))), Decision::Applied);
    assert_eq!(field(&e, 22).position, region("london"));
}
