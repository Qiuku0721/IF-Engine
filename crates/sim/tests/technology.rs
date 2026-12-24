use game_content::{
    Validated,
    battle::BattlePack,
    map::{Compiled, compile_file},
    technology::{Field, ResearchPlan, TechnologyPack},
};
use game_sim::{Execution, hourly::*};
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

const F: SeatId = SeatId(2);
const B: SeatId = SeatId(0);
const LINE: &str = "ns:shop_arras";
const SITE: &str = "ns:r_arras";
const NEW: &str = "ns:field";
const OLD: &str = "ns:kit";
const LAND: &str = "ns:fieldwork";
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea")
}
fn base() -> Compiled {
    static BASE: OnceLock<Compiled> = OnceLock::new();
    BASE.get_or_init(|| {
        compile_file(&root().join("map.json"), "1939-09-01", 128, None)
            .unwrap()
            .with_battle(BattlePack::load(&root().join("battle.json")).unwrap())
            .unwrap()
    })
    .clone()
}
fn pack() -> TechnologyPack {
    TechnologyPack::load(&root().join("technology.json")).unwrap()
}
fn build(p: TechnologyPack) -> Validated {
    base().with_technology(p).unwrap().opening
}
fn content() -> Validated {
    build(pack())
}
fn start() -> Engine {
    Engine::new(content()).unwrap()
}
fn tech(e: &Engine, s: SeatId) -> TechnologyView {
    e.technology_view(s).unwrap().unwrap()
}
fn cmd(e: &Engine, s: SeatId, order: TechOrder) -> SetTechnology {
    SetTechnology {
        request: e.next_request(s).unwrap(),
        government: e.view(s).unwrap().government,
        order,
    }
}
fn send(e: &mut Engine, s: SeatId, order: TechOrder) -> Decision {
    e.step_technology(s, cmd(e, s, order)).unwrap().decision
}
fn at(e: &mut Engine, tick: u64) {
    let now = e.view(F).unwrap().next_tick;
    assert!(now <= tick);
    for _ in now..tick {
        e.step(&[], None).unwrap();
    }
}
fn pilot(line: &str) -> TechOrder {
    TechOrder::Pilot {
        line: line.into(),
        model: NEW.into(),
    }
}
fn produce(line: &str, n: u32) -> TechOrder {
    TechOrder::Produce {
        line: line.into(),
        model: NEW.into(),
        batches: n,
    }
}
fn issue(k: &str, n: u64) -> TechOrder {
    TechOrder::Equip {
        unit: "ns:alpha".into(),
        origin: SITE.into(),
        model: k.into(),
        quantity: n,
    }
}
fn armed() -> Engine {
    let mut e = start();
    at(&mut e, 120);
    assert_eq!(send(&mut e, F, pilot(LINE)), Decision::Applied);
    at(&mut e, 168);
    assert_eq!(send(&mut e, F, produce(LINE, 3)), Decision::Applied);
    at(&mut e, 240);
    e
}
fn attack(e: &mut Engine) {
    let cmd = SetArmy {
        request: e.next_request(F).unwrap(),
        government: e.view(F).unwrap().government,
        order: ArmyOrder::Attack {
            force: Force::Unit(UnitId(0)),
            to: RegionId(4),
        },
    };
    assert_eq!(e.step_army(F, cmd).unwrap().decision, Decision::Applied);
}

