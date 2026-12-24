use game_content::{Validated, load_packs};
use game_sim::{Execution, Simulation, hourly::*};
use serde_json::{Value, json};
use std::path::Path;

const HOME: SeatId = SeatId(0);
const METAL: &str = "sample.factory:metal";
const FUEL: &str = "sample.factory:fuel";
const FOOD: &str = "sample.factory:food";
const EQUIP: &str = "sample.factory:equipment";
const MILL: &str = "base:mill";
const ALDER: &str = "base:alder";

fn factory() -> Validated {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    load_packs(&[root.join("sample.factory"), root.join("base")]).unwrap()
}
fn edit(c: &Validated, f: impl FnOnce(&mut Value)) -> Validated {
    let mut data = serde_json::to_value(c).unwrap();
    f(&mut data);
    serde_json::from_value(data).unwrap()
}
fn cell<'a>(data: &'a mut Value, k: &str) -> &'a mut Value {
    data["scenario"]["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["resource"] == k)
        .unwrap()
}
fn isolated() -> Validated {
    edit(&factory(), |v| {
        for c in v["scenario"]["cells"].as_array_mut().unwrap() {
            c["base_output"] = json!(0);
            c["daily_need"] = json!(0);
            c["opening"] = json!(0);
        }
        cell(v, METAL)["opening"] = json!(5);
        cell(v, FUEL)["opening"] = json!(1);
        v["extensions"]["funds"][ALDER] = json!(10);
        v["extensions"]["adults"][MILL] = json!(10);
        let e = &mut v["extensions"]["economy"];
        e["sites"][MILL] = json!({"jobs":10,"population":10,"machines":1,"power":5});
        e["payments"] = json!([]);
        e["budgets"][ALDER]["research_days"] = json!(0);
        e["lines"]
            .as_array_mut()
            .unwrap()
            .retain(|l| l["recipe"] == "sample.factory:machines");
    })
}
fn run(e: &mut Engine, n: usize) {
    for _ in 0..n {
        e.step(&[], None).unwrap();
    }
}
fn first(c: Validated) -> (FiscalDay, SiteDay) {
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    let view = e.view(HOME).unwrap();
    (view.fiscal.unwrap(), view.regions[0].daily.clone().unwrap())
}

#[test]
fn v07_single_complete_batch_or_no_debit() {
    let c = isolated();
    assert!(Simulation::new(c.clone()).is_err());
    let (f, r) = first(c.clone());
    assert_eq!(
        (f.opening, f.reserved, f.production, f.released, f.closing),
        (10, 10, 10, 0, 0)
    );
    assert_eq!((r.jobs_used, r.machine_days, r.power_used), (10, 1, 5));
    assert_eq!(r.flows[METAL].inputs, 5);
    assert_eq!(r.flows[FUEL].inputs, 1);
    assert_eq!(r.flows[EQUIP].closing, 1);
    assert_eq!((r.lines[0].batches, r.lines[1].batches), (1, 0));
    for shortage in ["jobs", "machines", "power", "cash", "limit", METAL, FUEL] {
        let short = edit(&c, |v| match shortage {
            "jobs" | "machines" | "power" => {
                v["extensions"]["economy"]["sites"][MILL][shortage] = json!(0)
            }
            "cash" => v["extensions"]["funds"][ALDER] = json!(9),
            "limit" => v["extensions"]["economy"]["budgets"][ALDER]["production_limit"] = json!(9),
            k => cell(v, k)["opening"] = json!(0),
        });
        let (f, r) = first(short);
        assert_eq!(
            (f.production, f.released, f.opening),
            (0, f.reserved, f.closing),
            "{shortage}"
        );
        assert_eq!((r.jobs_used, r.machine_days, r.power_used), (0, 0, 0));
        assert!(
            r.flows
                .values()
                .all(|x| x.opening == x.closing && x.inputs == 0 && x.produced == 0)
        );
        assert!(r.lines.iter().all(|l| l.constraint.is_some()));
    }
}

