use game_content::{Validated, load_packs};
use game_sim::hourly::*;
use std::path::PathBuf;

const PLAYER: SeatId = SeatId(0);

#[test]
fn g01_day_boundaries_and_regular_hours() {
    use Phase::*;
    let order = |tick| phases(tick).collect::<Vec<_>>();
    assert_eq!(
        order(0),
        [
            Freeze, Boundary, Commands, Arrivals, DayStart, Activity, Results, Planning, Commit
        ]
    );
    assert_eq!(
        order(1),
        [
            Freeze, Boundary, Commands, Arrivals, Activity, Results, Planning, Commit
        ]
    );
    assert_eq!(
        order(23),
        [
            Freeze, Boundary, Commands, Arrivals, Activity, Results, Economy, Politics, Planning,
            Commit
        ]
    );
    assert_eq!(order(24), order(0));
    let mut engine = Engine::new(pack()).unwrap();
    let gov = engine.view(PLAYER).unwrap().government;
    assert!(engine.step(&[], Some(Transition::Succeed(gov))).is_err());
    assert_eq!(engine.view(PLAYER).unwrap().next_tick, 0);
}
fn pack() -> Validated {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    load_packs(&[root.join("base"), root.join("sample.harvest")]).unwrap()
}
fn setting(e: &Engine, request: u64, value_bp: u16) -> SetRepair {
    SetRepair {
        request,
        government: e.view(PLAYER).unwrap().government,
        region: RegionId(0),
        value_bp,
    }
}
fn industry(e: &Engine) -> Industry {
    e.view(PLAYER).unwrap().regions[0].industry.clone().unwrap()
}
fn until_close(e: &mut Engine) {
    for _ in 0..23 {
        e.step(&[], None).unwrap();
    }
}

#[test]
fn succession_after_close_and_reload() {
    let mut e = Engine::new(pack()).unwrap();
    until_close(&mut e);
    let command = setting(&e, 1, 4000);
    let outcome = Transition::Succeed(command.government);
    let applied = e.step(&[(PLAYER, command)], Some(outcome)).unwrap()[0];
    assert_eq!(applied.tick, 23);
    assert_eq!(applied.decision, Decision::Applied);
    assert_eq!(industry(&e).stock, 67);
    assert_eq!(industry(&e).last_output, Some(66));
    assert_eq!(e.view(PLAYER).unwrap().government, command.government);
    let snapshot = e.save_json().unwrap();
    let mut restored = Engine::restore_json(pack(), &snapshot).unwrap();
    let stale = setting(&e, 2, 9000);
    for engine in [&mut e, &mut restored] {
        let answers = engine
            .step(&[(PLAYER, command), (PLAYER, stale)], None)
            .unwrap();
        assert_eq!(answers[0], applied);
        assert_eq!(answers[1].decision, Decision::StaleGovernment);
        assert_eq!(industry(engine).stock, 67);
        let fresh = setting(engine, 3, 2000);
        assert_ne!(fresh.government, command.government);
        assert_eq!(
            engine.step(&[(PLAYER, fresh)], None).unwrap()[0].decision,
            Decision::Applied
        );
        assert_eq!(industry(engine).repair_bp, 2000);
    }
    assert_eq!(restored.save_json().unwrap(), e.save_json().unwrap());
}

#[test]
fn split_removes_private_fields_and_rejects_old_control() {
    let mut s = pack().scenario().clone();
    s.contracts.clear();
    s.regions[1].controller = s.regions[0].controller.clone();
    let content = Validated::new(s, vec![]).unwrap();
    let mut e = Engine::new(content.clone()).unwrap();
    until_close(&mut e);
    let cmd = setting(&e, 1, 3000);
    e.step(
        &[],
        Some(Transition::Split {
            from: cmd.government,
            region: cmd.region,
        }),
    )
    .unwrap();
    let before = e.view(PLAYER).unwrap();
    assert!(before.regions[0].industry.is_some());
    let mut e = Engine::restore_json(content, &e.save_json().unwrap()).unwrap();
    assert_eq!(
        e.step(&[(PLAYER, cmd)], None).unwrap()[0].decision,
        Decision::Unauthorized
    );
    let after = e.view(PLAYER).unwrap();
    assert_eq!(after.regions[0].owner, before.regions[0].owner);
    assert_ne!(after.regions[0].controller, before.regions[0].controller);
    assert!(after.regions[0].industry.is_none());
    assert!(after.regions[1].industry.is_some());
}

#[test]
fn ordered_writes_retries_and_seat_authorization() {
    let mut e = Engine::new(pack()).unwrap();
    let a = setting(&e, 1, 2000);
    let b = setting(&e, 2, 4000);
    let c = setting(&e, 1, 7000);
    let bad = setting(&e, 3, 10001);
    let other = SetRepair {
        request: 4,
        region: RegionId(1),
        ..a
    };
    let responses = e
        .step(
            &[
                (PLAYER, a),
                (PLAYER, b),
                (PLAYER, a),
                (PLAYER, c),
                (SeatId(1), a),
                (PLAYER, bad),
                (PLAYER, other),
            ],
            None,
        )
        .unwrap();
    use Decision::*;
    assert_eq!(
        responses.iter().map(|r| r.decision).collect::<Vec<_>>(),
        [
            Applied,
            Applied,
            Applied,
            Conflict,
            Unauthorized,
            InvalidRatio,
            Unauthorized
        ]
    );
    assert_eq!(industry(&e).repair_bp, 4000);
    assert!(e.view(SeatId(1)).unwrap().regions[0].industry.is_none());
    assert!(e.view(SeatId(99)).is_err());
}

#[test]
fn failed_close_rolls_back_requests_clock_and_output() {
    let mut s = pack().scenario().clone();
    s.cells[0].opening = u64::MAX;
    let content = Validated::new(s, vec![]).unwrap();
    let mut e = Engine::new(content).unwrap();
    until_close(&mut e);
    let before = e.save_json().unwrap();
    let command = setting(&e, 1, 4000);
    assert!(e.step(&[(PLAYER, command)], None).is_err());
    assert_eq!(before, e.save_json().unwrap());
    assert!(Engine::restore_json(pack(), &before).is_err());
    let retry = setting(&e, 1, 10000);
    assert_eq!(
        e.step(&[(PLAYER, retry)], None).unwrap()[0].decision,
        Decision::Applied
    );
    assert_eq!(industry(&e).last_output, Some(0));
}
