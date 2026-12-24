use game_content::{
    Validated, battle::BattlePack, diplomacy::DiplomacyBook, joint::JointPack, map::compile_file,
    technology::TechnologyPack,
};
use game_sim::{
    Execution,
    hourly::{
        DiplomaticOrder::*,
        diplomacy::{Clause::*, *},
        *,
    },
};
use std::{path::PathBuf, sync::OnceLock};
const A: SeatId = SeatId(0);
const B: SeatId = SeatId(1);
const F: SeatId = SeatId(2);
fn root(pack: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(pack)
}
fn rules(war: bool) -> DiplomacyBook {
    DiplomacyBook {
        opening_goal: war.then(|| "defend".into()),
        require_licenses: true,
        require_transit: true,
    }
}
fn joint(war: bool) -> Validated {
    static BASE: OnceLock<Validated> = OnceLock::new();
    BASE.get_or_init(|| {
        let p = root("sample.joint");
        compile_file(&p.join("map.json"), "1939-09-01", 4, None)
            .unwrap()
            .with_joint(JointPack::load(&p.join("joint.json")).unwrap())
            .unwrap()
            .opening
    })
    .clone()
    .with_diplomacy(rules(war))
    .unwrap()
}
fn north(tech: bool, cut: bool) -> Validated {
    let p = root("sample.northsea");
    let mut battle = BattlePack::load(&p.join("battle.json")).unwrap();
    if cut {
        for to in ["bel0", "brugge", "gent", "mons"] {
            battle.roster.army.roads.push(game_content::army::Road {
                from: "ns:r_bel1".into(),
                to: format!("ns:r_{to}"),
                km: 16,
                speed_bp: 0,
            });
        }
    }
    let mut base = compile_file(&p.join("map.json"), "1939-09-01", 512, None)
        .unwrap()
        .with_battle(battle)
        .unwrap();
    if tech {
        base = base
            .with_technology(TechnologyPack::load(&p.join("technology.json")).unwrap())
            .unwrap()
    }
    base.with_diplomacy(rules(!tech)).unwrap().opening
}
fn engine(war: bool) -> Engine {
    Engine::new(joint(war)).unwrap()
}
fn view(e: &Engine, s: SeatId) -> DiplomacyView {
    e.diplomacy_view(s).unwrap().unwrap()
}
fn gov(e: &Engine, s: SeatId) -> GovernmentId {
    e.view(s).unwrap().government
}
fn at(e: &mut Engine, end: u64) {
    let start = e.view(A).unwrap().next_tick;
    assert!(start <= end);
    for _ in start..end {
        e.step(&[], None).unwrap();
    }
}
fn tick(e: &mut Engine) {
    e.step(&[], None).unwrap();
}
fn terms(e: &Engine, a: SeatId, b: SeatId, clauses: Vec<Clause>) -> Terms {
    Terms {
        parties: vec![gov(e, a), gov(e, b)],
        public: false,
        deadline: 400,
        until: None,
        clauses,
    }
}
fn cmd(e: &Engine, s: SeatId, order: DiplomaticOrder) -> SetDiplomacy {
    SetDiplomacy {
        request: e.next_request(s).unwrap(),
        government: gov(e, s),
        order,
    }
}
fn send(e: &mut Engine, s: SeatId, order: DiplomaticOrder) -> Decision {
    e.step_diplomacy(s, cmd(e, s, order)).unwrap().decision
}
fn ok(e: &mut Engine, s: SeatId, order: DiplomaticOrder) {
    assert_eq!(send(e, s, order), Decision::Applied)
}
fn propose(e: &mut Engine, a: SeatId, t: Terms) -> Treaty {
    ok(e, a, Draft(t));
    let r = view(e, a).treaties.pop().unwrap();
    ok(
        e,
        a,
        Propose {
            revision: r.revision,
            digest: r.digest.clone(),
        },
    );
    r
}
fn approval(r: &Treaty) -> DiplomaticOrder {
    Approve {
        revision: r.revision,
        digest: r.digest.clone(),
    }
}
fn ratify(e: &mut Engine, a: SeatId, b: SeatId, t: Terms) {
    let r = propose(e, a, t);
    ok(e, b, approval(&r))
}
fn sign(e: &mut Engine, clauses: Vec<Clause>) {
    ratify(e, A, B, terms(e, A, B, clauses))
}
fn declare(e: &Engine, breach: bool) -> DiplomaticOrder {
    Declare {
        target: gov(e, B),
        goal: "secure port".into(),
        areas: vec![],
        breach,
    }
}
fn launch(e: &mut Engine, s: SeatId, name: &str) -> Decision {
    let order = serde_json::from_str(
        &std::fs::read_to_string(root("sample.joint").join(format!("{name}.json"))).unwrap(),
    )
    .unwrap();
    e.step_joint(
        s,
        SetJoint {
            order,
            government: gov(e, s),
            request: e.next_request(s).unwrap(),
        },
    )
    .unwrap()
    .decision
}
fn field(e: &mut Engine, s: SeatId, order: ArmyOrder) -> Decision {
    e.step_army(
        s,
        SetArmy {
            order,
            government: gov(e, s),
            request: e.next_request(s).unwrap(),
        },
    )
    .unwrap()
    .decision
}
fn report(e: &Engine, s: SeatId, id: u32) -> UnitReport {
    e.army_view(s)
        .unwrap()
        .unwrap()
        .battle
        .unwrap()
        .units
        .into_iter()
        .find(|r| r.id.0 == id)
        .unwrap()
}
fn attack() -> ArmyOrder {
    ArmyOrder::Attack {
        force: Force::Unit(UnitId(0)),
        to: RegionId(4),
    }
}
fn truce(e: &Engine, a: SeatId, b: SeatId, areas: Vec<String>, until: u64) -> Terms {
    Terms {
        until: Some(until),
        ..terms(e, a, b, vec![Ceasefire { war: 1, areas }])
    }
}
fn peace() -> Clause {
    Peace {
        war: 1,
        withdraw_hours: None,
    }
}
fn payment(total: u64) -> Clause {
    Payment {
        payer: 1,
        payee: 0,
        total,
        installment: total.min(100),
        period: 8,
    }
}

