use game_content::{
    Validated,
    battle::BattlePack,
    map::{Compiled, compile_file},
};
use game_sim::{Execution, hourly::*};
use std::{path::Path, sync::OnceLock};

fn base() -> Compiled {
    static BASE: OnceLock<Compiled> = OnceLock::new();
    BASE.get_or_init(|| {
        compile_file(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea/map.json"),
            "1939-09-01",
            512,
            None,
        )
        .unwrap()
    })
    .clone()
}
fn pack() -> BattlePack {
    BattlePack::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea/battle.json"),
    )
    .unwrap()
}
fn scenario(p: BattlePack) -> Validated {
    base().with_battle(p).unwrap().opening
}
const BLUE: SeatId = SeatId(2);
const GOLD: SeatId = SeatId(0);
const LILLE: RegionId = RegionId(37);
const BORDER: RegionId = RegionId(4);
fn play(p: BattlePack) -> Engine {
    Engine::new(scenario(p)).unwrap()
}
fn view(e: &Engine, s: SeatId) -> ArmyView {
    e.army_view(s).unwrap().unwrap()
}
fn report(e: &Engine, s: SeatId) -> BattleView {
    view(e, s).battle.unwrap()
}
fn status(e: &Engine, s: SeatId, i: u32) -> UnitReport {
    report(e, s)
        .units
        .into_iter()
        .find(|r| r.id.0 == i)
        .unwrap()
}
fn field(e: &Engine, s: SeatId, i: u32) -> FormationView {
    view(e, s).units.into_iter().find(|r| r.id.0 == i).unwrap()
}
fn order(e: &mut Engine, s: SeatId, o: ArmyOrder) -> Decision {
    let cmd = SetArmy {
        request: e.next_request(s).unwrap(),
        government: e.view(s).unwrap().government,
        order: o,
    };
    e.step_army(s, cmd).unwrap().decision
}
fn attack() -> ArmyOrder {
    ArmyOrder::Attack {
        force: Force::Unit(UnitId(0)),
        to: BORDER,
    }
}
fn begin(e: &mut Engine) {
    assert_eq!(order(e, BLUE, attack()), Decision::Applied);
}
fn steps(e: &mut Engine, n: usize) {
    for _ in 0..n {
        e.step(&[], None).unwrap();
    }
}
fn tick(e: &Engine) -> u64 {
    e.view(BLUE).unwrap().next_tick
}
fn controlled(e: &Engine, r: RegionId) -> u32 {
    e.controller_country(r).unwrap().0
}

