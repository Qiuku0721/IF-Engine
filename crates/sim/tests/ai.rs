use game_content::{
    Validated, diplomacy::DiplomacyBook, joint::JointPack, load_packs, map::Source,
};
use game_sim::{
    Execution::{Parallel, Serial},
    hourly::{
        ai::{Advice, Domain},
        diplomacy::{Clause, Status, Terms},
        *,
    },
};
use std::{path::PathBuf, sync::OnceLock};

const A: SeatId = SeatId(0);
const B: SeatId = SeatId(1);
fn root(pack: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(pack)
}
fn build(days: u32) -> Validated {
    let p = root("sample.joint");
    let mut src = Source::load(&p.join("map.json")).unwrap();
    src.days = days;
    src.compile(&p, "1939-09-01", 4)
        .unwrap()
        .with_joint(JointPack::load(&p.join("joint.json")).unwrap())
        .unwrap()
        .with_diplomacy(DiplomacyBook::load(&root("sample.diplomacy/rules.json")).unwrap())
        .unwrap()
        .opening
}
fn content() -> Validated {
    static BASE: OnceLock<Validated> = OnceLock::new();
    BASE.get_or_init(|| build(90)).clone()
}
fn engine() -> Engine {
    Engine::new(content()).unwrap()
}
fn sample(name: &str) -> ControlOrder {
    serde_json::from_str(
        &std::fs::read_to_string(root("sample.ai").join(format!("{name}.json"))).unwrap(),
    )
    .unwrap()
}
fn ai(e: &Engine) -> AiView {
    e.ai_view(A).unwrap()
}
fn cmd(e: &Engine, s: SeatId, order: ControlOrder) -> SetControl {
    SetControl {
        government: e.view(s).unwrap().government,
        request: e.next_request(s).unwrap(),
        order,
    }
}
fn set(e: &mut Engine, s: SeatId, order: ControlOrder) {
    let c = cmd(e, s, order);
    assert_eq!(e.step_control(s, c).unwrap().decision, Decision::Applied);
}
fn at(e: &mut Engine, tick: u64) {
    while ai(e).tick < tick {
        e.step(&[], None).unwrap();
    }
}
fn post(u: u32, posture: Posture) -> ArmyOrder {
    ArmyOrder::Post {
        force: Force::Unit(UnitId(u)),
        posture,
    }
}
fn task(t: Task, tick: u64) -> ControlOrder {
    ControlOrder::Delegate(Mandate {
        task: Some(t),
        task_tick: Some(tick),
        ..Default::default()
    })
}
fn foreign(e: &mut Engine, s: SeatId, order: DiplomaticOrder) {
    let c = SetDiplomacy {
        request: e.next_request(s).unwrap(),
        government: e.view(s).unwrap().government,
        order,
    };
    assert_eq!(e.step_diplomacy(s, c).unwrap().decision, Decision::Applied)
}

#[test]
fn mandate_plans_then_dispatches_four_real_commands_in_order() {
    let mut e = engine();
    set(&mut e, A, sample("national"));
    let v = ai(&e);
    assert!(v.active.is_none() && v.pending.is_some() && v.recent.is_empty());
    let p = v.plan.unwrap();
    assert_eq!(p.obligations, 120);
    assert_eq!(p.goal.unwrap().region, RegionId(3));
    assert_eq!(e.view(A).unwrap().policy.unwrap().production_limit, 100);
    at(&mut e, 2);
    let v = ai(&e);
    assert!(v.active.is_some() && v.pending.is_none());
    assert_eq!(
        v.recent
            .iter()
            .map(|a| a.domain.clone())
            .collect::<Vec<_>>(),
        [
            Domain::Budget,
            Domain::Region(RegionId(2)),
            Domain::Research,
            Domain::Task
        ]
    );
    for (i, a) in v.recent.iter().enumerate() {
        assert_eq!(
            a.receipt,
            Receipt {
                request: i as u64 + 2,
                tick: 1,
                decision: Decision::Applied
            }
        )
    }
    assert_eq!(e.view(A).unwrap().policy.unwrap().production_limit, 10);
    assert_eq!(
        e.technology_view(A)
            .unwrap()
            .unwrap()
            .program
            .plan
            .unwrap()
            .budget,
        8
    );
    assert_eq!(e.joint_view(A).unwrap().unwrap().missions.len(), 1);
    at(&mut e, 48);
    let v = e.view(A).unwrap();
    let f = v.fiscal.unwrap();
    assert_eq!(f.production, 6); // Three batches at two per batch.
    assert!(f.research <= 8);
    assert_eq!(
        (
            v.orders[0].accepted,
            v.orders[0].settled,
            v.orders[0].escrow
        ),
        (60, 120, 0)
    );
    assert_eq!(ai(&e).plan.unwrap().obligations, 0);
    assert_eq!(ai(&e).plan.unwrap().production_gap, Some(0));
    at(&mut e, 72);
    let v = e.view(A).unwrap();
    assert_eq!(v.fiscal.unwrap().production, 0);
    assert_eq!(
        v.regions[3].industry.as_ref().unwrap().other_stocks["ns:kit"],
        180
    );
}

