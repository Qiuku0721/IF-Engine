use game_content::{DamageCause, EngineeringBudget, Validated, load_packs};
use game_sim::{Execution, hourly::*};
use serde_json::{Value, json};
use std::path::Path;
const HOME: SeatId = SeatId(0);
const MAT: &str = "sample.engineering:materials";
const GEAR: &str = "sample.engineering:equipment";
fn content() -> Validated {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    load_packs(&[root.join("base"), root.join("sample.engineering")]).unwrap()
}
fn edit(c: Validated, f: impl FnOnce(&mut Value)) -> Validated {
    let mut v = serde_json::to_value(c).unwrap();
    f(&mut v);
    serde_json::from_value(v).unwrap()
}
fn isolated(active: &[usize]) -> Validated {
    edit(content(), |v| {
        for cell in v["scenario"]["cells"].as_array_mut().unwrap() {
            cell["base_output"] = json!(0);
        }
        let e = &mut v["extensions"]["economy"];
        for b in e["budgets"].as_object_mut().unwrap().values_mut() {
            b["production_limit"] = json!(0);
            b["research_days"] = json!(0);
        }
        let cfg = &mut v["extensions"]["engineering"];
        cfg["damage"] = json!({});
        cfg["maintenance"]["cash_centi"] = json!(0);
        cfg["maintenance"]["materials_centi"] = json!({});
        for (i, p) in cfg["projects"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            p["active"] = json!(active.contains(&i));
        }
    })
}
fn run(e: &mut Engine, h: usize) {
    for _ in 0..h {
        e.step(&[], None).unwrap();
    }
}
fn view(e: &Engine) -> View {
    e.view(HOME).unwrap()
}
fn task(e: &Engine, i: usize) -> ProjectView {
    view(e)
        .engineering
        .unwrap()
        .projects
        .into_iter()
        .find(|p| p.id == ProjectId(i as u32))
        .unwrap()
}
fn order(e: &mut Engine, order: EngineeringOrder) -> Receipt {
    let cmd = SetEngineering {
        request: e.next_request(HOME).unwrap(),
        government: view(e).government,
        order,
    };
    e.step_engineering(HOME, cmd).unwrap()
}
fn quantity(v: &mut Value, region: &str, key: &str, n: u64) {
    let cells = v["scenario"]["cells"].as_array_mut().unwrap();
    cells
        .iter_mut()
        .find(|v| v["region"] == region && v["resource"] == key)
        .unwrap()["opening"] = json!(n);
}