#[test]
fn frozen_raw_and_intermediate_pools_rotate_daily() {
    let mut e = Engine::new(factory()).unwrap();
    run(&mut e, 24);
    let v = e.view(HOME).unwrap();
    let r = v.regions[0].daily.as_ref().unwrap();
    let t = v.fiscal.unwrap();
    assert_eq!(
        (
            t.opening, t.income, t.paid, t.service, t.research, t.closing
        ),
        (125, 20, 10, 6, 1, 110)
    );
    assert_eq!((t.reserved, t.production, t.released), (38, 18, 20));
    assert_eq!((r.flows[FOOD].produced, r.flows[FOOD].unmet), (0, 4));
    assert_eq!(
        (
            r.flows[METAL].produced,
            r.flows[METAL].inputs,
            r.flows[METAL].closing
        ),
        (6, 5, 6)
    );
    assert_eq!(r.flows[EQUIP].produced, 1);
    assert_eq!(e.view(SeatId(1)).unwrap().authority.available, 10);
    assert!(e.view(SeatId(1)).unwrap().regions[0].daily.is_none());
    run(&mut e, 24);
    let d = e.view(HOME).unwrap().regions[0].daily.clone().unwrap();
    assert_eq!(
        (
            d.flows[FOOD].produced,
            d.flows[FOOD].consumed,
            d.flows[FOOD].closing
        ),
        (8, 4, 4)
    );
    assert_eq!(
        d.lines
            .iter()
            .find(|l| l.id == "sample.factory:b")
            .unwrap()
            .batches,
        1
    );
    assert_eq!(
        d.lines
            .iter()
            .find(|l| l.id == "sample.factory:a")
            .unwrap()
            .batches,
        0
    );
}

#[test]
fn payments_are_reserved_before_production_and_arrears_are_carried() {
    let c = edit(&isolated(), |v| {
        v["extensions"]["funds"][ALDER] = json!(25);
        v["extensions"]["economy"]["payments"] = json!([{"id":"sample.factory:p","day":1,"payer":ALDER,"recipient":"base:birch","amount":20}]);
    });
    let mut e = Engine::new(c.clone()).unwrap();
    run(&mut e, 24);
    let day = e.view(HOME).unwrap().fiscal.unwrap();
    assert_eq!(
        (
            day.paid,
            day.reserved,
            day.production,
            day.released,
            day.closing
        ),
        (20, 5, 0, 5, 5)
    );
    assert_eq!(e.audit().free_cash, 25);
    let mut e = Engine::new(edit(&c, |v| {
        v["extensions"]["funds"][ALDER] = json!(3);
        v["extensions"]["economy"]["sites"][MILL]["population"] = json!(1250);
    }))
    .unwrap();
    run(&mut e, 48);
    let f = e.view(HOME).unwrap().fiscal.unwrap();
    assert_eq!((f.unpaid, f.arrears, f.closing), (17, [5, 0], 0));
    assert_eq!(e.view(SeatId(1)).unwrap().authority.available, 3);
}

#[test]
fn every_hour_matches_serial_threads_reordering_and_snapshots() {
    let c = factory();
    let mut e = Engine::new(c.clone()).unwrap();
    let mut expected = Vec::new();
    for _ in 0..192 {
        run(&mut e, 1);
        expected.push(e.state_digest().unwrap());
    }
    for n in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        let mut e = Engine::new(c.clone()).unwrap();
        for (i, hash) in expected.iter().enumerate() {
            pool.install(|| e.step_with(&[], None, Execution::Parallel))
                .unwrap();
            if [22, 23, 24, 71, 143, 191].contains(&i) {
                let data = e.save_json().unwrap();
                let info = Engine::inspect_json(&data).unwrap().unwrap();
                assert_eq!(
                    (info.format, info.resources.len(), info.lines.len()),
                    (3, 7, 5)
                );
                e = Engine::restore_json(c.clone(), &data).unwrap();
            }
            assert_eq!(&e.state_digest().unwrap(), hash, "hour {i}, workers {n}");
        }
    }
    let reversed = edit(&c, |v| {
        v["scenario"]["cells"].as_array_mut().unwrap().reverse();
        v["extensions"]["economy"]["lines"]
            .as_array_mut()
            .unwrap()
            .reverse();
        v["extensions"]["economy"]["recipes"]
            .as_array_mut()
            .unwrap()
            .reverse();
    });
    assert_eq!(first(reversed), first(c));
}