#[test]
fn weekly_advice_is_private_and_never_signs_or_declares() {
    let mut e = engine();
    set(&mut e, A, sample("national"));
    at(&mut e, 169);
    let w = ai(&e).plan.unwrap().weekly.unwrap();
    assert_eq!(w.tick, 168);
    assert!(matches!(w.diplomacy, Some(Advice::DiscussTrade(_))));
    assert!(w.construction.is_some());
    let other = e.ai_view(B).unwrap();
    assert!(other.plan.is_none() && other.active.is_none() && other.recent.is_empty());
    let d = e.diplomacy_view(A).unwrap().unwrap();
    assert!(d.wars.is_empty() && d.treaties.is_empty() && d.decisions.is_empty());
}

#[test]
fn cash_reserve_and_freight_precede_discretionary_spending() {
    let mut e = engine();
    set(
        &mut e,
        A,
        ControlOrder::National(Mandate {
            reserve: 9900,
            production_limit: Some(1000),
            research_limit: Some(100),
            ..Default::default()
        }),
    );
    assert_eq!(ai(&e).plan.unwrap().free, 0);
    at(&mut e, 24);
    let v = e.view(A).unwrap();
    assert_eq!(v.fiscal.unwrap().production, 0);
    assert_eq!(
        e.technology_view(A)
            .unwrap()
            .unwrap()
            .program
            .plan
            .unwrap()
            .budget,
        0
    );
}