#[test]
fn i04_complete_build_consumes_twenty_materials_thirty_cash_and_real_work() {
    let c = edit(isolated(&[0]), |v| {
        v["extensions"]["engineering"]["builders"]["base:alder"] = json!(40);
        quantity(v, "base:mill", MAT, 20);
        quantity(v, "base:mill", GEAR, 1);
    });
    let mut e = Engine::new(c).unwrap();
    let population = e.population_audit().unwrap();
    run(&mut e, 24);
    let p = task(&e, 0);
    assert_eq!(
        (p.stage, p.progress, p.spent_centi),
        (ProjectStage::Done, 40, 3000)
    );
    let v = view(&e);
    assert_eq!(v.fiscal.unwrap().engineering, 30);
    let d = v.regions[0].daily.as_ref().unwrap();
    assert_eq!(
        (
            d.engineering_jobs,
            d.flows[MAT].projects,
            d.flows[GEAR].projects
        ),
        (40, 20, 1)
    );
    assert_eq!(v.regions[0].facility.as_ref().unwrap().machines, 9);
    assert_eq!(d.capabilities.unwrap()[1], 8);
    assert_eq!(e.population_audit().unwrap(), population);
}
#[test]
fn materials_at_another_region_cannot_fund_construction() {
    let c = edit(isolated(&[0]), |v| {
        quantity(v, "base:mill", MAT, 0);
        quantity(v, "base:port", MAT, 100);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    assert_eq!(task(&e, 0).progress, 0);
    assert_eq!(task(&e, 0).blocked.as_deref(), Some("materials"));
    assert_eq!(view(&e).fiscal.unwrap().engineering, 0);
}
#[test]
fn fractional_costs_survive_pause_cancel_and_resume_without_refunding_spent_material() {
    let c = edit(isolated(&[0]), |v| {
        v["extensions"]["engineering"]["builders"]["base:alder"] = json!(1)
    });
    let mut e = Engine::new(c.clone()).unwrap();
    let resource = c
        .scenario()
        .resources
        .iter()
        .position(|r| r == MAT)
        .unwrap() as u32;
    order(
        &mut e,
        EngineeringOrder::Stock {
            project: ProjectId(0),
            resource,
            quantity: 20,
        },
    );
    run(&mut e, 23);
    assert_eq!(task(&e, 0).materials_centi[MAT], 1950);
    assert_eq!(view(&e).engineering.unwrap().credit_centi, 25);
    order(
        &mut e,
        EngineeringOrder::Pause {
            project: ProjectId(0),
            paused: true,
        },
    );
    run(&mut e, 23);
    assert_eq!(task(&e, 0).progress, 1);
    let snapshot = e.save_json().unwrap();
    e = Engine::restore_json(c, &snapshot).unwrap();
    order(&mut e, EngineeringOrder::Cancel(ProjectId(0)));
    assert_eq!(task(&e, 0).stage, ProjectStage::Cancelled);
    assert_eq!(e.audit().project_resources_centi[MAT], 50);
    assert_eq!(
        view(&e).regions[0].industry.as_ref().unwrap().other_stocks[MAT],
        39
    );
    assert_eq!(view(&e).engineering.unwrap().credit_centi, 25);
}
#[test]
fn four_fractional_work_units_cost_exactly_three_whole_cash() {
    let c = edit(isolated(&[0]), |v| {
        let cfg = &mut v["extensions"]["engineering"];
        cfg["builders"]["base:alder"] = json!(1);
        cfg["projects"][0]["work"] = json!(4);
    });
    let mut e = Engine::new(c).unwrap();
    let mut charged = 0;
    for _ in 0..4 {
        run(&mut e, 24);
        charged += view(&e).fiscal.unwrap().engineering;
    }
    assert_eq!((charged, task(&e, 0).spent_centi), (3, 300));
    assert_eq!(view(&e).engineering.unwrap().credit_centi, 0);
}
#[test]
fn repair_and_build_share_priority_capacity_and_do_not_use_new_capacity_today() {
    let c = edit(isolated(&[0, 1]), |v| {
        let cfg = &mut v["extensions"]["engineering"];
        cfg["damage"] = json!({"base:mill":{"accident":1}});
        cfg["builders"]["base:alder"] = json!(2);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    assert_eq!(task(&e, 1).stage, ProjectStage::Done);
    assert_eq!(task(&e, 0).progress, 0);
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().available, 8);
    assert_eq!(
        view(&e).regions[0]
            .daily
            .as_ref()
            .unwrap()
            .capabilities
            .unwrap()[1],
        7
    );
}
#[test]
fn construction_and_production_compete_for_the_same_industrial_workers() {
    let c = edit(isolated(&[0]), |v| {
        v["extensions"]["population"]["regions"]["base:mill"]["jobs"][1] = json!(10);
        v["extensions"]["economy"]["budgets"]["base:alder"]["production_limit"] = json!(40);
        v["extensions"]["engineering"]["proficiency_start"] = json!(10000);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    let d = view(&e).regions[0].daily.clone().unwrap();
    assert_eq!((d.engineering_jobs, d.jobs_used), (10, 0));
    assert!(d.lines.iter().all(|l| l.batches == 0));
}
#[test]
fn no_cash_or_project_budget_means_no_free_work_and_lower_priority_cannot_borrow() {
    let mut e = Engine::new(isolated(&[0])).unwrap();
    order(
        &mut e,
        EngineeringOrder::Budget(EngineeringBudget {
            limit: 0,
            first: true,
        }),
    );
    run(&mut e, 23);
    assert_eq!(task(&e, 0).progress, 0);
    assert_eq!(task(&e, 0).blocked.as_deref(), Some("budget"));
    let c = edit(isolated(&[0]), |v| {
        v["extensions"]["funds"]["base:alder"] = json!(8)
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    assert_eq!(task(&e, 0).progress, 0);
    assert_eq!(view(&e).authority.available, 0);
}
#[test]
fn same_class_refit_stops_three_days_and_retains_seventy_five_percent() {
    let mut e = Engine::new(isolated(&[])).unwrap();
    order(&mut e, EngineeringOrder::Start(ProjectId(3)));
    run(&mut e, 71);
    let v = view(&e);
    let w = v.engineering.unwrap();
    let l = w
        .lines
        .iter()
        .find(|l| l.key.ends_with(":food_line"))
        .unwrap();
    assert_eq!(
        (task(&e, 3).stage, l.proficiency_bp),
        (ProjectStage::Done, 3750)
    );
    assert!(l.recipe.ends_with(":mill2"));
    let record = v.regions[0]
        .daily
        .as_ref()
        .unwrap()
        .lines
        .iter()
        .find(|l| l.id.ends_with(":food_line"))
        .unwrap();
    assert_eq!(record.batches, 0);
    assert_eq!(record.constraint.as_deref(), Some("project"));
}
#[test]
fn cross_class_refit_stops_seven_days_and_preserves_old_equipment() {
    let mut e = Engine::new(isolated(&[])).unwrap();
    let initial = e.audit().resources[GEAR];
    order(&mut e, EngineeringOrder::Start(ProjectId(5)));
    run(&mut e, 143);
    assert_eq!(task(&e, 5).stage, ProjectStage::Work);
    run(&mut e, 24);
    assert_eq!(task(&e, 5).stage, ProjectStage::Done);
    let w = view(&e).engineering.unwrap();
    let line = w
        .lines
        .iter()
        .find(|l| l.key.ends_with(":food_line"))
        .unwrap();
    assert_eq!(line.proficiency_bp, 1250);
    assert_eq!(e.audit().resources[GEAR], initial);
}
#[test]
fn relocation_uses_real_cargo_and_never_has_capacity_at_both_ends() {
    let mut e = Engine::new(isolated(&[])).unwrap();
    let initial = e.audit().resources[GEAR];
    order(&mut e, EngineeringOrder::Start(ProjectId(4)));
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().available, 7);
    run(&mut e, 71);
    assert_eq!(task(&e, 4).stage, ProjectStage::Transit);
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().machines, 7);
    assert_eq!(view(&e).regions[1].facility.as_ref().unwrap().machines, 0);
    assert_eq!(e.audit().resources[GEAR], initial);
    assert_eq!(e.audit().cargo[GEAR], 1);
    run(&mut e, 24);
    assert_eq!(task(&e, 4).stage, ProjectStage::Install);
    assert_eq!(e.audit().project_resources_centi[GEAR], 100);
    run(&mut e, 48);
    assert_eq!(task(&e, 4).stage, ProjectStage::Done);
    assert_eq!(view(&e).regions[1].facility.as_ref().unwrap().machines, 1);
    let line = view(&e)
        .engineering
        .unwrap()
        .lines
        .into_iter()
        .find(|l| l.key.ends_with(":food_line"))
        .unwrap();
    assert_eq!(line.region, RegionId(1));
    assert_eq!(e.audit().resources[GEAR], initial);
}
#[test]
fn cancel_in_transit_leaves_real_assets_and_does_not_restore_origin_capacity() {
    let mut e = Engine::new(isolated(&[])).unwrap();
    order(&mut e, EngineeringOrder::Start(ProjectId(4)));
    run(&mut e, 71);
    order(&mut e, EngineeringOrder::Cancel(ProjectId(4)));
    run(&mut e, 23);
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().machines, 7);
    assert_eq!(view(&e).regions[1].facility.as_ref().unwrap().machines, 0);
    assert_eq!(
        view(&e).regions[1].industry.as_ref().unwrap().other_stocks[GEAR],
        1
    );
    assert_eq!(task(&e, 4).stage, ProjectStage::Cancelled);
    assert!(
        view(&e)
            .engineering
            .unwrap()
            .lines
            .iter()
            .find(|l| l.key.ends_with(":food_line"))
            .unwrap()
            .stopped
    );
}
#[test]
fn procurement_only_installs_after_receipt_and_actual_payment() {
    let mut e = Engine::new(isolated(&[2])).unwrap();
    run(&mut e, 24);
    assert_eq!(task(&e, 2).progress, 0);
    assert_eq!(view(&e).regions[1].facility.as_ref().unwrap().machines, 0);
    assert_eq!(
        view(&e)
            .orders
            .iter()
            .find(|o| o.id.ends_with(":purchase"))
            .unwrap()
            .escrow,
        10
    );
    run(&mut e, 24);
    assert_eq!(task(&e, 2).stage, ProjectStage::Done);
    assert_eq!(view(&e).regions[1].facility.as_ref().unwrap().machines, 2);
    assert_eq!(
        view(&e)
            .orders
            .iter()
            .find(|o| o.id.ends_with(":purchase"))
            .unwrap()
            .settled,
        10
    );
}
#[test]
fn maintenance_has_a_grace_period_and_tracks_damage_causes() {
    let c = edit(isolated(&[]), |v| {
        let cfg = &mut v["extensions"]["engineering"];
        cfg["maintenance"]["cash_centi"] = json!(100);
        cfg["budgets"]["base:alder"]["limit"] = json!(0);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 48);
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().available, 8);
    run(&mut e, 24);
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().available, 7);
    e.rule_facility_damage(1, RegionId(0), DamageCause::Combat, 1)
        .unwrap();
    e.rule_facility_damage(1, RegionId(0), DamageCause::Combat, 1)
        .unwrap();
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().available, 6);
    assert!(
        e.rule_facility_damage(2, RegionId(0), DamageCause::Accident, 100)
            .is_err()
    );
}
#[test]
fn project_commands_are_authorized_idempotent_and_share_request_numbers() {
    let mut e = Engine::new(isolated(&[])).unwrap();
    let g = view(&e).government;
    let cmd = SetEngineering {
        request: 1,
        government: g,
        order: EngineeringOrder::Start(ProjectId(0)),
    };
    let first = e.step_engineering(HOME, cmd).unwrap();
    assert_eq!(e.step_engineering(HOME, cmd).unwrap(), first);
    assert_eq!(
        e.step_budget(
            HOME,
            SetBudget {
                request: 1,
                government: g,
                policy: view(&e).policy.unwrap()
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    assert_eq!(
        e.step_people(
            HOME,
            SetPeople {
                request: 1,
                government: g,
                order: PeopleOrder::Priority {
                    region: RegionId(0),
                    sectors: [0, 1, 2, 3]
                }
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    assert_eq!(
        e.step_engineering(SeatId(2), SetEngineering { request: 2, ..cmd })
            .unwrap()
            .decision,
        Decision::Unauthorized
    );
}
#[test]
fn population_freight_projects_and_pending_relocation_match_all_worker_counts() {
    let c = content();
    let mut base = Engine::new(c.clone()).unwrap();
    order(&mut base, EngineeringOrder::Start(ProjectId(4)));
    let snapshot = base.save_json().unwrap();
    let mut reference = Engine::restore_json(c.clone(), &snapshot).unwrap();
    run(&mut reference, 191);
    for count in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(count)
            .build()
            .unwrap();
        let mut e = Engine::restore_json(c.clone(), &snapshot).unwrap();
        for t in 0..191 {
            pool.install(|| e.step_with(&[], None, Execution::Parallel))
                .unwrap();
            if t == 72 {
                e = Engine::restore_json(c.clone(), &e.save_json().unwrap()).unwrap();
            }
        }
        assert_eq!(e.save_json().unwrap(), reference.save_json().unwrap());
    }
}

#[test]
fn closed_route_preserves_dismantled_equipment_until_transport_is_available() {
    let mut e = Engine::new(isolated(&[])).unwrap();
    e.set_route_closed("sample.engineering:a_move", true)
        .unwrap();
    order(&mut e, EngineeringOrder::Start(ProjectId(4)));
    run(&mut e, 95);
    assert_eq!(task(&e, 4).stage, ProjectStage::Transit);
    assert_eq!(task(&e, 4).detached_equipment, 1);
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().machines, 7);
    assert_eq!(view(&e).regions[1].facility.as_ref().unwrap().machines, 0);
    e.set_route_closed("sample.engineering:a_move", false)
        .unwrap();
    run(&mut e, 96);
    assert_eq!(task(&e, 4).stage, ProjectStage::Done);
}
#[test]
fn paused_projects_yield_priority_and_cancelled_dismantling_releases_capacity() {
    let c = edit(isolated(&[0, 1]), |v| {
        let cfg = &mut v["extensions"]["engineering"];
        cfg["damage"] = json!({"base:mill":{"accident":1}});
        cfg["builders"]["base:alder"] = json!(2);
    });
    let mut e = Engine::new(c).unwrap();
    order(
        &mut e,
        EngineeringOrder::Pause {
            project: ProjectId(1),
            paused: true,
        },
    );
    run(&mut e, 23);
    assert_eq!(task(&e, 0).progress, 2);
    assert_eq!(task(&e, 1).progress, 0);
    order(&mut e, EngineeringOrder::Cancel(ProjectId(0)));
    order(&mut e, EngineeringOrder::Start(ProjectId(4)));
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().available, 6);
    order(&mut e, EngineeringOrder::Cancel(ProjectId(4)));
    assert_eq!(view(&e).regions[0].facility.as_ref().unwrap().available, 7);
}
#[test]
fn partial_procurement_is_reserved_and_cannot_be_substituted_by_warehouse_equipment() {
    let c = edit(isolated(&[2]), |v| {
        v["extensions"]["freight"]["edges"][1]["capacity"] = json!(2);
        quantity(v, "base:port", GEAR, 10);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 48);
    assert_eq!(task(&e, 2).progress, 0);
    assert_eq!(task(&e, 2).materials_centi[GEAR], 100);
    assert_eq!(view(&e).regions[1].facility.as_ref().unwrap().machines, 0);
    run(&mut e, 24);
    assert_eq!(task(&e, 2).stage, ProjectStage::Done);
    assert_eq!(
        view(&e).regions[1].industry.as_ref().unwrap().other_stocks[GEAR],
        10
    );
}
#[test]
fn split_detains_relocation_assets_and_successor_preserves_project_identity() {
    let mut e = Engine::new(isolated(&[])).unwrap();
    order(&mut e, EngineeringOrder::Start(ProjectId(4)));
    run(&mut e, 70);
    let g = view(&e).government;
    e.step(
        &[],
        Some(Transition::Split {
            from: g,
            region: RegionId(1),
        }),
    )
    .unwrap();
    run(&mut e, 1);
    assert!(view(&e).regions[1].facility.is_none());
    run(&mut e, 23);
    assert_eq!(task(&e, 4).blocked.as_deref(), Some("control"));
    assert_eq!(task(&e, 4).stage, ProjectStage::Transit);
    let json = e.save_json().unwrap();
    e = Engine::restore_json(isolated(&[]), &json).unwrap();
    run(&mut e, 23);
    e.step(&[], Some(Transition::Succeed(g))).unwrap();
    run(&mut e, 1);
    assert_eq!(view(&e).government.generation, 2);
    assert_eq!(task(&e, 4).stage, ProjectStage::Transit);
    assert_eq!(
        view(&e)
            .orders
            .iter()
            .find(|o| o.id.ends_with(":move"))
            .unwrap()
            .accepted,
        0
    );
}
#[test]
fn overflow_rolls_back_progress_fractional_cash_and_the_entire_hour() {
    let c = edit(isolated(&[0]), |v| {
        v["extensions"]["engineering"]["builders"]["base:alder"] = json!(40);
        v["extensions"]["economy"]["sites"]["base:mill"]["power"] = json!(u64::MAX);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 23);
    let before = e.save_json().unwrap();
    assert!(e.step(&[], None).is_err());
    assert_eq!(e.save_json().unwrap(), before);
}
#[test]
fn malformed_content_cannot_create_invalid_projects_or_delivery_claims() {
    for n in 0..5 {
        let c = edit(content(), |v| {
            let cfg = &mut v["extensions"]["engineering"];
            match n {
                0 => cfg["projects"][0]["work"] = json!(0),
                1 => cfg["recipe_groups"] = json!({}),
                2 => cfg["proficiency_start"] = json!(10001),
                3 => cfg["projects"][2]["effect"]["machines"] = json!(3),
                _ => cfg["damage"] = json!({"base:mill":{"combat":100}}),
            }
        });
        assert!(Engine::new(c).is_err());
    }
}

#[test]
fn split_governments_share_the_founding_construction_capacity() {
    let c = edit(isolated(&[0]), |v| {
        let cfg = &mut v["extensions"]["engineering"];
        cfg["builders"]["base:alder"] = json!(2);
        let mut other = cfg["projects"][0].clone();
        other["id"] = json!("sample.engineering:z_build");
        other["region"] = json!("base:port");
        cfg["projects"].as_array_mut().unwrap().push(other);
        quantity(v, "base:port", MAT, 100);
        quantity(v, "base:port", GEAR, 10);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 23);
    let g = view(&e).government;
    e.step(
        &[],
        Some(Transition::Split {
            from: g,
            region: RegionId(1),
        }),
    )
    .unwrap();
    assert_eq!(task(&e, 0).progress, 2);
    let rebel = view(&e)
        .authority
        .choices
        .last()
        .copied()
        .unwrap_or(GovernmentId {
            slot: 3,
            generation: 1,
        });
    run(&mut e, 24);
    let old_progress = task(&e, 0).progress;
    e.choose_side(HOME, rebel).unwrap();
    let new_progress = view(&e)
        .engineering
        .unwrap()
        .projects
        .iter()
        .find(|p| p.key.ends_with(":z_build"))
        .unwrap()
        .progress;
    assert_eq!(old_progress + new_progress, 4);
}