#[test]
fn maintenance_carries_over_days_and_uses_only_opening_spares() {
    let c = edit(&isolated(), |v| {
        v["extensions"]["funds"][ALDER] = json!(5000);
        cell(v, METAL)["opening"] = json!(1000);
        cell(v, FUEL)["opening"] = json!(200);
        let e = &mut v["extensions"]["economy"];
        e["sites"][MILL] = json!({"jobs":500,"population":500,"machines":50,"power":250});
        e["budgets"][ALDER]["production_limit"] = json!(1000);
        for l in e["lines"].as_array_mut().unwrap() {
            l["batches"] = json!(25);
        }
    });
    let mut engine = Engine::new(c.clone()).unwrap();
    run(&mut engine, 24);
    let mut e = Engine::restore_json(c.clone(), &engine.save_json().unwrap()).unwrap();
    run(&mut e, 24);
    let day = e.view(HOME).unwrap().regions[0].daily.clone().unwrap();
    assert_eq!(
        (
            day.machine_days,
            day.flows[EQUIP].maintenance,
            day.flows[EQUIP].closing
        ),
        (50, 1, 99)
    );
    let (_, day) = first(edit(&c, |v| {
        let e = &mut v["extensions"]["economy"];
        e["sites"][MILL] = json!({"jobs":1000,"population":1000,"machines":100,"power":500});
        for l in e["lines"].as_array_mut().unwrap() {
            l["batches"] = json!(50);
        }
    }));
    assert_eq!(day.machine_days, 99);
    assert_eq!(day.flows[EQUIP].closing, 99);
    assert!(
        day.lines
            .iter()
            .any(|l| l.constraint.as_deref() == Some("maintenance"))
    );
}

#[test]
fn overflow_rolls_back_work_income_and_command_receipts() {
    let c = edit(&factory(), |v| cell(v, EQUIP)["opening"] = json!(u64::MAX));
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 23);
    let before = e.save_json().unwrap();
    let cmd = SetRepair {
        request: 1,
        government: e.view(HOME).unwrap().government,
        region: RegionId(0),
        value_bp: 2000,
    };
    assert!(
        e.step_with(&[(HOME, cmd)], None, Execution::Parallel)
            .is_err()
    );
    assert_eq!(e.save_json().unwrap(), before);
    assert_eq!(e.next_request(HOME).unwrap(), 1);
}

#[test]
fn validates_loads_references_and_priority() {
    for bad in [
        edit(&factory(), |v| {
            v["extensions"]["economy"]["load"][EQUIP] = json!(0)
        }),
        edit(&factory(), |v| {
            v["extensions"]["economy"]["lines"][0]["recipe"] = json!("bad:missing")
        }),
        edit(&factory(), |v| {
            v["extensions"]["economy"]["recipes"][0]["inputs"]["missing:resource"] = json!(3)
        }),
    ] {
        assert!(Engine::new(bad).is_err());
    }
    let (_, r) = first(edit(&isolated(), |v| {
        v["extensions"]["economy"]["lines"][1]["priority"] = json!(9)
    }));
    assert_eq!(
        r.lines
            .iter()
            .find(|l| l.id == "sample.factory:b")
            .unwrap()
            .batches,
        1
    );
}

#[test]
fn budget_authority_replay_and_research_priority() {
    let c = edit(&isolated(), |v| {
        v["extensions"]["economy"]["budgets"][ALDER]["research_days"] = json!(1)
    });
    let mut e = Engine::new(c.clone()).unwrap();
    let id = e.view(HOME).unwrap().government;
    let cmd = SetBudget {
        request: 1,
        government: id,
        policy: Policy {
            production_limit: 10,
            research_first: true,
        },
    };
    assert_eq!(
        e.step_budget(SeatId(1), cmd).unwrap().decision,
        Decision::Unauthorized
    );
    let first = e.step_budget(HOME, cmd).unwrap();
    assert_eq!(first.decision, Decision::Applied);
    let mut e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    assert_eq!(e.step_budget(HOME, cmd).unwrap(), first);
    assert_eq!(e.next_request(HOME).unwrap(), 2);
    let conflicting = SetRepair {
        request: 1,
        government: id,
        region: RegionId(0),
        value_bp: 2500,
    };
    assert!(e.queue(20, HOME, conflicting).is_err());
    assert_eq!(
        e.step(&[(HOME, conflicting)], None).unwrap()[0].decision,
        Decision::Conflict
    );
    run(&mut e, 19);
    e.step(&[], Some(Transition::Succeed(id))).unwrap();
    let v = e.view(HOME).unwrap();
    assert_eq!(v.policy, Some(cmd.policy));
    let f = v.fiscal.unwrap();
    assert_eq!((f.research, f.production, f.closing), (1, 0, 9));
    assert_eq!(
        e.step_budget(HOME, SetBudget { request: 2, ..cmd })
            .unwrap()
            .decision,
        Decision::StaleGovernment
    );
    assert!(e.view(HOME).unwrap().fiscal.is_none());
}