#[test]
fn arrival_deployment_simultaneous_losses_retreat_and_occupation() {
    let mut e = play(pack());
    let initial = e.audit();
    begin(&mut e);
    steps(&mut e, 4);
    assert_eq!(field(&e, BLUE, 0).position, LILLE);
    assert_eq!(controlled(&e, BORDER), GOLD.0);
    steps(&mut e, 1);
    let x = status(&e, BLUE, 0).contact.unwrap();
    assert_eq!(x.site, Site::Land(4));
    assert_eq!(x.ready - x.joined, 2);
    assert_eq!(x.committed, 0);
    assert_eq!(e.audit().personnel, initial.personnel);
    steps(&mut e, 2);
    for (s, i) in [(BLUE, 0), (GOLD, 4)] {
        let r = status(&e, s, i);
        assert!(r.hit > 0 && r.losses.wounded > 0 && r.contact.unwrap().committed > 0);
        assert_eq!(r.losses.dead + r.losses.wounded, r.hit / 10);
    }
    steps(&mut e, 7);
    assert_eq!(controlled(&e, BORDER), BLUE.0);
    let v = e.view(BLUE).unwrap();
    assert_eq!(v.regions[4].owner.0, GOLD.0);
    assert!(v.regions[4].industry.is_some());
    assert!(e.view(GOLD).unwrap().regions[4].industry.is_none());
    let r = report(&e, BLUE);
    assert_eq!(r.occupations.len(), 1);
    assert_eq!(r.occupations[0].tick, 15);
    assert!(!r.front.iter().any(|f| f.own == LILLE && f.enemy == BORDER));
    assert!(r.front.iter().any(|f| f.own == BORDER));
    assert!(r.units.iter().all(|u| u.id.0 < 4));
    assert_eq!(field(&e, BLUE, 0).posture, Posture::Garrison);
    let routed = status(&e, GOLD, 4);
    assert!(routed.movement.unwrap().retreat);
    assert_eq!(field(&e, GOLD, 4).position, BORDER);
    assert!(routed.losses.destroyed > 0);
    steps(&mut e, 9);
    assert_eq!(field(&e, GOLD, 4).position, RegionId(3));
    let output = e.view(BLUE).unwrap().regions[4]
        .industry
        .as_ref()
        .unwrap()
        .last_output
        .unwrap();
    let cell = scenario(pack())
        .scenario()
        .cells
        .iter()
        .find(|x| x.region == "ns:r_bel1")
        .unwrap()
        .base_output;
    assert_eq!(output, cell / 2);
    let mut p = 0;
    let mut gear = 0;
    for r in report(&e, BLUE)
        .units
        .into_iter()
        .chain(report(&e, GOLD).units)
    {
        let l = r.losses;
        p += l.dead + l.wounded;
        gear += l.destroyed + l.repair;
    }
    assert_eq!(initial.personnel, e.audit().personnel + u128::from(p));
    assert_eq!(initial.equipment, e.audit().equipment + u128::from(gear));
    steps(&mut e, 336);
    let l = status(&e, BLUE, 0).losses;
    assert!(l.recovered > 0);
    assert_eq!(l.wounded, 0);
    assert_eq!(field(&e, BLUE, 0).personnel + l.dead, 3600);
}
#[test]
fn frozen_round_replay_parallel_and_save_identity() {
    let c = scenario(pack());
    let mut e = Engine::new(c.clone()).unwrap();
    begin(&mut e);
    steps(&mut e, 8);
    let save = e.save_json().unwrap();
    assert_eq!(Engine::inspect_json(&save).unwrap().unwrap().format, 10);
    let mut b = Engine::restore_json(c, &save).unwrap();
    for _ in 0..42 {
        e.step(&[], None).unwrap();
        b.step_with(&[], None, Execution::Parallel).unwrap();
        assert_eq!(e.state_digest().unwrap(), b.state_digest().unwrap());
    }
    assert_eq!(e.save_json().unwrap(), b.save_json().unwrap());
}
#[test]
fn capacity_partial_last_and_reserves() {
    let mut p = pack();
    p.roster.army.postings.get_mut("ns:bravo").unwrap().reserve = false;
    p.rules.ground.get_mut("generic").unwrap().capacity = 4100;
    let mut e = play(p);
    assert_eq!(
        order(
            &mut e,
            BLUE,
            ArmyOrder::Attack {
                force: Force::Command("ns:west".into()),
                to: BORDER
            }
        ),
        Decision::Applied
    );
    steps(&mut e, 11);
    let a = status(&e, BLUE, 0).contact.unwrap();
    let b = status(&e, BLUE, 1).contact.unwrap();
    assert_eq!(a.committed + b.committed, 4100);
    assert!(b.committed > 0 && b.committed < 6000);
    assert!(status(&e, GOLD, 4).contact.unwrap().committed <= 2200);
}
#[test]
fn opposing_orders_meet_on_the_edge_then_finish_remaining_distance() {
    let mut e = play(pack());
    begin(&mut e);
    assert_eq!(
        order(
            &mut e,
            GOLD,
            ArmyOrder::Attack {
                force: Force::Unit(UnitId(4)),
                to: LILLE
            }
        ),
        Decision::Applied
    );
    steps(&mut e, 3);
    for (s, i, pos) in [(BLUE, 0, LILLE), (GOLD, 4, BORDER)] {
        assert_eq!(field(&e, s, i).position, pos);
        let r = status(&e, s, i);
        assert_eq!(r.contact.unwrap().site, Site::Edge(4, 37));
        let m = r.movement.unwrap();
        assert!(m.progress > 0 && m.progress < m.distance);
    }
    let held = status(&e, BLUE, 0).movement.unwrap().progress;
    steps(&mut e, 1);
    assert_eq!(status(&e, BLUE, 0).movement.unwrap().progress, held);
    assert_eq!(
        order(&mut e, GOLD, ArmyOrder::Withdraw(UnitId(4))),
        Decision::Applied
    );
    assert_eq!(field(&e, BLUE, 0).position, LILLE);
    steps(&mut e, 3);
    assert_eq!(field(&e, BLUE, 0).position, BORDER);
}
#[test]
fn voluntary_retreat_does_not_give_control_and_neutral_orders_fail() {
    let mut e = play(pack());
    assert_eq!(order(&mut e, GOLD, attack()), Decision::Unauthorized);
    assert_eq!(
        order(
            &mut e,
            BLUE,
            ArmyOrder::Attack {
                force: Force::Unit(UnitId(0)),
                to: RegionId(13)
            }
        ),
        Decision::Unauthorized
    );
    begin(&mut e);
    steps(&mut e, 8);
    let l = status(&e, GOLD, 4).losses;
    assert_eq!(
        order(&mut e, BLUE, ArmyOrder::Withdraw(UnitId(0))),
        Decision::Applied
    );
    steps(&mut e, 5);
    assert_eq!(controlled(&e, BORDER), GOLD.0);
    assert_eq!(status(&e, GOLD, 4).losses, l);
    assert_eq!(controlled(&e, field(&e, BLUE, 0).position), BLUE.0);
}
#[test]
fn three_consecutive_hours_cut_off_prisoner_ledger() {
    let mut p = pack();
    for to in ["bel0", "brugge", "gent", "mons"] {
        p.roster.army.roads.push(game_content::army::Road {
            from: "ns:r_bel1".into(),
            to: format!("ns:r_{to}"),
            km: 16,
            speed_bp: 0,
        });
    }
    let mut e = play(p.clone());
    begin(&mut e);
    while status(&e, GOLD, 4).trapped == 0 && tick(&e) < 30 {
        steps(&mut e, 1);
    }
    assert_eq!(status(&e, GOLD, 4).trapped, 1);
    steps(&mut e, 1);
    assert_eq!(status(&e, GOLD, 4).trapped, 2);
    assert_eq!(controlled(&e, BORDER), GOLD.0);
    let mut b = Engine::restore_json(scenario(p), &e.save_json().unwrap()).unwrap();
    steps(&mut b, 1);
    let l = status(&b, GOLD, 4).losses;
    assert!(l.prisoners > 0 && l.seized > 0);
    assert_eq!(l.captor.unwrap().slot, BLUE.0);
    assert_eq!(l.prisoners + l.dead + l.wounded, 2200);
    assert_eq!(field(&b, GOLD, 4).personnel, 0);
    assert_eq!(controlled(&b, BORDER), BLUE.0);
    steps(&mut b, 336);
    let l = status(&b, GOLD, 4).losses;
    assert_eq!(l.wounded, 0);
    assert!(l.pool > 0);
    assert_eq!(field(&b, GOLD, 4).personnel, 0);
}
#[test]
fn supplies_debit_depot_and_only_credit_on_arrival() {
    let mut p = pack();
    p.roster.army.default_km = 32;
    let mut e = play(p);
    steps(&mut e, 24);
    let b = report(&e, BLUE);
    assert!(b.inbound[0] > 0);
    let s = status(&e, BLUE, 0);
    assert_eq!(s.used, [12, 0, 0]);
    assert_eq!(s.stores[0], 36);
    steps(&mut e, 1);
    assert_eq!(status(&e, BLUE, 0).stores[0], 36);
    steps(&mut e, 1);
    assert!(status(&e, BLUE, 0).stores[0] > 36);
}
#[test]
fn empty_fuel_stops_attack_but_allows_withdrawal() {
    let mut p = pack();
    p.rules.profiles.get_mut("ns:mobile_v1").unwrap().carry[2] = 0;
    let mut e = play(p);
    assert_eq!(
        order(
            &mut e,
            BLUE,
            ArmyOrder::Attack {
                force: Force::Unit(UnitId(1)),
                to: BORDER
            }
        ),
        Decision::Applied
    );
    steps(&mut e, 10);
    let r = status(&e, BLUE, 1);
    assert_eq!(r.satisfaction[2], 0);
    assert_eq!(r.movement.unwrap().progress, 0);
    assert_eq!(
        order(&mut e, BLUE, ArmyOrder::Withdraw(UnitId(1))),
        Decision::Applied
    );
    assert_eq!(field(&e, BLUE, 1).position, LILLE);
}
#[test]
fn ceasefire_boundary_prevents_an_extra_hit() {
    let mut p = pack();
    p.rules.end_tick = 10;
    let mut e = play(p);
    begin(&mut e);
    steps(&mut e, 9);
    let losses = status(&e, BLUE, 0).losses;
    assert!(losses.dead > 0);
    steps(&mut e, 1);
    let r = status(&e, BLUE, 0);
    assert_eq!(r.losses, losses);
    assert!(r.contact.is_none());
    assert!(report(&e, BLUE).front.is_empty());
    assert_eq!(controlled(&e, BORDER), GOLD.0);
}
#[test]
fn malformed_battle_packs_fail_before_activation() {
    for i in 0..6 {
        let mut p = pack();
        match i {
            0 => p.rules.sides[0] = p.rules.sides[1].clone(),
            1 => {
                p.rules.depots.insert("ns:sea".into(), [1, 1]);
            }
            2 => p.rules.end_tick = 0,
            3 => p.rules.profiles.clear(),
            4 => p.rules.ground.get_mut("generic").unwrap().capacity = 0,
            _ => p.rules.profiles.get_mut("ns:line_v1").unwrap().fire = u32::MAX,
        }
        assert!(base().with_battle(p).is_err());
    }
}