#[test]
fn invalid_scopes_and_foreign_authority_fail_closed() {
    let mut e = engine();
    for m in [
        Mandate::default(),
        Mandate {
            stock_target: Some(10),
            repair_max_bp: 10001,
            ..Default::default()
        },
        Mandate {
            task_tick: Some(77),
            ..Default::default()
        },
        Mandate {
            research_limit: Some(1_000_001),
            ..Default::default()
        },
    ] {
        let c = cmd(&e, A, ControlOrder::Delegate(m));
        assert_eq!(
            e.step_control(A, c).unwrap().decision,
            Decision::InvalidOrder
        )
    }
    let mut c = cmd(&e, A, sample("delegate"));
    c.government = e.view(B).unwrap().government;
    assert_eq!(
        e.step_control(A, c).unwrap().decision,
        Decision::Unauthorized
    );
    let c = cmd(&e, A, task(Task::Army(post(0, Posture::Reserve)), 10));
    assert_eq!(
        e.step_control(A, c).unwrap().decision,
        Decision::Unauthorized
    );
    assert!(ai(&e).pending.is_none());
    assert!(serde_json::from_str::<ControlOrder>(r#"{"delegate":{"declare":true}}"#).is_err());
}

#[test]
fn pending_save_replay_cross_type_conflicts_and_queue_share_ids() {
    let mut e = engine();
    let c = cmd(&e, A, sample("national"));
    let r = e.step_control(A, c.clone()).unwrap();
    let saved = e.save_json().unwrap();
    let mut e = Engine::restore_json(content(), &saved).unwrap();
    assert_eq!(e.step_control(A, c.clone()).unwrap(), r);
    assert_eq!(
        e.step_control(
            A,
            SetControl {
                order: ControlOrder::Manual,
                ..c.clone()
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    assert_eq!(saved, e.save_json().unwrap());
    let repair = SetRepair {
        request: c.request,
        government: c.government,
        region: RegionId(2),
        value_bp: 500,
    };
    assert!(e.queue(4, A, repair).is_err());
    e.queue(
        4,
        A,
        SetRepair {
            request: 20,
            ..repair
        },
    )
    .unwrap();
    let replies = e.step(&[(A, repair)], None).unwrap();
    assert_eq!(replies[0].decision, Decision::Conflict);
    assert_eq!(ai(&e).recent[0].receipt.request, 21);
    for request in [20, 21, 22, 23, 24] {
        let mut e = Engine::restore_json(content(), &e.save_json().unwrap()).unwrap();
        assert_eq!(
            e.step_control(
                A,
                SetControl {
                    request,
                    ..c.clone()
                }
            )
            .unwrap()
            .decision,
            Decision::Conflict
        );
    }
}

#[test]
fn explicit_budget_and_repair_override_do_not_block_other_domains() {
    let mut e = engine();
    let government = ai(&e).government;
    set(&mut e, A, sample("national"));
    let policy = Policy {
        production_limit: 2,
        research_first: false,
    };
    e.step_budget(
        A,
        SetBudget {
            government,
            request: 2,
            policy,
        },
    )
    .unwrap();
    let region = RegionId(3);
    e.step(
        &[(
            A,
            SetRepair {
                government,
                request: e.next_request(A).unwrap(),
                region,
                value_bp: 175,
            },
        )],
        None,
    )
    .unwrap();
    at(&mut e, 49);
    let v = e.view(A).unwrap();
    assert_eq!(v.policy, Some(policy));
    assert_eq!(v.regions[3].industry.as_ref().unwrap().repair_bp, 175);
    assert_eq!(ai(&e).manual, [Domain::Budget, Domain::Region(region)]);
    assert!(ai(&e).recent.iter().any(|a| a.domain == Domain::Research));
}

#[test]
fn a_direct_order_preempts_scheduled_military_action() {
    let mut e = engine();
    let government = ai(&e).government;
    set(&mut e, A, task(Task::Army(post(1, Posture::Garrison)), 3));
    at(&mut e, 3);
    let r = e
        .step_army(
            A,
            SetArmy {
                government,
                request: 2,
                order: post(1, Posture::Reserve),
            },
        )
        .unwrap();
    assert_eq!(r.decision, Decision::Applied);
    assert_eq!(ai(&e).manual, [Domain::Task]);
    assert!(ai(&e).recent.is_empty());
    assert_eq!(
        e.army_view(A).unwrap().unwrap().units[0].posture,
        Posture::Reserve
    );
}

#[test]
fn revoked_task_does_not_reappear_after_reload() {
    let mut e = engine();
    set(&mut e, A, task(Task::Army(post(1, Posture::Garrison)), 4));
    at(&mut e, 3);
    set(&mut e, A, ControlOrder::Manual);
    let mut e = Engine::restore_json(content(), &e.save_json().unwrap()).unwrap();
    at(&mut e, 10);
    let v = ai(&e);
    assert!(v.active.is_none() && v.plan.is_none() && v.pending.is_none());
    assert_eq!(e.next_request(A).unwrap(), 3);
}

#[test]
fn mandate_expires_but_executed_orders_are_not_reversed() {
    let mut e = engine();
    set(&mut e, A, sample("delegate"));
    at(&mut e, 121);
    assert!(ai(&e).active.is_none());
    assert_eq!(
        e.army_view(A).unwrap().unwrap().units[0].posture,
        Posture::Garrison
    );
    assert_eq!(e.view(A).unwrap().policy.unwrap().production_limit, 5);
    assert_eq!(e.next_request(A).unwrap(), 4);
}

#[test]
fn unapproved_landing_is_rejected_by_joint_host_once() {
    let mut e = engine();
    let landing =
        serde_json::from_str(&std::fs::read_to_string(root("sample.joint/landing.json")).unwrap())
            .unwrap();
    set(&mut e, A, task(Task::Joint(landing), 3));
    at(&mut e, 50);
    let v = ai(&e);
    assert_eq!(v.recent.len(), 1);
    assert_eq!(v.recent[0].receipt.decision, Decision::Unauthorized);
    assert!(e.joint_view(A).unwrap().unwrap().missions.is_empty());
}

#[test]
fn succession_invalidates_grant_before_scheduled_task() {
    let mut e = engine();
    let old = ai(&e).government;
    set(&mut e, A, task(Task::Army(post(1, Posture::Reserve)), 24));
    at(&mut e, 23);
    e.step(&[], Some(Transition::Succeed(old))).unwrap();
    let mut e = Engine::restore_json(content(), &e.save_json().unwrap()).unwrap();
    let r = e
        .step_control(
            A,
            SetControl {
                government: old,
                request: 2,
                order: sample("national"),
            },
        )
        .unwrap();
    assert_eq!(r.decision, Decision::StaleGovernment);
    let v = ai(&e);
    assert_ne!(v.government, old);
    assert!(v.plan.is_none() && v.active.is_none() && v.recent.is_empty());
}

#[test]
fn automatic_clock_pauses_on_split_and_never_picks_a_side() {
    let mut e = engine();
    set(&mut e, A, sample("national"));
    at(&mut e, 23);
    e.step(
        &[],
        Some(Transition::Split {
            from: ai(&e).government,
            region: RegionId(2),
        }),
    )
    .unwrap();
    assert_eq!(e.auto_advance(A, 50, Serial).unwrap(), AutoStop::ChooseSide);
    assert_eq!(ai(&e).tick, 25);
    let child = e.view(A).unwrap().authority.choices[1];
    e.choose_side(A, child).unwrap();
    assert!(ai(&e).active.is_none() && ai(&e).recent.is_empty());
    assert_eq!(e.auto_advance(A, 2, Serial).unwrap(), AutoStop::Limit);
}

#[test]
fn incoming_treaty_pauses_only_for_unsigned_party() {
    let mut e = engine();
    set(&mut e, A, sample("national"));
    let t = Terms {
        parties: vec![ai(&e).government, e.view(B).unwrap().government],
        public: false,
        deadline: 400,
        until: None,
        clauses: vec![Clause::NonAggression],
    };
    foreign(&mut e, B, DiplomaticOrder::Draft(t));
    assert_eq!(e.auto_advance(A, 1, Serial).unwrap(), AutoStop::Limit);
    let t = e
        .diplomacy_view(B)
        .unwrap()
        .unwrap()
        .treaties
        .pop()
        .unwrap();
    foreign(
        &mut e,
        B,
        DiplomaticOrder::Propose {
            revision: t.revision,
            digest: t.digest,
        },
    );
    assert_eq!(
        e.auto_advance(A, 24, Serial).unwrap(),
        AutoStop::Treaty(t.revision)
    );
    assert_eq!(e.auto_advance(B, 24, Serial).unwrap(), AutoStop::Limit);
    let t = e
        .diplomacy_view(A)
        .unwrap()
        .unwrap()
        .treaties
        .pop()
        .unwrap();
    assert_eq!(t.status, Status::Proposed);
    assert_eq!(t.signatures.len(), 1);
}

#[test]
fn pending_event_stops_before_any_default_choice() {
    let c = load_packs(&[
        root("base"),
        root("sample.engineering"),
        root("sample.events"),
    ])
    .unwrap();
    let mut e = Engine::new(c).unwrap();
    let stop = e.auto_advance(A, 192, Serial).unwrap();
    assert!(matches!(stop, AutoStop::Event(_)));
    let before = e.state_digest().unwrap();
    assert_eq!(e.auto_advance(A, 192, Parallel).unwrap(), stop);
    assert_eq!(before, e.state_digest().unwrap());
}

#[test]
fn old_save_keeps_its_version_until_opt_in() {
    let mut e = engine();
    at(&mut e, 4);
    let json = e.save_json().unwrap();
    assert_eq!(Engine::inspect_json(&json).unwrap().unwrap().format, 13);
    let mut e = Engine::restore_json(content(), &json).unwrap();
    assert_eq!(json, e.save_json().unwrap());
    set(&mut e, A, sample("national"));
    assert_eq!(
        Engine::inspect_json(&e.save_json().unwrap())
            .unwrap()
            .unwrap()
            .format,
        14
    );
}

#[test]
fn serial_parallel_two_nations_match_hourly_through_weekly_review() {
    let mut e = engine();
    set(&mut e, A, sample("national"));
    set(
        &mut e,
        B,
        ControlOrder::National(Mandate {
            production_limit: Some(5),
            research_limit: Some(6),
            ..Default::default()
        }),
    );
    let saved = e.save_json().unwrap();
    let expected = (2..192)
        .map(|_| {
            e.step_with(&[], None, Serial).unwrap();
            e.state_digest().unwrap()
        })
        .collect::<Vec<_>>();
    for threads in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let mut f = Engine::restore_json(content(), &saved).unwrap();
        pool.install(|| {
            for digest in &expected {
                f.step_with(&[], None, Parallel).unwrap();
                assert_eq!(&f.state_digest().unwrap(), digest);
            }
        });
        assert_eq!(e.save_json().unwrap(), f.save_json().unwrap());
    }
}

#[test]
fn year_of_national_control_survives_midyear_restore_and_stops_at_end() {
    let c = build(365);
    let mut direct = Engine::new(c.clone()).unwrap();
    set(&mut direct, A, sample("national"));
    let mut resumed = Engine::restore_json(c.clone(), &direct.save_json().unwrap()).unwrap();
    assert_eq!(
        direct.auto_advance(A, 10000, Serial).unwrap(),
        AutoStop::Finished
    );
    resumed.auto_advance(A, 24 * 180 - 1, Serial).unwrap();
    let mut resumed = Engine::restore_json(c, &resumed.save_json().unwrap()).unwrap();
    assert_eq!(
        resumed.auto_advance(A, 10000, Parallel).unwrap(),
        AutoStop::Finished
    );
    assert_eq!(ai(&direct).tick, 24 * 365);
    assert_eq!(direct.save_json().unwrap(), resumed.save_json().unwrap());
    let t = direct.technology_view(A).unwrap().unwrap();
    assert!(t.program.lines.is_empty() && t.shipments.is_empty());
    assert!(t.program.invested > 0);
}

#[test]
fn unrelated_direct_army_order_does_not_cancel_commercial_transport() {
    let mut e = engine();
    set(&mut e, A, sample("national"));
    let government = ai(&e).government;
    e.step_army(
        A,
        SetArmy {
            government,
            request: 2,
            order: post(1, Posture::Reserve),
        },
    )
    .unwrap();
    at(&mut e, 48);
    assert_eq!(e.view(A).unwrap().orders[0].accepted, 60);
}

#[test]
fn enemy_budget_and_unpublished_draft_cannot_change_the_plan() {
    let mut a = engine();
    let mut b = engine();
    let government = b.view(B).unwrap().government;
    b.step_budget(
        B,
        SetBudget {
            government,
            request: 1,
            policy: Policy {
                production_limit: 0,
                research_first: false,
            },
        },
    )
    .unwrap();
    let t = Terms {
        parties: vec![government, ai(&b).government],
        public: false,
        deadline: 400,
        until: None,
        clauses: vec![Clause::NonAggression],
    };
    foreign(&mut b, B, DiplomaticOrder::Draft(t));
    at(&mut a, 24);
    at(&mut b, 24);
    assert_ne!(a.view(B).unwrap().fiscal, b.view(B).unwrap().fiscal);
    set(&mut a, A, sample("national"));
    set(&mut b, A, sample("national"));
    assert_eq!(ai(&a), ai(&b));
    assert!(b.diplomacy_view(A).unwrap().unwrap().treaties.is_empty());
}

#[test]
fn newly_effective_war_replans_before_next_day_and_revalidates_launch() {
    let mut e = engine();
    let landing =
        serde_json::from_str(&std::fs::read_to_string(root("sample.joint/landing.json")).unwrap())
            .unwrap();
    set(
        &mut e,
        A,
        ControlOrder::National(Mandate {
            task: Some(Task::Joint(landing)),
            task_tick: Some(2),
            ..Default::default()
        }),
    );
    let declaration = serde_json::from_str(
        &std::fs::read_to_string(root("sample.diplomacy/declare.json")).unwrap(),
    )
    .unwrap();
    foreign(&mut e, A, declaration);
    assert!(!ai(&e).plan.unwrap().crisis);
    at(&mut e, 3);
    let v = ai(&e);
    assert_eq!(v.recent[0].receipt.decision, Decision::Applied);
    let p = v.plan.unwrap();
    assert!(p.crisis);
    assert_eq!(p.tick, 3);
    assert_eq!(e.joint_view(A).unwrap().unwrap().missions.len(), 1);
}
