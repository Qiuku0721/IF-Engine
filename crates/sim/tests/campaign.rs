use game_content::{Validated, load_packs};
use game_sim::{
    Execution,
    hourly::{campaign::*, *},
};
use std::{path::PathBuf, sync::OnceLock};
fn content() -> Validated {
    static C: OnceLock<Validated> = OnceLock::new();
    C.get_or_init(|| {
        load_packs(&[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.corridor")])
            .unwrap()
    })
    .clone()
}
fn run(e: &mut Engine, end: u64, execution: Execution) {
    while e.next_tick() < end {
        e.step_with(&[], None, execution).unwrap();
    }
}
fn report(e: &Engine, i: u32) -> campaign::Report {
    e.view(SeatId(i)).unwrap().campaign.unwrap()
}
fn repair(e: &Engine, i: u32, region: &str) -> SetRepair {
    SetRepair {
        request: 1,
        government: e.view(SeatId(i)).unwrap().government,
        region: RegionId(
            content()
                .scenario()
                .regions
                .iter()
                .position(|r| r.id == region)
                .unwrap() as u32,
        ),
        value_bp: 9000,
    }
}
#[test]
fn third_country_and_daily_results_survive_resume() {
    let c = content();
    let mut e = Engine::new(c.clone()).unwrap();
    assert_eq!(c.playable().count(), 2);
    let cmd = repair(&e, 2, "earth:r_irl");
    assert!(e.queue(1, SeatId(2), cmd).is_err());
    assert!(e.step(&[(SeatId(2), cmd)], None).is_err());
    run(&mut e, 23, Execution::Serial);
    assert_eq!(report(&e, 0).day, 0);
    run(&mut e, 24 * 12, Execution::Serial);
    assert!(e.ai_view(SeatId(2)).unwrap().active.is_some());
    let mut resumed = Engine::restore_json(c.clone(), &e.save_json().unwrap()).unwrap();
    run(&mut e, 720, Execution::Serial);
    run(&mut resumed, 720, Execution::Parallel);
    assert_eq!(e.save_json().unwrap(), resumed.save_json().unwrap());
    for seat in 0..3 {
        let r = report(&e, seat);
        assert_eq!(r.personal, Some(Status::Won), "{r:?}");
        assert_eq!(r.shared, Some(Status::Won), "{r:?}");
        assert!(r.progress.iter().all(|g| {
            g.goal
                .country
                .as_ref()
                .is_none_or(|k| k == &c.scenario().countries[seat as usize])
        }));
        assert_eq!(
            r.messages
                .iter()
                .filter(|m| m.kind == Notice::Final)
                .count(),
            1
        );
    }
    let mut restored = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    assert!(restored.step(&[], None).is_err());
    assert_eq!(report(&restored, 0), report(&e, 0));
}
#[test]
fn repair_tradeoff_loses_personal_goal_only() {
    let mut e = Engine::new(content()).unwrap();
    let cmd = repair(&e, 0, "earth:r_gbr");
    assert_eq!(
        e.step(&[(SeatId(0), cmd)], None).unwrap()[0].decision,
        Decision::Applied
    );
    run(&mut e, 720, Execution::Serial);
    let r = report(&e, 0);
    assert_eq!(r.personal, Some(Status::Lost));
    assert!(
        r.messages
            .iter()
            .any(|m| m.kind == Notice::RepairChanged(9000) && m.day == 1)
    );
    assert_eq!(r.shared, Some(Status::Won));
    assert_eq!(report(&e, 1).personal, Some(Status::Won));
    let focus = e
        .campaign_report(SeatId(0), Some(Frequency::Focus))
        .unwrap()
        .unwrap();
    assert!(focus.messages.len() < r.messages.len());
    assert!(
        focus
            .messages
            .iter()
            .any(|m| m.kind == Notice::LastChance && m.day == 25)
    );
    assert!(
        focus
            .messages
            .iter()
            .any(|m| m.kind == Notice::Lost && m.day == 26)
    );
    assert!(!focus.messages.iter().any(|m| m.kind == Notice::Weekly));
}

#[test]
fn signed_promises_settle_once_and_combined_goals_ignore_declaration_order() {
    let c =
        load_packs(&[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.compact")])
            .unwrap();
    let id =
        |k: &str| RegionId(c.scenario().regions.iter().position(|r| r.id == k).unwrap() as u32);
    let from = id("earth:r_fra");
    let to = id("earth:r_bel");
    let stock = |e: &Engine, seat: u32, id: RegionId| {
        e.view(SeatId(seat)).unwrap().regions[id.0 as usize]
            .industry
            .as_ref()
            .unwrap()
            .stock
    };
    assert_eq!(Engine::rules_capability(&c), "rules-v1.0/campaign-18");
    for breach in [false, true] {
        let mut e = Engine::new(c.clone()).unwrap();
        if breach {
            let cmd = SetRepair {
                request: 1,
                government: e.view(SeatId(0)).unwrap().government,
                region: from,
                value_bp: 10000,
            };
            assert_eq!(
                e.step(&[(SeatId(0), cmd)], None).unwrap()[0].decision,
                Decision::Applied
            );
        }
        run(&mut e, 119, Execution::Serial);
        assert_eq!(report(&e, 0).pledges[0].outcome, Outcome::Scheduled);
        run(&mut e, 120, Execution::Serial);
        let day5 = report(&e, 0);
        let sent = if breach { 10 } else { 60 };
        assert_eq!(day5.pledges[0].outcome, Outcome::InTransit);
        assert_eq!(day5.pledges[0].balance.sent, sent);
        assert_eq!(stock(&e, 0, from), 20);
        assert_eq!(stock(&e, 1, to), 10);
        assert_eq!(day5.pledges[1].outcome, Outcome::Conditional);
        let save = e.save_json().unwrap();
        let mut restored = Engine::restore_json(c.clone(), &save).unwrap();
        run(&mut e, 168, Execution::Serial);
        assert_eq!(stock(&e, 1, to), 10 + sent);
        let r = report(&e, 0);
        assert_eq!(
            r.pledges[0].outcome,
            if breach {
                Outcome::Breached
            } else {
                Outcome::Fulfilled
            }
        );
        assert_eq!(
            r.pledges[1].outcome,
            if breach {
                Outcome::Cancelled
            } else {
                Outcome::Scheduled
            }
        );
        run(&mut e, 336, Execution::Serial);
        run(&mut restored, 336, Execution::Parallel);
        assert_eq!(e.save_json().unwrap(), restored.save_json().unwrap());
        let end = report(&e, 0);
        assert_eq!(end.personal, Some(Status::Won));
        assert_eq!(
            end.shared,
            Some(if breach { Status::Lost } else { Status::Won })
        );
        assert_eq!(end.progress[0].actual, if breach { 1 } else { 3 });
        assert_eq!(end.pledges[1].balance.received, if breach { 0 } else { 20 });
        assert_eq!(
            (stock(&e, 0, from), stock(&e, 1, to)),
            if breach { (20, 20) } else { (130, 50) }
        );
        assert_eq!(
            end.messages
                .iter()
                .filter(|m| m.kind == Notice::Final)
                .count(),
            1
        );
        assert_eq!(
            report(
                &Engine::restore_json(c.clone(), &e.save_json().unwrap()).unwrap(),
                0
            ),
            end
        );
    }
}