#[test]
fn two_active_governments_and_a_split_keep_separate_accounts() {
    let c = edit(&factory(), |v| {
        v["scenario"]["contracts"] = json!([]);
        v["scenario"]["regions"][2]["controller"] = json!(ALDER);
        v["extensions"]["adults"]["base:vale"] = json!(1000);
        v["extensions"]["funds"]["base:birch"] = json!(60);
        for id in ["base:port", "base:vale"] {
            let name = id.split_once(':').unwrap().1;
            let e = &mut v["extensions"]["economy"];
            e["sites"][id] = json!({"jobs":1000,"population":1000,"machines":1,"power":5});
            e["lines"].as_array_mut().unwrap().push(json!({"id":format!("sample.factory:{name}"),"region":id,"recipe":"sample.factory:mill","priority":5,"batches":1}));
            v["scenario"]["cells"].as_array_mut().unwrap().push(json!({"region":id,"resource":"base:grain","opening":80,"base_output":0,"daily_need":0}));
        }
    });
    let mut e = Engine::new(c.clone()).unwrap();
    run(&mut e, 23);
    let change = Transition::Split {
        from: e.view(HOME).unwrap().government,
        region: RegionId(2),
    };
    e.step(&[], Some(change)).unwrap();
    let before = e.audit();
    let snapshot = e.save_json().unwrap();
    let mut parallel = Engine::restore_json(c, &snapshot).unwrap();
    for run in [&mut parallel, &mut e] {
        run.step(&[], None).unwrap();
        assert_eq!(before, run.audit());
        let new = run.view(HOME).unwrap().authority.choices[1];
        run.choose_side(HOME, new).unwrap();
        let v = run.view(HOME).unwrap();
        assert!(v.regions[0].industry.is_none() && v.regions[2].daily.is_none());
    }
    for _ in 25..192 {
        e.step(&[], None).unwrap();
        parallel.step_with(&[], None, Execution::Parallel).unwrap();
        assert_eq!(e.state_digest().unwrap(), parallel.state_digest().unwrap());
    }
    assert_eq!(e.view(HOME).unwrap().fiscal.unwrap().production, 4);
    assert_eq!(e.view(SeatId(1)).unwrap().fiscal.unwrap().production, 4);
}

#[test]
fn harvest_only_modifies_grain_and_metal_cannot_flow_between_sites() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let c = load_packs(&[
        root.join("sample.harvest"),
        root.join("base"),
        root.join("sample.factory"),
    ])
    .unwrap();
    let (_, site) = first(c);
    assert_eq!(site.flows["base:grain"].produced, 110);
    assert_eq!(site.flows["sample.factory:ore"].produced, 10);
    let (_, site) = first(edit(&isolated(), |v| {
        v["scenario"]["contracts"] = json!([]);
        v["scenario"]["regions"][2]["controller"] = json!(ALDER);
        cell(v, METAL)["region"] = json!("base:vale");
    }));
    assert_eq!(site.flows[EQUIP].produced, 0);
}

#[test]
fn unequal_requests_share_slots_in_proportion() {
    let (_, r) = first(edit(&isolated(), |v| {
        v["extensions"]["funds"][ALDER] = json!(60);
        cell(v, METAL)["opening"] = json!(40);
        cell(v, FUEL)["opening"] = json!(8);
        let e = &mut v["extensions"]["economy"];
        e["sites"][MILL] = json!({"jobs":40,"population":40,"machines":4,"power":20});
        e["lines"][0]["batches"] = json!(2);
        e["lines"][1]["batches"] = json!(6);
    }));
    assert_eq!((r.lines[0].batches, r.lines[1].batches), (1, 3));
}