#[test]
fn supply_convoy_is_debited_once_when_destination_is_vacated() {
    let mut p = pack();
    p.roster.army.default_km = 160;
    for (from, to) in [("ns:r_lille", "ns:r_bel1"), ("ns:r_bel1", "ns:r_lille")] {
        p.roster.army.roads.push(game_content::army::Road {
            from: from.into(),
            to: to.into(),
            km: 16,
            speed_bp: 10000,
        });
    }
    let c = scenario(p);
    let mut e = Engine::new(c.clone()).unwrap();
    steps(&mut e, 24);
    let s = status(&e, BLUE, 0);
    assert_eq!(s.stores[0], 36);
    let depot = &report(&e, BLUE).depots[0];
    let cell = c
        .scenario()
        .cells
        .iter()
        .find(|x| x.region == "ns:r_arras")
        .unwrap();
    assert_eq!(
        cell.opening + cell.base_output,
        depot.1[0] + report(&e, BLUE).inbound[0]
    );
    begin(&mut e);
    steps(&mut e, 6);
    let save = e.save_json().unwrap();
    e = Engine::restore_json(c, &save).unwrap();
    steps(&mut e, 5);
    let r = status(&e, BLUE, 0);
    assert_eq!(r.interrupted[0], 12);
    assert_eq!(r.stores[0] + r.used[0], 48);
    steps(&mut e, 6);
    assert_eq!(status(&e, BLUE, 0).interrupted, r.interrupted);
}
#[test]
fn separate_battles_replay_on_different_thread_counts() {
    let mut p = pack();
    p.roster
        .units
        .iter_mut()
        .find(|u| u.id == "ns:hotel")
        .unwrap()
        .region = "ns:r_mons".into();
    let c = scenario(p);
    let mut e = Engine::new(c.clone()).unwrap();
    begin(&mut e);
    assert_eq!(
        order(
            &mut e,
            BLUE,
            ArmyOrder::Attack {
                force: Force::Unit(UnitId(3)),
                to: RegionId(41)
            }
        ),
        Decision::Applied
    );
    let save = e.save_json().unwrap();
    let mut expected = vec![];
    for _ in 0..24 {
        steps(&mut e, 1);
        expected.push(e.state_digest().unwrap());
    }
    for n in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        let mut replay = Engine::restore_json(c.clone(), &save).unwrap();
        pool.install(|| {
            for hash in &expected {
                replay.step_with(&[], None, Execution::Parallel).unwrap();
                assert_eq!(&replay.state_digest().unwrap(), hash);
                if tick(&replay) == 10 {
                    assert!(
                        status(&replay, BLUE, 0).contact.is_some()
                            && status(&replay, BLUE, 3).contact.is_some()
                    );
                }
            }
        });
    }
}
#[test]
fn combat_kit_shortage_reduces_fire_and_organization_recovery() {
    let mut p = pack();
    let profile = p.rules.profiles.get_mut("ns:line_v1").unwrap();
    profile.carry = [0; 3];
    let mut scarce = play(p);
    let mut normal = play(pack());
    for e in [&mut normal, &mut scarce] {
        begin(e);
        steps(e, 8);
    }
    assert!(status(&scarce, GOLD, 4).hit < status(&normal, GOLD, 4).hit);
    assert_eq!(status(&scarce, BLUE, 0).satisfaction, [0, 0, 10000]);
    assert_eq!(field(&scarce, GOLD, 7).organization_bp, 8200);
    assert!(field(&normal, GOLD, 7).organization_bp > 8200);
}
#[test]
fn exact_fourteen_day_return_and_no_duplicate_wounds() {
    let mut e = play(pack());
    begin(&mut e);
    steps(&mut e, 7);
    let first = status(&e, BLUE, 0).losses.wounded;
    assert!(first > 0);
    steps(&mut e, 335);
    assert_eq!(status(&e, BLUE, 0).losses.recovered, 0);
    steps(&mut e, 1);
    assert_eq!(status(&e, BLUE, 0).losses.recovered, first);
}

#[test]
fn end_of_campaign_does_not_reserve_undeliverable_stores() {
    let mut e = play(pack());
    begin(&mut e);
    steps(&mut e, 2159);
    for seat in [BLUE, GOLD] {
        assert_eq!(report(&e, seat).inbound, [0; 3]);
    }
    let snapshot = e.save_json().unwrap();
    assert!(e.step(&[], None).is_err());
    assert_eq!(snapshot, e.save_json().unwrap());
}
