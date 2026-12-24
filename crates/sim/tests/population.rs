use game_content::{Validated, load_packs};
use game_sim::{Execution, hourly::*};
use serde_json::{Value, json};
use std::path::Path;

const HOME: SeatId = SeatId(0);
const MILL: RegionId = RegionId(0);
const FOOD: &str = "sample.factory:food";
fn content(freight: bool) -> Validated {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let mut paths = vec![
        root.join("base"),
        root.join("sample.factory"),
        root.join("sample.population"),
    ];
    if freight {
        paths.push(root.join("sample.freight"));
    }
    load_packs(&paths).unwrap()
}
fn edit(c: Validated, f: impl FnOnce(&mut Value)) -> Validated {
    let mut v = serde_json::to_value(c).unwrap();
    f(&mut v);
    serde_json::from_value(v).unwrap()
}
fn run(e: &mut Engine, h: usize) {
    for _ in 0..h {
        e.step(&[], None).unwrap();
    }
}
fn people(e: &Engine) -> PopulationView {
    e.view(HOME).unwrap().regions[0].population.clone().unwrap()
}
fn order(e: &mut Engine, order: PeopleOrder) -> Receipt {
    let cmd = SetPeople {
        request: e.next_request(HOME).unwrap(),
        government: e.view(HOME).unwrap().government,
        order,
    };
    e.step_people(HOME, cmd).unwrap()
}
fn count(v: &PopulationView) -> u64 {
    v.inactive
        + v.employed.iter().sum::<u64>()
        + v.serving
        + v.unavailable
        + v.adapting
        + v.unemployed
}
#[test]
fn groups_are_exclusive_and_initial_soldiers_come_from_working_age() {
    let mut e = Engine::new(content(false)).unwrap();
    assert_eq!(people(&e).serving, 30);
    run(&mut e, 24);
    let p = people(&e);
    assert_eq!(p.ages, [600, 2000, 400]);
    assert_eq!(p.employed, [10, 50, 20, 20]);
    assert_eq!(p.ages[1], count(&p));
    assert_eq!(e.audit().personnel, 30);
    assert!(e.view(SeatId(1)).unwrap().regions[0].population.is_none());
}
#[test]
fn recruitment_competes_with_production_and_demobilization_waits() {
    let mut e = Engine::new(content(false)).unwrap();
    run(&mut e, 24);
    assert_eq!(
        order(
            &mut e,
            PeopleOrder::Recruit {
                unit: UnitId(0),
                count: 1960
            }
        )
        .decision,
        Decision::Applied
    );
    assert_eq!(people(&e).employed, [0; 4]);
    assert_eq!(people(&e).serving, 1990);
    run(&mut e, 23);
    let d = e.view(HOME).unwrap().regions[0].daily.clone().unwrap();
    assert_eq!(d.jobs_used, 0);
    assert_eq!(d.flows["base:grain"].produced, 0);
    assert_eq!(
        order(
            &mut e,
            PeopleOrder::Demobilize {
                unit: UnitId(0),
                count: 1960
            }
        )
        .decision,
        Decision::Applied
    );
    assert_eq!(people(&e).adapting, 1960);
    assert_eq!(people(&e).employed, [0; 4]);
    run(&mut e, 47);
    assert_eq!(people(&e).employed, [0; 4]);
    run(&mut e, 24);
    assert_eq!(people(&e).employed, [10, 50, 20, 20]);
    assert_eq!(count(&people(&e)), 2000);
}
#[test]
fn priority_changes_need_adaptation_and_share_workers() {
    let c = edit(content(false), |v| {
        let r = &mut v["extensions"]["population"]["regions"]["base:mill"];
        r["ages"] = json!([0, 100, 0]);
        r["unavailable"] = json!(0);
        r["jobs"] = json!([10, 100, 100, 0]);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    assert_eq!(people(&e).employed, [10, 60, 0, 0]);
    order(
        &mut e,
        PeopleOrder::Priority {
            region: MILL,
            sectors: [2, 1, 0, 3],
        },
    );
    run(&mut e, 23);
    assert_eq!(people(&e).employed, [0, 0, 0, 0]);
    assert_eq!(people(&e).adapting, 70);
    run(&mut e, 48);
    assert_eq!(people(&e).employed, [0, 0, 70, 0]);
}
#[test]
fn demographic_facts_are_paired_conservative_and_idempotent() {
    let mut e = Engine::new(content(false)).unwrap();
    let original = e.audit();
    let migration = PopulationChange::Migrate {
        from: MILL,
        to: RegionId(1),
        age: 1,
        count: 100,
    };
    e.rule_population(1, migration).unwrap();
    e.rule_population(1, migration).unwrap();
    assert_eq!(people(&e).ages[1], 1900);
    assert_eq!(e.audit().adults, original.adults);
    assert!(
        e.rule_population(
            1,
            PopulationChange::Birth {
                region: MILL,
                count: 1
            }
        )
        .is_err()
    );
    e.rule_population(
        2,
        PopulationChange::Birth {
            region: MILL,
            count: 4,
        },
    )
    .unwrap();
    e.rule_population(
        3,
        PopulationChange::Age {
            region: MILL,
            from: 0,
            count: 2,
        },
    )
    .unwrap();
    e.rule_population(
        4,
        PopulationChange::Death {
            region: MILL,
            age: 2,
            count: 3,
        },
    )
    .unwrap();
    e.rule_population(
        5,
        PopulationChange::Immigration {
            region: MILL,
            age: 2,
            count: 6,
        },
    )
    .unwrap();
    e.rule_population(
        6,
        PopulationChange::Emigration {
            region: MILL,
            age: 0,
            count: 1,
        },
    )
    .unwrap();
    assert_eq!(people(&e).ages, [601, 1902, 403]);
    let digest = e.state_digest().unwrap();
    assert!(
        e.rule_population(
            7,
            PopulationChange::Migrate {
                from: MILL,
                to: RegionId(1),
                age: 1,
                count: 1902
            }
        )
        .is_err()
    );
    assert_eq!(e.state_digest().unwrap(), digest);
}
#[test]
fn casualties_separate_deaths_and_wounded_and_recover_gradually() {
    let mut e = Engine::new(content(false)).unwrap();
    e.rule_population(
        1,
        PopulationChange::Casualties {
            unit: UnitId(0),
            killed: 5,
            wounded: 10,
        },
    )
    .unwrap();
    assert_eq!(people(&e).ages[1], 1995);
    assert_eq!(people(&e).serving, 15);
    assert_eq!(people(&e).unavailable, 20);
    run(&mut e, 72);
    assert_eq!(people(&e).unavailable, 20);
    run(&mut e, 24);
    assert_eq!(people(&e).unavailable, 10);
    assert_eq!(people(&e).serving, 15);
}
#[test]
fn shortages_roll_over_window_without_automatic_deaths() {
    let c = edit(content(false), |v| {
        for cell in v["scenario"]["cells"].as_array_mut().unwrap() {
            if cell["resource"] == FOOD && cell["region"] == "base:mill" {
                cell["opening"] = json!(6);
            }
        }
        v["extensions"]["economy"]["lines"]
            .as_array_mut()
            .unwrap()
            .retain(|l| l["recipe"] != "sample.factory:mill");
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    assert_eq!(people(&e).needs[FOOD].satisfaction_bp, 10000);
    assert_eq!(
        (
            people(&e).needs[FOOD].demand,
            people(&e).needs[FOOD].consumed
        ),
        (6, 6)
    );
    run(&mut e, 24);
    assert_eq!(people(&e).needs[FOOD].satisfaction_bp, 5000);
    run(&mut e, 24);
    assert_eq!(people(&e).needs[FOOD].satisfaction_bp, 3333);
    run(&mut e, 24);
    assert_eq!(people(&e).needs[FOOD].satisfaction_bp, 0);
    assert_eq!(people(&e).ages, [600, 2000, 400]);
}
#[test]
fn law_changes_never_create_people_or_recruit_ineligible_groups() {
    let mut e = Engine::new(content(false)).unwrap();
    e.rule_population(
        1,
        PopulationChange::Participation {
            region: MILL,
            basis_points: 5000,
        },
    )
    .unwrap();
    assert_eq!(people(&e).eligible, 1000);
    assert_eq!(people(&e).inactive, 1000);
    assert_eq!(
        order(
            &mut e,
            PeopleOrder::Recruit {
                unit: UnitId(0),
                count: 1000
            }
        )
        .decision,
        Decision::InvalidRequest
    );
    assert_eq!(people(&e).serving, 30);
    assert_eq!(count(&people(&e)), 2000);
}
#[test]
fn commands_deduplicate_and_conflict_across_command_types() {
    let mut e = Engine::new(content(false)).unwrap();
    let g = e.view(HOME).unwrap().government;
    let c = SetPeople {
        request: 1,
        government: g,
        order: PeopleOrder::Recruit {
            unit: UnitId(0),
            count: 5,
        },
    };
    let first = e.step_people(HOME, c).unwrap();
    assert_eq!(first, e.step_people(HOME, c).unwrap());
    assert_eq!(people(&e).serving, 35);
    assert_eq!(
        e.step_budget(
            HOME,
            SetBudget {
                request: 1,
                government: g,
                policy: e.view(HOME).unwrap().policy.unwrap()
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    let repair = SetRepair {
        request: 1,
        government: g,
        region: MILL,
        value_bp: 0,
    };
    assert_eq!(
        e.step(&[(HOME, repair)], None).unwrap()[0].decision,
        Decision::Conflict
    );
    assert!(e.queue(20, HOME, repair).is_err());
    assert_eq!(e.next_request(HOME).unwrap(), 2);
    let wrong = SetPeople {
        request: 2,
        government: g,
        order: c.order,
    };
    assert_eq!(
        e.step_people(SeatId(1), wrong).unwrap().decision,
        Decision::Unauthorized
    );
}
#[test]
fn split_and_succession_preserve_population_and_dynamic_units() {
    let c = edit(content(false), |v| {
        v["scenario"]["contracts"] = json!([]);
        for r in v["scenario"]["regions"].as_array_mut().unwrap() {
            if r["id"] == "base:vale" {
                r["controller"] = json!("base:alder");
            }
        }
    });
    let mut e = Engine::new(c).unwrap();
    order(
        &mut e,
        PeopleOrder::Recruit {
            unit: UnitId(0),
            count: 50,
        },
    );
    let before = e.audit();
    run(&mut e, 22);
    let g = e.view(HOME).unwrap().government;
    e.step(
        &[],
        Some(Transition::Partition {
            from: g,
            regions: vec![MILL],
            units: vec![UnitId(0)],
        }),
    )
    .unwrap();
    run(&mut e, 1);
    assert_eq!(e.audit().adults, before.adults);
    assert_eq!(e.audit().personnel, 80);
    let choices = e.view(HOME).unwrap().authority.choices;
    let rebel = *choices.last().unwrap();
    e.choose_side(HOME, rebel).unwrap();
    assert_eq!(people(&e).serving, 80);
    assert_eq!(e.view(HOME).unwrap().authority.units[0].personnel, 80);
    assert_eq!(
        e.step_people(
            HOME,
            SetPeople {
                request: 2,
                government: g,
                order: PeopleOrder::Recruit {
                    unit: UnitId(0),
                    count: 1
                }
            }
        )
        .unwrap()
        .decision,
        Decision::Unauthorized
    );
    run(&mut e, 21);
    let current = e.view(HOME).unwrap().government;
    e.step(&[], Some(Transition::Succeed(current))).unwrap();
    run(&mut e, 1);
    assert_eq!(
        e.view(HOME).unwrap().government.generation,
        current.generation + 1
    );
    assert_eq!(people(&e).serving, 80);
    let stale = SetPeople {
        request: 3,
        government: current,
        order: PeopleOrder::Recruit {
            unit: UnitId(0),
            count: 1,
        },
    };
    assert_eq!(
        e.step_people(HOME, stale).unwrap().decision,
        Decision::StaleGovernment
    );
}
#[test]
fn population_save_resume_and_parallel_execution_are_identical() {
    let c = content(true);
    let mut a = Engine::new(c.clone()).unwrap();
    let mut b = Engine::new(c.clone()).unwrap();
    for tick in 0..192 {
        a.step_with(&[], None, Execution::Serial).unwrap();
        b.step_with(&[], None, Execution::Parallel).unwrap();
        assert_eq!(a.state_digest().unwrap(), b.state_digest().unwrap());
        if tick == 50 {
            b = Engine::restore_json(c.clone(), &b.save_json().unwrap()).unwrap();
        }
    }
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    assert_eq!(
        Engine::inspect_json(&a.save_json().unwrap())
            .unwrap()
            .unwrap()
            .format,
        5
    );
}
#[test]
fn transport_needs_workers_and_imports_feed_civilian_demand() {
    let c = content(true);
    let mut with = Engine::new(c.clone()).unwrap();
    run(&mut with, 72);
    assert!(
        with.view(SeatId(2)).unwrap().regions[2]
            .population
            .as_ref()
            .unwrap()
            .needs[FOOD]
            .consumed
            > 0
    );
    let c = edit(c, |v| {
        v["extensions"]["population"]["regions"]["base:mill"]["jobs"][2] = json!(0)
    });
    let mut without = Engine::new(c).unwrap();
    run(&mut without, 48);
    assert!(
        without
            .view(HOME)
            .unwrap()
            .orders
            .iter()
            .all(|o| o.sent == 0)
    );
}
#[test]
fn invalid_population_content_is_rejected() {
    for kind in 0..5 {
        let c = edit(content(false), |v| {
            let p = &mut v["extensions"]["population"];
            match kind {
                0 => p["satisfaction_days"] = json!(0),
                1 => p["regions"]["base:mill"]["priority"] = json!([0, 0, 1, 2]),
                2 => p["regions"]["base:mill"]["ages"] = json!([0, 20, 0]),
                3 => p["needs"]["unknown:bad"] = json!(1),
                _ => p["regions"]
                    .as_object_mut()
                    .unwrap()
                    .remove("base:port")
                    .map(|_| ())
                    .unwrap(),
            }
        });
        assert!(Engine::new(c).is_err());
    }
}
#[test]
fn overflowing_daily_needs_roll_back_the_whole_hour() {
    let c = edit(content(false), |v| {
        v["extensions"]["population"]["needs"][FOOD] = json!(u64::MAX)
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 23);
    let digest = e.state_digest().unwrap();
    assert!(e.step(&[], None).is_err());
    assert_eq!(e.state_digest().unwrap(), digest);
}

#[test]
fn administrative_staffing_and_mobilization_reduce_tax_collection() {
    let c = edit(content(false), |v| {
        let r = &mut v["extensions"]["population"]["regions"]["base:mill"];
        r["ages"] = json!([0, 2030, 0]);
        r["unavailable"] = json!(0);
        r["jobs"] = json!([0, 1000, 0, 1000]);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    assert_eq!(e.view(HOME).unwrap().fiscal.unwrap().income, 20);
    order(
        &mut e,
        PeopleOrder::Recruit {
            unit: UnitId(0),
            count: 1000,
        },
    );
    run(&mut e, 23);
    assert_eq!(people(&e).employed, [0, 1000, 0, 0]);
    assert_eq!(e.view(HOME).unwrap().fiscal.unwrap().income, 0);
}
#[test]
fn civilian_demand_replaces_fixed_need_and_recovers_over_the_window() {
    let mut e = Engine::new(content(false)).unwrap();
    run(&mut e, 24);
    assert_eq!(people(&e).needs[FOOD].satisfaction_bp, 0);
    run(&mut e, 72);
    assert_eq!(people(&e).needs[FOOD].satisfaction_bp, 10000);
    let c = edit(content(false), |v| {
        for cell in v["scenario"]["cells"].as_array_mut().unwrap() {
            if cell["region"] == "base:mill" && cell["resource"] == FOOD {
                cell["daily_need"] = json!(100);
                cell["opening"] = json!(100);
            }
        }
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    assert_eq!(people(&e).needs[FOOD].consumed, 6);
}
#[test]
fn demographic_audit_and_waiting_workers_survive_all_worker_counts() {
    let c = content(true);
    let mut base = Engine::new(c.clone()).unwrap();
    base.rule_population(
        1,
        PopulationChange::Birth {
            region: MILL,
            count: 7,
        },
    )
    .unwrap();
    base.rule_population(
        2,
        PopulationChange::Casualties {
            unit: UnitId(0),
            killed: 2,
            wounded: 4,
        },
    )
    .unwrap();
    base.rule_population(
        3,
        PopulationChange::Migrate {
            from: MILL,
            to: RegionId(1),
            age: 1,
            count: 10,
        },
    )
    .unwrap();
    assert_eq!(
        base.view(SeatId(1)).unwrap().regions[1]
            .population
            .as_ref()
            .unwrap()
            .adapting,
        8
    );
    order(
        &mut base,
        PeopleOrder::Demobilize {
            unit: UnitId(0),
            count: 10,
        },
    );
    let a = base.population_audit().unwrap();
    assert_eq!((a.births, a.military_deaths, a.living), (7, 2, 4505));
    let snapshot = base.save_json().unwrap();
    let mut reference = Engine::restore_json(c.clone(), &snapshot).unwrap();
    run(&mut reference, 191);
    for workers in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap();
        let mut e = Engine::restore_json(c.clone(), &snapshot).unwrap();
        for tick in 0..191 {
            pool.install(|| e.step_with(&[], None, Execution::Parallel))
                .unwrap();
            if tick == 65 {
                e = Engine::restore_json(c.clone(), &e.save_json().unwrap()).unwrap();
            }
        }
        assert_eq!(e.save_json().unwrap(), reference.save_json().unwrap());
    }
}