#[test]
fn declaration_needs_authority_goal_and_next_boundary() {
    let mut e = engine(false);
    assert_eq!(launch(&mut e, A, "landing"), Decision::Unauthorized);
    let mut c = cmd(&e, A, declare(&e, false));
    c.government = gov(&e, B);
    assert_eq!(
        e.step_diplomacy(A, c).unwrap().decision,
        Decision::Unauthorized
    );
    let mut order = declare(&e, false);
    if let Declare { goal, .. } = &mut order {
        goal.clear()
    }
    assert_eq!(send(&mut e, A, order), Decision::InvalidOrder);
    let v = e.state_digest().unwrap();
    assert_eq!(
        e.preview_diplomacy(A, declare(&e, false)).unwrap(),
        Decision::Applied
    );
    assert_eq!(v, e.state_digest().unwrap());
    let order = declare(&e, false);
    ok(&mut e, A, order);
    assert!(view(&e, A).wars.is_empty());
    assert_eq!(launch(&mut e, A, "landing"), Decision::Applied);
    assert_eq!(view(&e, B).wars[0].members[0].joined, 4);
}
#[test]
fn neutrality_requires_explicit_breach_and_is_remembered() {
    let mut e = engine(false);
    sign(&mut e, vec![Neutrality]);
    let o = declare(&e, false);
    assert_eq!(send(&mut e, A, o), Decision::Unauthorized);
    let o = declare(&e, true);
    ok(&mut e, A, o);
    tick(&mut e);
    let v = view(&e, B);
    assert_eq!(v.relations[0].breaches, 1);
    assert_eq!(v.treaties[0].status, Status::Breached);
    assert_eq!(v.wars[0].status, WarStatus::War);
}
#[test]
fn revision_requires_the_same_digest_and_resets_approval() {
    let mut e = engine(false);
    let t = terms(&e, A, B, vec![NonAggression]);
    ok(&mut e, A, Draft(t.clone()));
    assert!(view(&e, B).treaties.is_empty());
    let digest = view(&e, A).treaties[0].digest.clone();
    ok(
        &mut e,
        A,
        Propose {
            revision: 1,
            digest: digest.clone(),
        },
    );
    let revise = Revise {
        revision: 1,
        digest: digest.clone(),
        terms: Terms {
            clauses: vec![Neutrality],
            ..t
        },
    };
    let batch = [(B, cmd(&e, B, revise.clone())), (A, cmd(&e, A, revise))];
    let r = e.step_diplomacy_batch(&batch, Execution::Parallel).unwrap();
    assert_eq!(
        (r[0].decision, r[1].decision),
        (Decision::Applied, Decision::Conflict)
    );
    let rev = view(&e, A).treaties[1].clone();
    assert_eq!(rev.id, 1);
    assert_eq!(rev.signatures.len(), 1);
    assert_eq!(
        send(
            &mut e,
            A,
            Approve {
                revision: 2,
                digest
            }
        ),
        Decision::Conflict
    );
    ok(&mut e, A, approval(&rev));
    assert_eq!(view(&e, B).treaties[1].status, Status::Approved);
    tick(&mut e);
    assert_eq!(view(&e, A).treaties[1].status, Status::Active);
}
#[test]
fn retries_after_restore_and_cross_module_request_conflicts() {
    let mut e = engine(false);
    let t = terms(&e, A, B, vec![payment(300)]);
    let r = propose(&mut e, A, t);
    let c = cmd(&e, B, approval(&r));
    let receipt = e.step_diplomacy(B, c.clone()).unwrap();
    let mut e = Engine::restore_json(joint(false), &e.save_json().unwrap()).unwrap();
    let before = e.state_digest().unwrap();
    assert_eq!(e.step_diplomacy(B, c.clone()).unwrap(), receipt);
    assert_eq!(before, e.state_digest().unwrap());
    let conflict = e
        .step_army(
            B,
            SetArmy {
                government: c.government,
                request: c.request,
                order: attack(),
            },
        )
        .unwrap();
    assert_eq!(conflict.decision, Decision::Conflict);
    assert_eq!(view(&e, A).payments.len(), 1);
    assert_eq!(e.next_request(B).unwrap(), 2);
}
#[test]
fn pending_offer_expires_without_ending_active_treaty() {
    let mut e = engine(false);
    sign(&mut e, vec![NonAggression]);
    let t = Terms {
        deadline: 5,
        ..terms(&e, A, B, vec![Neutrality])
    };
    let r = propose(&mut e, A, t);
    assert_ne!(send(&mut e, B, approval(&r)), Decision::Applied);
    let v = view(&e, B);
    assert_eq!(v.treaties[0].status, Status::Active);
    assert_eq!(v.treaties[1].status, Status::Expired);
}
#[test]
fn ceasefire_during_contact_prevents_one_more_hit_and_expires() {
    let mut e = Engine::new(north(false, false)).unwrap();
    assert_eq!(field(&mut e, F, attack()), Decision::Applied);
    at(&mut e, 6);
    let t = truce(&e, F, A, vec!["ns:r_bel1".into()], 14);
    ratify(&mut e, F, A, t);
    let before = report(&e, F, 0);
    assert!(before.contact.is_some() && before.hit > 0);
    assert_eq!(field(&mut e, F, attack()), Decision::Unauthorized);
    let after = report(&e, F, 0);
    assert_eq!(before.losses, after.losses);
    assert!(after.contact.is_none() && after.hit == 0);
    assert_eq!(view(&e, F).wars[0].status, WarStatus::War);
    at(&mut e, 15);
    assert!(report(&e, F, 0).contact.is_some());
}
#[test]
fn global_ceasefire_recalls_embarked_troops_without_teleporting() {
    let mut e = engine(true);
    assert_eq!(launch(&mut e, A, "landing"), Decision::Applied);
    at(&mut e, 3);
    let t = truce(&e, A, B, vec![], 30);
    ratify(&mut e, A, B, t);
    assert_eq!(launch(&mut e, B, "patrol"), Decision::Unauthorized);
    let v = e.joint_view(A).unwrap().unwrap();
    assert_eq!(v.missions[0].stage, Stage::Returning);
    assert!(v.missions[0].passenger.is_some());
    at(&mut e, 12);
    assert!(e.joint_view(A).unwrap().unwrap().missions.is_empty());
    assert_eq!(e.view(A).unwrap().regions[0].controller, gov(&e, B));
}
#[test]
fn separate_land_and_sea_scope() {
    let mut e = engine(true);
    let t = truce(&e, A, B, vec!["demo:beach".into()], 20);
    ratify(&mut e, A, B, t);
    assert_eq!(launch(&mut e, A, "landing"), Decision::Unauthorized);
    assert_eq!(launch(&mut e, B, "patrol"), Decision::Applied);
}
#[test]
fn surrender_is_distinct_from_peace_and_leaves_the_roster_intact() {
    let mut e = engine(true);
    let before = e.audit();
    ok(&mut e, B, Surrender { war: 1 });
    assert_eq!(launch(&mut e, B, "patrol"), Decision::Unauthorized);
    assert_eq!(view(&e, A).wars[0].status, WarStatus::Surrender);
    assert_eq!(e.audit().personnel, before.personnel);
    sign(&mut e, vec![peace(), payment(300)]);
    tick(&mut e);
    let v = view(&e, B);
    assert_eq!(v.wars[0].status, WarStatus::Peace);
    assert_eq!(v.debts[0].paid, 100);
    assert_eq!(e.audit().free_cash, before.free_cash);
    at(&mut e, 22);
    assert_eq!(view(&e, A).wars[0].status, WarStatus::Ended);
}
#[test]
fn shortfall_keeps_arrears_and_survives_rejection() {
    let mut e = engine(true);
    sign(
        &mut e,
        vec![
            peace(),
            Payment {
                payer: 1,
                payee: 0,
                total: 18000,
                installment: 15000,
                period: 4,
            },
        ],
    );
    tick(&mut e);
    assert_eq!(e.view(B).unwrap().authority.available, 0);
    ok(
        &mut e,
        B,
        Exit {
            revision: 1,
            breach: true,
        },
    );
    at(&mut e, 9);
    let v = view(&e, B);
    assert_eq!(v.debts[0].arrears, 8000);
    assert_eq!(v.debts[0].paid, 10000);
    assert_eq!(v.treaties[0].status, Status::Breached);
}
#[test]
fn peace_settles_title_control_and_orders_real_withdrawal() {
    let mut e = Engine::new(north(false, false)).unwrap();
    assert_eq!(field(&mut e, F, attack()), Decision::Applied);
    at(&mut e, 6);
    let t = terms(&e, F, A, vec![peace()]);
    ratify(&mut e, F, A, t);
    tick(&mut e);
    assert!(report(&e, F, 0).movement.is_some_and(|m| m.retreat));
    assert_eq!(view(&e, F).withdrawals[0].deadline, 177);
    at(&mut e, 24);
    assert!(view(&e, F).withdrawals.is_empty());
    let home = e.army_view(F).unwrap().unwrap().units[0].position;
    assert_eq!(e.controller_country(home).unwrap(), CountryId(2));
}
#[test]
fn isolated_landing_is_detained_with_equipment_after_grace() {
    let mut e = engine(true);
    launch(&mut e, A, "landing");
    at(&mut e, 13);
    let before = e.audit();
    sign(
        &mut e,
        vec![
            Peace {
                war: 1,
                withdraw_hours: Some(2),
            },
            Territory {
                region: RegionId(0),
                expected: 0,
                owner: CountryId(1),
                controller: 1,
            },
        ],
    );
    at(&mut e, 19);
    let v = view(&e, A);
    assert!(v.withdrawals[0].detained);
    assert_eq!(e.view(A).unwrap().regions[0].controller, gov(&e, B));
    assert_eq!(e.audit().personnel, before.personnel);
    assert_eq!(e.audit().equipment, before.equipment);
}