#[test]
fn auto_manual_same_order_cost_and_completed_days() {
    let mut auto = start();
    let mut manual = start();
    assert_eq!(
        send(
            &mut manual,
            F,
            TechOrder::Queue(Some(vec!["ns:signals".into(), LAND.into()]))
        ),
        Decision::Applied
    );
    for d in 1..=9 {
        at(&mut auto, 24 * d);
        at(&mut manual, 24 * d);
        let a = tech(&auto, F);
        let m = tech(&manual, F);
        assert_eq!(a.program.progress, m.program.progress);
        assert_eq!(a.program.week, m.program.week);
        assert_eq!(auto.view(F).unwrap().fiscal, manual.view(F).unwrap().fiscal);
        assert_eq!(a.program.invested, 10 * d.min(5));
        let ledger = auto.view(F).unwrap();
        assert_eq!(
            ledger.regions[2].daily.as_ref().unwrap().research_jobs,
            ledger.fiscal.unwrap().research
        );
    }
    let v = tech(&auto, F);
    assert_eq!(v.program.progress["ns:signals"].completed, Some(2));
    assert_eq!(v.program.progress[LAND].completed, Some(5));
    assert_eq!(
        v.program.progress["ns:process"].shared.as_deref(),
        Some("ns:joint")
    );
    assert_eq!(v.program.week.len(), 7);
    assert_eq!(
        v.program.week.last().unwrap().reason.as_deref(),
        Some("no eligible project")
    );
    assert_eq!(v.issued[0].model, OLD);
    assert_eq!(v.stock[SITE][NEW], 0);
    assert_ne!(tech(&auto, B).stock.get(SITE), v.stock.get(SITE));
}
#[test]
fn pauses_fallback_budget_and_ahead_cost_are_explicit() {
    let mut e = start();
    at(&mut e, 24);
    assert_eq!(
        send(
            &mut e,
            F,
            TechOrder::Pause {
                project: "ns:signals".into(),
                paused: true
            }
        ),
        Decision::Applied
    );
    at(&mut e, 48);
    let v = tech(&e, F);
    assert_eq!(v.program.progress["ns:signals"].paid, 10);
    assert_eq!(v.program.progress["ns:process"].paid, 10);
    assert_eq!(
        send(
            &mut e,
            F,
            TechOrder::Pause {
                project: "ns:signals".into(),
                paused: false
            }
        ),
        Decision::Applied
    );
    at(&mut e, 72);
    assert_eq!(
        tech(&e, F).program.progress["ns:signals"].completed,
        Some(3)
    );
    let plan = ResearchPlan {
        shares: [0, 0, 0, 0, 10000, 0],
        budget: 3,
        ahead_days: 20,
        fallback: None,
    };
    assert_eq!(send(&mut e, F, TechOrder::Plan(plan)), Decision::Applied);
    at(&mut e, 96);
    let v = tech(&e, F);
    assert_eq!(v.program.progress["ns:process"].paid, 10);
    let forecast = v
        .candidates
        .iter()
        .find(|n| n.field == Field::Aviation)
        .unwrap();
    assert_eq!(forecast.cost, 55);
    assert_eq!(forecast.estimate_days, Some(19));
    at(&mut e, 120);
    assert_eq!(tech(&e, F).program.progress["ns:optics"].paid, 3);
    assert_eq!(e.view(F).unwrap().fiscal.unwrap().research, 3);
}
#[test]
fn knowledge_requires_pilot_conversion_delivery_and_training() {
    let mut e = start();
    assert_eq!(send(&mut e, F, pilot(LINE)), Decision::Unauthorized);
    at(&mut e, 120);
    assert_eq!(send(&mut e, F, produce(LINE, 3)), Decision::InvalidOrder);
    assert_eq!(send(&mut e, B, pilot(LINE)), Decision::Unauthorized);
    assert_eq!(send(&mut e, F, pilot(LINE)), Decision::Applied);
    at(&mut e, 144);
    assert_eq!(tech(&e, F).program.lines[LINE].remaining, 1);
    assert_eq!(e.view(F).unwrap().fiscal.unwrap().engineering, 3);
    at(&mut e, 168);
    assert!(tech(&e, F).program.pilots[LINE].contains(NEW));
    assert_eq!(send(&mut e, F, produce(LINE, 3)), Decision::Applied);
    at(&mut e, 216);
    assert_eq!(tech(&e, F).stock[SITE][NEW], 0);
    at(&mut e, 240);
    let v = tech(&e, F);
    assert_eq!(v.stock[SITE][NEW], 180);
    assert_eq!(v.stock[SITE][OLD], 450);
    let ledger = e.view(F).unwrap();
    let flow = &ledger.regions[2].daily.as_ref().unwrap().flows;
    assert_eq!(flow["ns:steel"].inputs, 30);
    assert_eq!(ledger.fiscal.unwrap().production, 15);
    assert_eq!(send(&mut e, F, issue(NEW, 180)), Decision::Applied);
    assert_eq!(send(&mut e, F, issue(NEW, 180)), Decision::Busy);
    at(&mut e, 244);
    let v = tech(&e, F);
    assert_eq!(v.shipments[0].ready, 268);
    assert_eq!(v.issued[0].model, OLD);
    assert_eq!(v.stock[SITE][NEW], 0);
    let json = e.save_json().unwrap();
    assert_eq!(Engine::inspect_json(&json).unwrap().unwrap().format, 11);
    let mut restored = Engine::restore_json(content(), &json).unwrap();
    at(&mut e, 267);
    assert_eq!(tech(&e, F).issued[0].model, OLD);
    at(&mut e, 268);
    at(&mut restored, 268);
    assert_eq!(e.save_json().unwrap(), restored.save_json().unwrap());
    let v = tech(&e, F);
    assert_eq!(v.issued[0].model, NEW);
    assert_eq!(v.issued[0].fire_bp, 13150);
    assert!(v.shipments.is_empty());
    assert_eq!(v.stock["ns:r_lille"][OLD], 180);
}
#[test]
fn license_expiry_and_continuation_do_not_repossess_gear() {
    for keep in [false, true] {
        let mut p = pack();
        p.book.agreements[0].continue_production = keep;
        let c = build(p);
        let mut e = Engine::new(c.clone()).unwrap();
        at(&mut e, 144);
        assert_eq!(e.view(B).unwrap().fiscal.unwrap().paid, 5);
        assert_eq!(e.view(F).unwrap().fiscal.unwrap().received, 5);
        let shop = "ns:shop_gent";
        let site = "ns:r_gent";
        assert!(tech(&e, B).licenses.contains("ns:license"));
        assert_eq!(send(&mut e, B, pilot(shop)), Decision::Applied);
        at(&mut e, 192);
        assert_eq!(send(&mut e, B, produce(shop, 1)), Decision::Applied);
        at(&mut e, 264);
        let v = tech(&e, B);
        assert_eq!(v.stock[site][NEW], 60);
        assert!(v.licenses.is_empty());
        e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
        at(&mut e, 288);
        assert_eq!(tech(&e, B).stock[site][NEW], if keep { 120 } else { 60 });
        if !keep {
            assert_eq!(
                tech(&e, B).program.lines[shop].blocked.as_deref(),
                Some("license expired")
            );
        }
    }
}
#[test]
fn leaving_joint_program_before_grant_does_not_duplicate_funds() {
    let mut e = start();
    assert_eq!(
        send(&mut e, B, TechOrder::Leave("ns:joint".into())),
        Decision::Applied
    );
    assert_eq!(
        send(&mut e, F, TechOrder::Leave("ns:license".into())),
        Decision::Applied
    );
    at(&mut e, 144);
    assert!(tech(&e, F).program.progress["ns:process"].shared.is_none());
    assert_eq!(tech(&e, F).program.progress["ns:process"].paid, 10);
    assert_eq!(e.view(B).unwrap().fiscal.unwrap().paid, 0);
    assert!(tech(&e, B).licenses.is_empty());
}
#[test]
fn interruption_returns_consignment_and_combat_keeps_old_loadout() {
    let mut e = armed();
    assert_eq!(send(&mut e, F, issue(NEW, 180)), Decision::Applied);
    attack(&mut e);
    let v = tech(&e, F);
    assert!(v.shipments.is_empty());
    assert_eq!(v.stock[SITE][NEW], 180);
    assert_eq!(v.issued[0].model, OLD);
    assert_eq!(v.notices.len(), 1);
}
#[test]
fn upgraded_kit_changes_actual_combat_and_remains_conserved() {
    let mut e = armed();
    let mut old = Engine::restore_json(content(), &e.save_json().unwrap()).unwrap();
    assert_eq!(send(&mut e, F, issue(NEW, 180)), Decision::Applied);
    at(&mut e, 268);
    at(&mut old, 268);
    attack(&mut e);
    attack(&mut old);
    at(&mut e, 276);
    at(&mut old, 276);
    let hit = |e: &Engine| e.army_view(B).unwrap().unwrap().battle.unwrap().units[0].hit;
    assert!(hit(&e) > hit(&old));
    at(&mut e, 360);
    Engine::restore_json(content(), &e.save_json().unwrap()).unwrap();
}
#[test]
fn stale_authority_request_collision_and_institution_loss() {
    let mut e = start();
    let req = cmd(&e, F, TechOrder::Preset("army".into()));
    let receipt = e.step_technology(F, req.clone()).unwrap();
    let h = e.state_digest().unwrap();
    assert_eq!(e.step_technology(F, req.clone()).unwrap(), receipt);
    assert_eq!(e.state_digest().unwrap(), h);
    assert_eq!(
        e.step_budget(
            F,
            SetBudget {
                government: req.government,
                request: req.request,
                policy: Policy {
                    production_limit: 0,
                    research_first: false
                }
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    at(&mut e, 23);
    e.step(
        &[],
        Some(Transition::Split {
            from: req.government,
            region: RegionId(2),
        }),
    )
    .unwrap();
    at(&mut e, 48);
    let v = tech(&e, F);
    assert_eq!(v.program.invested, 10);
    assert_eq!(
        v.program.week.last().unwrap().reason.as_deref(),
        Some("no active institute")
    );
    assert!(!v.stock.contains_key(SITE));
    let target = e.view(F).unwrap().authority.choices[1];
    e.choose_side(F, target).unwrap();
    assert!(tech(&e, F).program.progress.is_empty());
    assert!(tech(&e, F).stock.contains_key(SITE));
}
#[test]
fn malformed_catalogs_and_precondition_cycles_rejected() {
    for kind in 0..8 {
        let mut p = pack();
        match kind {
            0 => p.book.projects[2].requires = vec![LAND.into()],
            1 => p.book.institutes[0].region = "ns:sea".into(),
            2 => p.book.agreements[0].until_day = 1,
            3 => p.book.presets.get_mut("army").unwrap().shares[0] = 1,
            4 => p.book.models.get_mut(NEW).unwrap().recipe = "ns:missing".into(),
            5 => p.book.models.get_mut(NEW).unwrap().reliability_bp = 11000,
            6 => p.economy.lines[0].recipe = "ns:build_field".into(),
            _ => p.book.issue.clear(),
        }
        assert!(base().with_technology(p).is_err(), "{kind}");
    }
}
#[test]
fn parallel_daily_settlement_is_identical() {
    let mut a = armed();
    let mut b = Engine::restore_json(content(), &a.save_json().unwrap()).unwrap();
    for _ in 0..72 {
        a.step(&[], None).unwrap();
        b.step_with(&[], None, Execution::Parallel).unwrap();
        assert_eq!(a.state_digest().unwrap(), b.state_digest().unwrap());
    }
}

#[test]
fn midnight_assignment_is_frozen_and_small_shares_carry() {
    let mut e = start();
    at(&mut e, 12);
    assert_eq!(
        send(&mut e, F, TechOrder::Queue(Some(vec![]))),
        Decision::Applied
    );
    at(&mut e, 48);
    let p = tech(&e, F).program;
    assert_eq!(p.progress["ns:signals"].paid, 10);
    assert_eq!(p.week[0].spent, 10);
    assert_eq!(p.week[1].spent, 0);
    let mut input = pack();
    input.book.agreements.clear();
    let mut e = Engine::new(build(input)).unwrap();
    let plan = ResearchPlan {
        budget: 1,
        shares: [9000, 0, 1000, 0, 0, 0],
        fallback: None,
        ahead_days: 0,
    };
    assert_eq!(send(&mut e, F, TechOrder::Plan(plan)), Decision::Applied);
    at(&mut e, 240);
    let p = tech(&e, F).program;
    assert_eq!(p.progress["ns:signals"].paid, 1);
    assert_eq!(p.progress["ns:process"].paid, 9);
}
#[test]
fn shortages_suspend_work_without_spending_or_free_unlocks() {
    let mut input = pack();
    input.funds.insert("ns:fra".into(), 0);
    input
        .economy
        .budgets
        .get_mut("ns:fra")
        .unwrap()
        .income_per_thousand = 0;
    let mut e = Engine::new(build(input)).unwrap();
    at(&mut e, 48);
    assert_eq!(tech(&e, F).program.invested, 0);
    assert_eq!(
        tech(&e, F).program.week[1].reason.as_deref(),
        Some("treasury")
    );
    let mut input = pack();
    input.book.tooling_spares = 1_000_000;
    let mut e = Engine::new(build(input)).unwrap();
    at(&mut e, 120);
    assert_eq!(send(&mut e, F, pilot(LINE)), Decision::Applied);
    at(&mut e, 168);
    let change = &tech(&e, F).program.lines[LINE];
    assert_eq!(change.remaining, 2);
    assert_eq!(change.blocked.as_deref(), Some("tooling spares"));
    assert_eq!(e.view(F).unwrap().fiscal.unwrap().engineering, 0);
    assert_eq!(tech(&e, F).stock[SITE][NEW], 0);
}
#[test]
fn replacements_fill_real_shortfall_without_exceeding_establishment() {
    let mut m = base();
    let mut raw = serde_json::to_value(&m.opening).unwrap();
    raw["extensions"]["units"][0]["equipment"] = 150.into();
    m.opening = serde_json::from_value(raw).unwrap();
    let mut e = Engine::new(m.with_technology(pack()).unwrap().opening).unwrap();
    at(&mut e, 24);
    assert_eq!(send(&mut e, F, issue(OLD, 31)), Decision::InvalidOrder);
    assert_eq!(send(&mut e, F, issue(OLD, 30)), Decision::Applied);
    at(&mut e, 51);
    assert_eq!(tech(&e, F).issued[0].quantity, 150);
    at(&mut e, 52);
    assert_eq!(tech(&e, F).issued[0].quantity, 180);
    assert_eq!(tech(&e, F).stock[SITE][OLD], 150);
}
#[test]
fn all_six_fields_run_for_a_year_with_no_unauthorized_conversion() {
    let mut src = game_content::map::Source::load(&root().join("map.json")).unwrap();
    src.days = 365;
    let c = src
        .compile(&root(), "1939-09-01", 512)
        .unwrap()
        .with_battle(BattlePack::load(&root().join("battle.json")).unwrap())
        .unwrap()
        .with_technology(pack())
        .unwrap()
        .opening;
    let mut e = Engine::new(c.clone()).unwrap();
    assert_eq!(
        send(&mut e, F, TechOrder::Preset("balanced".into())),
        Decision::Applied
    );
    at(&mut e, 24 * 180);
    e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    at(&mut e, 24 * 365);
    let v = tech(&e, F);
    assert_eq!(v.program.progress.len(), 7);
    assert!(v.program.progress.values().all(|p| p.completed.is_some()));
    assert!(v.program.lines.is_empty());
    assert!(v.shipments.is_empty());
    assert_eq!(v.program.week.last().unwrap().spent, 0);
    assert_eq!(v.stock[SITE][NEW], 0);
}