#[test]
fn successor_inherits_debt_and_sealed_signatures_but_not_old_requests() {
    let mut e = engine(false);
    sign(&mut e, vec![payment(500)]);
    at(&mut e, 23);
    let g = gov(&e, B);
    let old = cmd(
        &e,
        B,
        Exit {
            revision: 1,
            breach: true,
        },
    );
    e.step(&[], Some(Transition::Succeed(g))).unwrap();
    assert_eq!(
        e.step_diplomacy(B, old).unwrap().decision,
        Decision::StaleGovernment
    );
    let v = view(&e, B);
    assert_eq!(v.government.generation, 2);
    assert_eq!(v.treaties[0].signatures[1].government, g);
    assert_eq!(v.debts[0].paid, 300);
    at(&mut e, 36);
    assert_eq!(view(&e, B).debts[0].paid, 500);
}
#[test]
fn split_suspends_command_and_preserves_escrow_and_cargo() {
    let mut e = engine(false);
    assert_eq!(launch(&mut e, A, "convoy"), Decision::Applied);
    sign(
        &mut e,
        vec![Command {
            owner: 0,
            ally: 1,
            unit: UnitId(1),
        }],
    );
    let post = ArmyOrder::Post {
        force: Force::Unit(UnitId(1)),
        posture: Posture::Reserve,
    };
    assert_eq!(field(&mut e, B, post.clone()), Decision::Applied);
    assert!(
        e.army_view(B)
            .unwrap()
            .unwrap()
            .units
            .iter()
            .all(|u| u.id != UnitId(1))
    );
    at(&mut e, 23);
    let old = gov(&e, A);
    e.step(
        &[],
        Some(Transition::Split {
            from: old,
            region: RegionId(2),
        }),
    )
    .unwrap();
    let audit = e.audit();
    assert_eq!((audit.in_transit, audit.escrow), (60, 120));
    assert_eq!(field(&mut e, B, post), Decision::Unauthorized);
    at(&mut e, 33);
    assert_eq!(e.audit().in_transit, 60);
    assert_eq!(e.audit().escrow, 120);
    let order = e.view(A).unwrap().orders.remove(0);
    assert!(order.batches[0].detained);
    assert_eq!(order.owner, old);
    assert_eq!(e.audit().free_cash, audit.free_cash);
}
#[test]
fn peace_before_arrival_detains_goods_until_explicit_adjudication() {
    let mut e = engine(true);
    assert_eq!(launch(&mut e, A, "convoy"), Decision::Applied);
    at(&mut e, 28);
    sign(
        &mut e,
        vec![
            peace(),
            Territory {
                region: RegionId(2),
                expected: 0,
                owner: CountryId(1),
                controller: 1,
            },
        ],
    );
    assert_eq!(e.view(A).unwrap().next_tick, 31);
    tick(&mut e);
    let v = e.view(A).unwrap();
    assert_eq!(v.regions[2].owner, CountryId(1));
    assert_eq!(v.regions[2].controller, gov(&e, B));
    let o = &v.orders[0];
    assert_eq!((o.escrow, o.accepted), (120, 0));
    assert!(o.batches[0].detained);
    sign(
        &mut e,
        vec![Freight {
            contract: "demo:ferry".into(),
            action: FreightAction::Confiscate,
        }],
    );
    tick(&mut e);
    let o = e.view(A).unwrap().orders.remove(0);
    assert_eq!((o.seized, o.accepted, o.escrow, o.lost), (60, 0, 0, 0));
    assert_eq!(
        e.view(B).unwrap().regions[2]
            .industry
            .as_ref()
            .unwrap()
            .other_stocks["demo:crates"],
        60
    );
}
#[test]
fn frozen_cargo_keeps_original_escrow_until_resumption() {
    let mut e = engine(false);
    launch(&mut e, A, "convoy");
    at(&mut e, 24);
    let freight = |action| Freight {
        contract: "demo:ferry".into(),
        action,
    };
    sign(&mut e, vec![freight(FreightAction::Freeze)]);
    at(&mut e, 35);
    assert_eq!((e.audit().escrow, e.audit().in_transit), (120, 60));
    let mut e = Engine::restore_json(joint(false), &e.save_json().unwrap()).unwrap();
    sign(&mut e, vec![freight(FreightAction::Resume)]);
    tick(&mut e);
    let o = e.view(A).unwrap().orders.remove(0);
    assert_eq!((o.accepted, o.escrow, o.settled), (60, 0, 120));
}
#[test]
fn embargo_blocks_new_dispatch_only() {
    let mut e = engine(false);
    launch(&mut e, A, "convoy");
    let t = Terms {
        until: Some(25),
        ..terms(
            &e,
            A,
            B,
            vec![Embargo {
                contract: "demo:ferry".into(),
            }],
        )
    };
    ratify(&mut e, A, B, t);
    at(&mut e, 24);
    let o = e.view(A).unwrap().orders.remove(0);
    assert_eq!((o.sent, o.escrow), (0, 0));
    assert_eq!(o.reason.as_deref(), Some("embargo"));
}
#[test]
fn stale_territory_invalidates_whole_settlement_before_effect() {
    let mut e = engine(true);
    launch(&mut e, A, "landing");
    at(&mut e, 9);
    sign(
        &mut e,
        vec![
            peace(),
            payment(300),
            Territory {
                region: RegionId(0),
                expected: 1,
                owner: CountryId(0),
                controller: 0,
            },
        ],
    );
    assert_eq!(e.view(A).unwrap().regions[0].controller, gov(&e, A));
    tick(&mut e);
    let v = view(&e, A);
    assert_eq!(v.treaties[0].status, Status::Invalidated);
    assert!(v.debts.is_empty());
    assert_eq!(v.wars[0].status, WarStatus::War);
    assert_eq!(e.view(A).unwrap().regions[0].owner, CountryId(1));
}
#[test]
fn actual_prisoners_return_once_without_reviving_casualties() {
    let mut e = Engine::new(north(false, true)).unwrap();
    assert_eq!(field(&mut e, F, attack()), Decision::Applied);
    at(&mut e, 31);
    let before = report(&e, A, 4).losses;
    assert!(before.prisoners > 0 && before.seized > 0);
    let t = terms(
        &e,
        F,
        A,
        vec![
            peace(),
            Release {
                holder: 2,
                owner: 0,
                equipment: true,
            },
        ],
    );
    ratify(&mut e, F, A, t);
    tick(&mut e);
    let after = report(&e, A, 4).losses;
    assert_eq!(after.prisoners, 0);
    assert_eq!(after.pool, before.pool + before.prisoners);
    assert_eq!(after.dead, before.dead);
    assert_eq!(after.returned_equipment, before.seized);
    assert_eq!(after.seized, 0);
}
#[test]
fn alliance_does_not_auto_join_or_expose_private_terms() {
    let mut e = Engine::new(north(false, false)).unwrap();
    let t = terms(
        &e,
        F,
        B,
        vec![Guarantee {
            protector: 1,
            protected: 2,
        }],
    );
    ratify(&mut e, F, B, t);
    tick(&mut e);
    assert!(view(&e, A).treaties.is_empty());
    assert_eq!(view(&e, B).wars[0].members.len(), 2);
    let ally = gov(&e, F);
    ok(
        &mut e,
        B,
        Join {
            war: 1,
            ally,
            goal: "honour guarantee".into(),
            breach: false,
        },
    );
    tick(&mut e);
    let r = view(&e, A).wars.remove(0);
    assert_eq!(r.members.len(), 3);
    assert_eq!(r.members[0].side, r.members[2].side);
    let t = terms(&e, A, F, vec![peace()]);
    assert_eq!(send(&mut e, A, Draft(t)), Decision::InvalidOrder);
}
#[test]
fn tech_fee_and_right_need_ratification_and_respect_expiry() {
    let mut e = Engine::new(north(true, false)).unwrap();
    at(&mut e, 144);
    assert_eq!(e.view(A).unwrap().fiscal.unwrap().paid, 0);
    assert!(e.technology_view(A).unwrap().unwrap().licenses.is_empty());
    let t = Terms {
        until: Some(175),
        ..terms(
            &e,
            A,
            F,
            vec![License {
                agreement: "ns:license".into(),
            }],
        )
    };
    ratify(&mut e, A, F, t);
    at(&mut e, 168);
    assert_eq!(e.view(A).unwrap().fiscal.unwrap().paid, 5);
    assert!(
        e.technology_view(A)
            .unwrap()
            .unwrap()
            .licenses
            .contains("ns:license")
    );
    at(&mut e, 176);
    assert!(e.technology_view(A).unwrap().unwrap().licenses.is_empty());
    assert_eq!(e.view(A).unwrap().fiscal.unwrap().paid, 5);
}
#[test]
fn parallel_and_serial_match_through_approval_and_restoration() {
    let mut a = engine(true);
    launch(&mut a, A, "landing");
    at(&mut a, 13);
    sign(&mut a, vec![peace(), payment(800)]);
    let s = a.save_json().unwrap();
    assert_eq!(Engine::inspect_json(&s).unwrap().unwrap().format, 13);
    assert!(Engine::restore_json(joint(false), &s).is_err());
    let mut b = Engine::restore_json(joint(true), &s).unwrap();
    for _ in 0..96 {
        tick(&mut a);
        b.step_with(&[], None, Execution::Parallel).unwrap();
        assert_eq!(a.state_digest().unwrap(), b.state_digest().unwrap());
    }
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
}
#[test]
fn amendments_keep_rights_until_all_parties_replace_them() {
    let mut e = engine(false);
    sign(&mut e, vec![Alliance]);
    tick(&mut e);
    let old = view(&e, A).treaties.remove(0);
    let amend = Revise {
        revision: 1,
        digest: old.digest,
        terms: terms(&e, A, B, vec![Neutrality]),
    };
    ok(&mut e, B, amend.clone());
    ok(&mut e, A, Reject { revision: 2 });
    assert_eq!(view(&e, B).relations[0].agreements, vec![1]);
    ok(&mut e, B, amend);
    let proposal = view(&e, A).treaties.pop().unwrap();
    ok(&mut e, A, approval(&proposal));
    assert_eq!(view(&e, A).relations[0].agreements, vec![1]);
    tick(&mut e);
    let v = view(&e, A);
    assert_eq!(v.treaties[0].status, Status::Terminated);
    assert_eq!(v.relations[0].agreements, vec![3]);
}
#[test]
fn revoked_passage_stops_march_before_crossing() {
    let mut e = Engine::new(north(true, false)).unwrap();
    let march = ArmyOrder::March {
        force: Force::Unit(UnitId(0)),
        to: RegionId(4),
        garrison: false,
    };
    assert_eq!(field(&mut e, F, march.clone()), Decision::NoRoute);
    let t = terms(
        &e,
        F,
        A,
        vec![Passage {
            host: 0,
            guest: 2,
            region: RegionId(4),
        }],
    );
    ratify(&mut e, F, A, t);
    assert_eq!(field(&mut e, F, march), Decision::Applied);
    ok(
        &mut e,
        A,
        Exit {
            revision: 1,
            breach: false,
        },
    );
    at(&mut e, 14);
    assert_eq!(
        e.army_view(F).unwrap().unwrap().units[0].position,
        RegionId(37)
    );
}
#[test]
fn deferred_equipment_release_restocks_exact_model_once() {
    let c = north(true, true).with_diplomacy(rules(true)).unwrap();
    let mut e = Engine::new(c.clone()).unwrap();
    assert_eq!(field(&mut e, F, attack()), Decision::Applied);
    at(&mut e, 32);
    let release = |equipment| Release {
        holder: 2,
        owner: 0,
        equipment,
    };
    let seized = report(&e, A, 4).losses.seized;
    assert!(seized > 0);
    let t = terms(&e, F, A, vec![peace(), release(false)]);
    ratify(&mut e, F, A, t);
    tick(&mut e);
    let l = report(&e, A, 4).losses;
    assert_eq!((l.prisoners, l.seized), (0, seized));
    let mut e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    let stock = |e: &Engine| {
        e.technology_view(A)
            .unwrap()
            .unwrap()
            .stock
            .values()
            .map(|m| m.get("ns:kit").copied().unwrap_or(0))
            .sum::<u64>()
    };
    let before = stock(&e);
    let t = terms(&e, F, A, vec![release(true)]);
    ratify(&mut e, F, A, t.clone());
    tick(&mut e);
    assert_eq!(stock(&e), before + seized);
    ratify(&mut e, F, A, t);
    tick(&mut e);
    assert_eq!(stock(&e), before + seized);
}
#[test]
fn delegated_march_ends_on_revocation_and_keeps_ownership() {
    let mut e = engine(false);
    sign(
        &mut e,
        vec![Command {
            owner: 1,
            ally: 0,
            unit: UnitId(2),
        }],
    );
    let march = ArmyOrder::March {
        force: Force::Unit(UnitId(2)),
        to: RegionId(0),
        garrison: false,
    };
    assert_eq!(field(&mut e, A, march.clone()), Decision::Applied);
    ok(
        &mut e,
        B,
        Exit {
            revision: 1,
            breach: false,
        },
    );
    assert_eq!(field(&mut e, A, march), Decision::Unauthorized);
    at(&mut e, 20);
    assert!(
        e.army_view(B)
            .unwrap()
            .unwrap()
            .units
            .iter()
            .any(|u| u.id == UnitId(2) && u.position == RegionId(1))
    );
}
#[test]
fn two_simultaneous_declarations_have_one_effective_war() {
    let mut e = engine(false);
    let batch = [
        (A, cmd(&e, A, declare(&e, false))),
        (
            B,
            cmd(
                &e,
                B,
                Declare {
                    target: gov(&e, A),
                    goal: "hold the strait".into(),
                    areas: vec![],
                    breach: false,
                },
            ),
        ),
    ];
    let r = e.step_diplomacy_batch(&batch, Execution::Serial).unwrap();
    assert!(r.iter().all(|r| r.decision == Decision::Applied));
    tick(&mut e);
    assert_eq!(view(&e, A).wars.len(), 1);
    assert_eq!(view(&e, A).decisions[0].applied, Some(true));
    assert_eq!(view(&e, B).decisions[0].applied, Some(false));
}
#[test]
fn previews_apply_the_upcoming_boundary_without_committing_it() {
    let mut e = engine(true);
    let t = truce(&e, A, B, vec![], 48);
    ratify(&mut e, A, B, t);
    let digest = e.state_digest().unwrap();
    let mission = serde_json::from_str(
        &std::fs::read_to_string(root("sample.joint").join("landing.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        e.preview_joint(A, &mission).unwrap_err(),
        Decision::Unauthorized
    );
    assert_eq!(
        e.preview_diplomacy(
            B,
            Exit {
                revision: 1,
                breach: true
            }
        )
        .unwrap(),
        Decision::Applied
    );
    assert_eq!(e.state_digest().unwrap(), digest);
}
#[test]
fn foreign_recognition_is_specific_to_the_government_chosen_after_split() {
    let mut e = engine(false);
    at(&mut e, 23);
    let old = gov(&e, A);
    e.step(
        &[],
        Some(Transition::Split {
            from: old,
            region: RegionId(2),
        }),
    )
    .unwrap();
    tick(&mut e);
    let child = e.view(A).unwrap().authority.choices[1];
    e.choose_side(A, child).unwrap();
    sign(
        &mut e,
        vec![Recognition {
            recognizer: 1,
            subject: child.slot,
        }],
    );
    tick(&mut e);
    let v = view(&e, B);
    assert_eq!(
        v.relations
            .iter()
            .find(|r| r.recognized)
            .unwrap()
            .government,
        child
    );
    assert!(
        !v.relations
            .iter()
            .find(|r| r.government == old)
            .unwrap()
            .recognized
    );
}
#[test]
fn unpublished_expired_draft_remains_private() {
    let mut e = engine(false);
    let t = Terms {
        deadline: 2,
        public: true,
        ..terms(&e, A, B, vec![NonAggression])
    };
    ok(&mut e, A, Draft(t));
    at(&mut e, 3);
    assert_eq!(view(&e, A).treaties[0].status, Status::Expired);
    assert!(view(&e, B).treaties.is_empty());
}
