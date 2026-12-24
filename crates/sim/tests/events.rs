use game_content::{Validated, load_packs};
use game_sim::{Execution, hourly::*};
use serde_json::{Value, json};
use std::path::Path;
const HOME: SeatId = SeatId(0);
fn content() -> Validated {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    load_packs(&[
        root.join("base"),
        root.join("sample.engineering"),
        root.join("sample.events"),
    ])
    .unwrap()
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
fn view(e: &Engine) -> View {
    e.view(HOME).unwrap()
}
fn diagnostics(e: &Engine, key: &str) -> RuleDiagnostic {
    e.rule_diagnostics()
        .into_iter()
        .find(|d| d.key.ends_with(key))
        .unwrap()
}
fn choose(e: &mut Engine, instance: u64, option: u32) -> Receipt {
    let cmd = ChooseEvent {
        request: e.next_request(HOME).unwrap(),
        government: view(e).government,
        instance,
        option,
    };
    e.step_event(HOME, cmd).unwrap()
}
fn basic(events: Value) -> Validated {
    edit(content(), |v| {
        v["extensions"]["rules"]["events"] = events;
    })
}
fn automatic(key: &str, when: Value, effects: Value) -> Value {
    json!({"id":format!("sample.events:{key}"),"root":format!("sample.events:{key}"),"title":key,"region":"base:mill","hook":"day_start","kind":"automatic","days":[1,8],"every_days":1,"cooldown_days":0,"max_fires":1,"priority":10,"lifetime_days":3,"when":when,"effects":effects,"options":[]})
}
fn variable(key: &str, n: i64) -> Value {
    json!({"type":"variable","key":format!("sample.events:{key}"),"delta":n})
}
fn condition(key: &str, value: i64) -> Value {
    json!({"type":"compare","query":{"type":"variable","key":format!("sample.events:{key}")},"op":"eq","value":value})
}

#[test]
fn conditions_read_stage_snapshot_and_once_rules_survive_restart() {
    let c = basic(json!([
        automatic(
            "a",
            json!({"type":"always"}),
            json!([variable("applied", 1)])
        ),
        automatic("b", condition("applied", 1), json!([variable("policy", 1)]))
    ]));
    let mut e = Engine::new(c.clone()).unwrap();
    run(&mut e, 1);
    assert_eq!(diagnostics(&e, ":a").fires, 1);
    assert_eq!(diagnostics(&e, ":b").fires, 0);
    e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    run(&mut e, 24);
    assert_eq!(diagnostics(&e, ":b").fires, 1);
    run(&mut e, 24);
    assert_eq!(diagnostics(&e, ":a").fires, 1);
}
#[test]
fn root_deduplication_narrative_budget_and_crisis_are_separate() {
    let mut e = Engine::new(content()).unwrap();
    run(&mut e, 1);
    let v = view(&e).events.unwrap();
    assert_eq!(v.pending.len(), 1);
    assert_eq!(v.narrative_used, 1);
    assert_eq!(
        diagnostics(&e, ":c_duplicate").reason.as_deref(),
        Some("root already has a pending item")
    );
    run(&mut e, 72);
    assert!(
        view(&e)
            .events
            .unwrap()
            .pending
            .iter()
            .any(|p| p.key.ends_with(":g_crisis"))
    );
    assert_eq!(view(&e).events.unwrap().narrative_used, 1);
}
#[test]
fn chosen_option_spends_cash_starts_project_and_schedules_followup() {
    let c = content();
    let mut e = Engine::new(c.clone()).unwrap();
    run(&mut e, 1);
    let item = view(&e).events.unwrap().pending[0].clone();
    let cash = view(&e).authority.available;
    assert_eq!(choose(&mut e, item.instance, 0).decision, Decision::Applied);
    assert_eq!(view(&e).authority.available, cash - 5);
    assert_eq!(
        view(&e).engineering.unwrap().projects[3].stage,
        ProjectStage::Work
    );
    let snapshot = e.save_json().unwrap();
    e = Engine::restore_json(c, &snapshot).unwrap();
    run(&mut e, 47);
    assert_eq!(diagnostics(&e, ":h_followup").fires, 1);
}
#[test]
fn expired_agenda_keeps_status_quo_and_emits_one_last_day_reminder() {
    let mut e = Engine::new(content()).unwrap();
    run(&mut e, 73);
    assert!(
        view(&e)
            .events
            .unwrap()
            .pending
            .iter()
            .all(|p| !p.key.ends_with(":b_agenda"))
    );
    assert_eq!(
        e.rule_records()
            .iter()
            .filter(|r| r.event.ends_with(":b_agenda") && r.outcome == "last day reminder")
            .count(),
        1
    );
    assert!(
        e.rule_records()
            .iter()
            .any(|r| r.outcome == "expired, status quo retained")
    );
    assert_eq!(
        view(&e).engineering.unwrap().projects[3].stage,
        ProjectStage::Queued
    );
}
#[test]
fn option_effects_are_atomic_and_recheck_actual_cash() {
    let c = edit(content(), |v| {
        let effects = &mut v["extensions"]["rules"]["events"][1]["options"][0]["effects"];
        effects.as_array_mut().unwrap().push(
            json!({"type":"resource","region":"base:mill","resource":"base:grain","delta":-1}),
        );
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 1);
    let item = view(&e).events.unwrap().pending[0].clone();
    let cmd = SetBudget {
        request: e.next_request(HOME).unwrap(),
        government: view(&e).government,
        policy: Policy {
            production_limit: 0,
            research_first: false,
        },
    };
    e.step_budget(HOME, cmd).unwrap();
    // The first option initially has grain, then a host-independent regular repair command changes no stock.
    assert!(item.options[0].available);
    assert_eq!(choose(&mut e, item.instance, 0).decision, Decision::Applied);
    assert!(e.rule_records().iter().any(|r| r.outcome == "selected"));
    let c = basic(json!([automatic(
        "a",
        json!({"type":"always"}),
        json!([variable("applied",1),{"type":"cash","region":"base:mill","delta":-990000}])
    )]));
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 1);
    assert_eq!(diagnostics(&e, ":a").fires, 0);
    assert!(e.rule_records()[0].effects.is_empty());
    let saved: Value = serde_json::from_str(&e.save_json().unwrap()).unwrap();
    assert_eq!(
        saved["state"]["rules"]["variables"]["sample.events:applied"],
        0
    );
}
#[test]
fn stage_grants_do_not_fund_same_stage_spending_and_failed_effects_do_not_leak() {
    let c = basic(json!([
        automatic(
            "a",
            json!({"type":"always"}),
            json!([{"type":"resource","region":"base:mill","resource":"base:grain","delta":10}])
        ),
        automatic(
            "b",
            json!({"type":"always"}),
            json!([variable("policy",1),{"type":"resource","region":"base:mill","resource":"base:grain","delta":-5}])
        ),
        automatic(
            "c",
            json!({"type":"always"}),
            json!([{"type":"resource","region":"base:mill","resource":"base:grain","delta":-1}])
        )
    ]));
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 1);
    assert_eq!(view(&e).regions[0].industry.as_ref().unwrap().stock, 10);
    assert_eq!(diagnostics(&e, ":b").fires, 0);
    assert_eq!(diagnostics(&e, ":c").fires, 1);
}
#[test]
fn delivery_hook_observes_actual_acceptance_and_notice_needs_no_click() {
    let mut e = Engine::new(content()).unwrap();
    run(&mut e, 24);
    assert_eq!(diagnostics(&e, ":d_delivery").fires, 0);
    run(&mut e, 24);
    assert_eq!(diagnostics(&e, ":d_delivery").fires, 1);
    assert!(
        view(&e)
            .events
            .unwrap()
            .pending
            .iter()
            .all(|p| !p.key.ends_with(":d_delivery"))
    );
}
#[test]
fn modifier_expiration_combines_once_and_day_end_material_grants_balance() {
    let mut boost = automatic(
        "boost",
        json!({"type":"always"}),
        json!([{"type":"production","region":"base:mill","resource":"base:grain","basis_points":1000,"days":2,"cap":null}]),
    );
    let mut grant = automatic(
        "grant",
        json!({"type":"always"}),
        json!([{"type":"resource","region":"base:mill","resource":"sample.engineering:food","delta":5},{"type":"cash","region":"base:mill","delta":2}]),
    );
    grant["hook"] = json!("day_end");
    boost["max_fires"] = json!(1);
    let mut e = Engine::new(basic(json!([boost, grant]))).unwrap();
    run(&mut e, 24);
    let v = view(&e);
    let d = v.regions[0].daily.as_ref().unwrap();
    assert_eq!(d.flows["base:grain"].produced, 110);
    assert_eq!(d.flows["sample.engineering:food"].rule_added, 5);
    assert_eq!(v.fiscal.unwrap().rule_added, 2);
    run(&mut e, 24);
    assert_eq!(
        view(&e).regions[0].daily.as_ref().unwrap().flows["base:grain"].produced,
        110
    );
    run(&mut e, 24);
    assert_eq!(
        view(&e).regions[0].daily.as_ref().unwrap().flows["base:grain"].produced,
        100
    );
}
#[test]
fn pending_event_permissions_change_on_split_and_succession() {
    let c = edit(content(), |v| {
        v["extensions"]["rules"]["events"][1]["region"] = json!("base:port")
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 1);
    let pending = view(&e).events.unwrap().pending[0].instance;
    let old = view(&e).government;
    run(&mut e, 22);
    e.step(
        &[],
        Some(Transition::Split {
            from: old,
            region: RegionId(1),
        }),
    )
    .unwrap();
    run(&mut e, 1);
    assert!(
        view(&e)
            .events
            .unwrap()
            .pending
            .iter()
            .all(|p| p.instance != pending)
    );
    assert_ne!(choose(&mut e, pending, 0).decision, Decision::Applied);
    assert!(e.view(SeatId(2)).unwrap().events.unwrap().recent.is_empty());
}
#[test]
fn event_requests_are_idempotent_and_conflict_with_all_settings() {
    let mut e = Engine::new(content()).unwrap();
    run(&mut e, 1);
    let g = view(&e).government;
    let cmd = ChooseEvent {
        request: 1,
        government: g,
        instance: view(&e).events.unwrap().pending[0].instance,
        option: 1,
    };
    let first = e.step_event(HOME, cmd).unwrap();
    let before_retry = e.save_json().unwrap();
    e = Engine::restore_json(content(), &before_retry).unwrap();
    assert_eq!(e.step_event(HOME, cmd).unwrap(), first);
    assert_eq!(e.next_tick(), 2, "a retry must not consume an hour");
    assert_eq!(e.save_json().unwrap(), before_retry);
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
        e.step_engineering(
            HOME,
            SetEngineering {
                request: 1,
                government: g,
                order: EngineeringOrder::Start(ProjectId(3))
            }
        )
        .unwrap()
        .decision,
        Decision::Conflict
    );
    assert_eq!(
        e.step(
            &[(
                HOME,
                SetRepair {
                    request: 1,
                    government: g,
                    region: RegionId(0),
                    value_bp: 0
                }
            )],
            None
        )
        .unwrap()[0]
            .decision,
        Decision::Conflict
    );
    assert_eq!(
        e.step_event(SeatId(1), ChooseEvent { request: 2, ..cmd })
            .unwrap()
            .decision,
        Decision::Unauthorized
    );
}
#[test]
fn boolean_predicates_random_draws_and_all_workers_replay_identically() {
    let c = edit(content(), |v| {
        v["extensions"]["rules"]["events"][0]["when"] = json!({"type":"all","terms":[{"type":"chance","basis_points":5500},{"type":"not","term":{"type":"compare","query":{"type":"day"},"op":"lt","value":1}}]});
    });
    let mut reference = Engine::new(c.clone()).unwrap();
    run(&mut reference, 1);
    let p = view(&reference).events.unwrap().pending[0].instance;
    choose(&mut reference, p, 0);
    let snapshot = reference.save_json().unwrap();
    run(&mut reference, 190);
    for workers in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap();
        let mut e = Engine::restore_json(c.clone(), &snapshot).unwrap();
        for tick in 0..190 {
            pool.install(|| e.step_with(&[], None, Execution::Parallel))
                .unwrap();
            if tick == 35 {
                e = Engine::restore_json(c.clone(), &e.save_json().unwrap()).unwrap();
            }
        }
        assert_eq!(e.save_json().unwrap(), reference.save_json().unwrap());
    }
}
#[test]
fn invalid_namespace_missing_module_deep_conditions_and_zero_delay_are_rejected() {
    for kind in 0..4 {
        let c = edit(content(), |v| {
            let r = &mut v["extensions"]["rules"];
            match kind {
                0 => r["events"][0]["effects"][1]["key"] = json!("foreign:key"),
                1 => {
                    r["events"][0]["when"] = json!({"type":"compare","query":{"type":"variable","key":"sample.events:missing"},"op":"eq","value":1})
                }
                2 => {
                    let mut condition = json!({"type":"always"});
                    for _ in 0..17 {
                        condition = json!({"type":"not","term":condition});
                    }
                    r["events"][0]["when"] = condition;
                }
                _ => {
                    r["events"][0]["effects"] =
                        json!([{"type":"schedule","event":"sample.events:h_followup","hours":0}])
                }
            }
        });
        assert!(Engine::new(c).is_err());
    }
}

#[test]
fn changed_cash_disables_an_option_without_applying_its_earlier_effects() {
    let mut drain = automatic(
        "z_drain",
        json!({"type":"always"}),
        json!([{"type":"cash","region":"base:mill","delta":-990}]),
    );
    drain["hook"] = json!("day_end");
    let c = edit(content(), |v| {
        for b in v["extensions"]["economy"]["budgets"]
            .as_object_mut()
            .unwrap()
            .values_mut()
        {
            b["production_limit"] = json!(0);
            b["research_days"] = json!(0);
        }
        v["extensions"]["engineering"]["budgets"]["base:alder"]["limit"] = json!(0);
        v["extensions"]["funds"]["base:alder"] = json!(1008);
        let rules = &mut v["extensions"]["rules"]["events"];
        rules[1]["options"][0]["effects"]
            .as_array_mut()
            .unwrap()
            .insert(0, variable("policy", 3));
        rules.as_array_mut().unwrap().push(drain);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 1);
    let item = view(&e).events.unwrap().pending[0].clone();
    assert!(item.options[0].available);
    run(&mut e, 23);
    assert_eq!(view(&e).authority.available, 0);
    assert!(!view(&e).events.unwrap().pending[0].options[0].available);
    assert_eq!(
        choose(&mut e, item.instance, 0).decision,
        Decision::InvalidRequest
    );
    let saved: Value = serde_json::from_str(&e.save_json().unwrap()).unwrap();
    assert_eq!(
        saved["state"]["rules"]["variables"]["sample.events:policy"],
        0
    );
}
#[test]
fn agenda_requires_two_distinct_feasible_results_and_cannot_exhaust_the_country_budget() {
    let c = edit(content(), |v| {
        let r = &mut v["extensions"]["rules"];
        r["narrative_limit"] = json!(0);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 73);
    assert!(
        view(&e)
            .events
            .unwrap()
            .pending
            .iter()
            .all(|p| p.kind != game_content::RuleKind::Agenda)
    );
    assert!(
        view(&e)
            .events
            .unwrap()
            .pending
            .iter()
            .any(|p| p.kind == game_content::RuleKind::Crisis)
    );
    let c = edit(content(), |v| {
        let r = &mut v["extensions"]["rules"];
        r["events"][1]["options"][0]["effects"] = json!([]);
        r["events"][1]["options"][1]["effects"] = json!([]);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 1);
    assert!(view(&e).events.unwrap().pending.is_empty());
    assert_eq!(
        diagnostics(&e, ":b_agenda").reason.as_deref(),
        Some("fewer than two feasible options")
    );
}
#[test]
fn cooldown_and_maximum_fires_bound_repeat_automatic_effects() {
    let mut recurring = automatic(
        "repeat",
        json!({"type":"always"}),
        json!([variable("applied", 1)]),
    );
    recurring["max_fires"] = json!(3);
    recurring["cooldown_days"] = json!(2);
    let mut e = Engine::new(basic(json!([recurring]))).unwrap();
    run(&mut e, 192);
    assert_eq!(diagnostics(&e, ":repeat").fires, 3);
    assert_eq!(
        e.rule_records()
            .iter()
            .filter(|r| r.outcome == "applied")
            .map(|r| r.tick)
            .collect::<Vec<_>>(),
        vec![0, 48, 96]
    );
}
#[test]
fn fired_query_only_exposes_events_in_regions_controlled_by_the_evaluating_government() {
    let mut private_count = automatic(
        "private_count",
        json!({
            "type":"compare",
            "query":{"type":"fired","event":"sample.events:source"},
            "op":"eq",
            "value":0
        }),
        json!([variable("policy", 1)]),
    );
    private_count["region"] = json!("base:port");
    let mut source = automatic(
        "source",
        json!({"type":"always"}),
        json!([variable("applied", 1)]),
    );
    source["region"] = json!("base:vale");
    let mut e = Engine::new(basic(json!([source, private_count]))).unwrap();
    run(&mut e, 1);
    let d = diagnostics(&e, ":private_count");
    assert_eq!(d.fires, 0);
    assert_eq!(d.reason.as_deref(), Some("event count is not visible"));
    assert!(d.values.is_empty());
}
#[test]
fn delayed_self_chain_is_bounded_and_never_recurses_in_one_stage() {
    let mut event = automatic(
        "chain",
        json!({"type":"always"}),
        json!([variable("applied",1),{"type":"schedule","event":"sample.events:chain","hours":1}]),
    );
    event["max_fires"] = json!(3);
    let c = basic(json!([event]));
    let mut e = Engine::new(c.clone()).unwrap();
    run(&mut e, 49);
    assert_eq!(diagnostics(&e, ":chain").fires, 3);
    assert_eq!(
        e.rule_records().iter().map(|r| r.tick).collect::<Vec<_>>(),
        vec![0, 24, 48]
    );
    run(&mut e, 24);
    let saved: Value = serde_json::from_str(&e.save_json().unwrap()).unwrap();
    assert!(
        saved["state"]["rules"]["queue"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(e.rule_records().iter().any(|record| {
        record.event.ends_with(":chain")
            && record.outcome == "scheduled task discarded, firing limit reached"
            && record.tick == 72
    }));
    Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
}
#[test]
fn variable_overflow_rejects_the_effect_bundle_without_affecting_other_rules() {
    let c = edit(
        basic(json!([
            automatic(
                "overflow",
                json!({"type":"always"}),
                json!([variable("applied", 1), variable("policy", 1)])
            ),
            automatic(
                "valid",
                json!({"type":"always"}),
                json!([variable("applied", 2)])
            )
        ])),
        |v| v["extensions"]["rules"]["variables"]["sample.events:policy"] = json!(i64::MAX),
    );
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 1);
    assert_eq!(diagnostics(&e, ":overflow").fires, 0);
    assert_eq!(diagnostics(&e, ":valid").fires, 1);
    let saved: Value = serde_json::from_str(&e.save_json().unwrap()).unwrap();
    assert_eq!(
        saved["state"]["rules"]["variables"]["sample.events:applied"],
        2
    );
}
#[test]
fn successor_keeps_pending_identity_and_rejects_previous_generation() {
    let mut e = Engine::new(content()).unwrap();
    run(&mut e, 1);
    let item = view(&e).events.unwrap().pending[0].instance;
    let old = view(&e).government;
    run(&mut e, 22);
    e.step(&[], Some(Transition::Succeed(old))).unwrap();
    run(&mut e, 1);
    assert!(
        view(&e)
            .events
            .unwrap()
            .pending
            .iter()
            .any(|p| p.instance == item)
    );
    let stale = ChooseEvent {
        request: 1,
        government: old,
        instance: item,
        option: 1,
    };
    assert_eq!(
        e.step_event(HOME, stale).unwrap().decision,
        Decision::StaleGovernment
    );
    assert_eq!(choose(&mut e, item, 1).decision, Decision::Applied);
}
#[test]
fn no_economy_rules_can_modify_primary_stock_and_rules_absence_keeps_old_format() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let base = load_packs(&[root.join("base")]).unwrap();
    let mut plain = Engine::new(base.clone()).unwrap();
    run(&mut plain, 24);
    assert_eq!(
        Engine::inspect_json(&plain.save_json().unwrap())
            .unwrap()
            .unwrap()
            .format,
        2
    );
    let c = edit(
        base,
        |v| v["extensions"]["rules"] = json!({"events":[automatic("grain",json!({"type":"always"}),json!([{"type":"resource","region":"base:mill","resource":"base:grain","delta":3}]))],"variables":{},"narrative_limit":5,"narrative_gap_days":10}),
    );
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    assert_eq!(view(&e).regions[0].industry.as_ref().unwrap().stock, 104);
    assert_eq!(
        Engine::inspect_json(&e.save_json().unwrap())
            .unwrap()
            .unwrap()
            .format,
        7
    );
}

#[test]
fn explicit_validity_closes_a_pending_item_when_its_root_condition_clears() {
    let c = edit(content(), |v| {
        v["extensions"]["rules"]["events"][1]["valid_while"] =
            json!({"type":"compare","query":{"type":"day"},"op":"lt","value":2})
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 1);
    let pending = view(&e).events.unwrap().pending[0].instance;
    run(&mut e, 24);
    assert!(
        view(&e)
            .events
            .unwrap()
            .pending
            .iter()
            .all(|p| p.instance != pending)
    );
    assert!(
        e.rule_records()
            .iter()
            .any(|r| r.instance == Some(pending) && r.outcome == "conditions not met")
    );
}

#[test]
fn political_rule_transfers_are_capped_proportional_and_audited() {
    let c = edit(content(), |v| {
        let x = &mut v["extensions"];
        x["adults"]["base:port"] = json!(1000);
        x["adults"]["base:vale"] = json!(1000);
        x["politics"] = json!({
            "interest_groups":[{"id":"sample.politics:industrial_council","country":"base:alder","name":"Industrial Council","ordinary_laws":[],"core_laws":["local_governance"],"organization":44}],
            "parties":[
                {"id":"sample.politics:alder_reform","country":"base:alder","name":"Reform"},
                {"id":"sample.politics:alder_union","country":"base:alder","name":"Union"},
                {"id":"sample.politics:birch_civic","country":"base:birch","name":"Civic"},
                {"id":"sample.politics:cedar_civic","country":"base:cedar","name":"Civic"}
            ],
            "laws":[
                {"group":"economic_management","title":"Economic management","levels":["Normal","Directed","War economy"],"initial_level":0},
                {"group":"recruitment","title":"Recruitment","levels":["Volunteer","Limited","Mass"],"initial_level":0},
                {"group":"domestic_supply","title":"Domestic supply","levels":["Market","Priority","Rationing"],"initial_level":0},
                {"group":"local_governance","title":"Local governance","levels":["Local","Central","Emergency"],"initial_level":0,"renewal_window_days":7},
                {"group":"trade_management","title":"Trade management","levels":["Open","Licensed","Controlled"],"initial_level":0}
            ],
            "regions":[
                {"region":"base:mill","shares":{"sample.politics:alder_reform":620000,"sample.politics:alder_union":280000},"unaffiliated":100000},
                {"region":"base:port","shares":{"sample.politics:birch_civic":700000},"unaffiliated":300000},
                {"region":"base:vale","shares":{"sample.politics:cedar_civic":700000},"unaffiliated":300000}
            ]
        });
        v["extensions"]["rules"]["events"].as_array_mut().unwrap().push(json!({
            "id":"sample.events:renew_law","root":"sample.events:renew_law","title":"Renew local law",
            "region":"base:mill","hook":"day_start","kind":"automatic","days":[2,2],"every_days":1,
            "cooldown_days":1,"max_fires":1,"priority":1,"lifetime_days":1,
            "when":{"type":"always"},"effects":[{"type":"renew_law","group":"local_governance","duration_days":2}],"options":[]
        }));
        let effects = v["extensions"]["rules"]["events"][0]["effects"]
            .as_array_mut()
            .unwrap();
        effects.extend([
            json!({"type":"law","group":"local_governance","level":2,"duration_days":2}),
            json!({"type":"support_transfer","region":"base:mill","from":"sample.politics:alder_reform","to":"sample.politics:alder_union","amount":400,"source":"policy"}),
            json!({"type":"support_transfer","region":"base:mill","from":"sample.politics:alder_reform","to":null,"amount":400,"source":"policy"}),
            json!({"type":"support_transfer","region":"base:mill","from":"sample.politics:alder_reform","to":"sample.politics:alder_union","amount":400,"source":"policy"})
        ]);
    });
    let mut e = Engine::new(c.clone()).unwrap();
    e.step(&[], None).unwrap();
    let support = e
        .view(HOME)
        .unwrap()
        .regions
        .iter()
        .find(|r| r.name == "base:mill")
        .unwrap()
        .political_support
        .clone()
        .unwrap();
    assert_eq!(support.shares["sample.politics:alder_reform"], 619_500);
    assert_eq!(support.shares["sample.politics:alder_union"], 280_333);
    assert_eq!(support.unaffiliated, 100_167);
    assert_eq!(
        e.support_log().iter().map(|r| r.transferred).sum::<u32>(),
        500
    );
    assert_eq!(
        e.support_log().iter().map(|r| r.requested).sum::<u32>(),
        1200
    );
    let initial_law = e
        .view(HOME)
        .unwrap()
        .authority
        .laws
        .iter()
        .find(|l| l.group == game_content::LawGroup::LocalGovernance)
        .unwrap()
        .clone();
    assert_eq!((initial_law.level, initial_law.expires_day), (0, None));
    e.step(&[], None).unwrap();
    let active_law = e
        .view(HOME)
        .unwrap()
        .authority
        .laws
        .iter()
        .find(|l| l.group == game_content::LawGroup::LocalGovernance)
        .unwrap()
        .clone();
    assert_eq!((active_law.level, active_law.expires_day), (2, Some(3)));
    let interests = e.view(HOME).unwrap().authority.interest_groups;
    assert_eq!(
        interests
            .iter()
            .find(|g| g.id == "sample.politics:industrial_council")
            .unwrap()
            .grievance,
        15
    );
    for _ in 0..24 {
        e.step(&[], None).unwrap();
    }
    let renewed = e
        .view(HOME)
        .unwrap()
        .authority
        .laws
        .iter()
        .find(|l| l.group == game_content::LawGroup::LocalGovernance)
        .unwrap()
        .clone();
    assert_eq!((renewed.level, renewed.expires_day), (2, Some(5)));
    for _ in 0..71 {
        e.step(&[], None).unwrap();
    }
    let expired_law = e
        .view(HOME)
        .unwrap()
        .authority
        .laws
        .iter()
        .find(|l| l.group == game_content::LawGroup::LocalGovernance)
        .unwrap()
        .clone();
    assert_eq!((expired_law.level, expired_law.expires_day), (0, None));
    let saved = e.save_json().unwrap();
    let restored = Engine::restore_json(c, &saved).unwrap();
    assert_eq!(restored.support_log(), e.support_log());
    assert_eq!(restored.view(HOME).unwrap(), e.view(HOME).unwrap());
}

fn relief() -> Validated {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    load_packs(
        &[
            "sample.joint",
            "sample.joint/population.toml",
            "sample.diplomacy",
            "sample.balance",
            "sample.foundry",
            "sample.relief",
        ]
        .map(|k| p.join(k)),
    )
    .unwrap()
}

#[test]
fn regional_policy_branches_replay_once_with_cap_and_expiration() {
    let c = relief();
    let mut opening = Engine::new(c.clone()).unwrap();
    run(&mut opening, 24);
    let save = opening.save_json().unwrap();
    assert_eq!(Engine::inspect_json(&save).unwrap().unwrap().format, 16);
    let east = opening.view(SeatId(1)).unwrap().events.unwrap();
    assert!(east.pending.is_empty() && east.recent.is_empty());
    assert_eq!(east.region_state["sample.relief:route"].len(), 1);
    assert!(east.region_state["sample.relief:route"].contains_key("demo:east"));
    let item = &view(&opening).events.unwrap().pending[0];
    assert_eq!(item.options[0].effects.len(), 4);
    let src = item.options[0].source.as_ref().unwrap();
    assert_eq!(
        src.paths[3],
        ["sample.relief:extra_shift", "sample.relief:review"]
    );
    assert_eq!(src.file.as_deref(), Some("sample.relief/events.json"));
    for option in [0, 1] {
        let mut direct = opening.clone();
        let mut restored = Engine::restore_json(c.clone(), &save).unwrap();
        let cmd = ChooseEvent {
            request: 1,
            government: view(&opening).government,
            instance: item.instance,
            option,
        };
        let receipt = direct.step_event(HOME, cmd).unwrap();
        assert_eq!(receipt.decision, Decision::Applied);
        assert_eq!(restored.step_event(HOME, cmd).unwrap(), receipt);
        let before = view(&opening).authority.available;
        assert_eq!(
            view(&direct).authority.available,
            before - if option == 0 { 40 } else { 0 }
        );
        let v = view(&direct).events.unwrap();
        assert_eq!(v.recent[0].source, item.options[option as usize].source);
        assert_eq!(v.production.len(), usize::from(option == 0));
        assert!(
            direct
                .view(SeatId(1))
                .unwrap()
                .events
                .unwrap()
                .production
                .is_empty()
        );
        for tick in [25, 48, 71, 72, 96] {
            while direct.next_tick() < tick {
                direct.step(&[], None).unwrap();
                restored.step_batch(&[], Execution::Parallel).unwrap();
            }
            let snapshot = direct.save_json().unwrap();
            assert!(snapshot == restored.save_json().unwrap());
            restored = Engine::restore_json(c.clone(), &snapshot).unwrap();
            assert_eq!(restored.step_event(HOME, cmd).unwrap(), receipt);
            assert_eq!(
                restored
                    .step_event(
                        HOME,
                        ChooseEvent {
                            option: 1 - option,
                            ..cmd
                        }
                    )
                    .unwrap()
                    .decision,
                Decision::Conflict
            );
            assert!(snapshot == restored.save_json().unwrap());
            let v = view(&restored);
            let rules = v.events.unwrap();
            assert_eq!(
                rules.region_state["sample.relief:route"]["demo:west"],
                i64::from(option) + 1
            );
            assert_eq!(
                rules.region_state["sample.relief:reviews"]["demo:west"],
                i64::from(tick >= 72)
            );
            assert_eq!(rules.production.is_empty(), option == 1 || tick >= 72);
            let flow = &v.regions[3].daily.as_ref().unwrap().flows["demo:food"];
            if option == 0 && (48..=72).contains(&tick) {
                let t = flow.rule_output.as_ref().unwrap();
                assert_eq!(t.sources, [(item.instance, 1)]);
                assert_eq!(
                    (t.raw, t.event_bp, t.uncapped, t.event_cap, flow.produced),
                    (6, 10000, 12, Some(10), 10)
                );
            } else {
                assert_eq!(flow.produced, 6);
                assert!(flow.rule_output.is_none());
            }
        }
        assert_eq!(diagnostics(&direct, ":inspection").fires, 1);
        let review = direct.rule_records().last().unwrap();
        assert_eq!(review.tick, 71);
        assert_eq!(review.values[1].value, if option == 0 { 10 } else { 6 });
    }
}

#[test]
fn named_groups_are_atomic_across_state_control_and_model_accounts() {
    for failure in [
        json!({"type":"add_state","key":"sample.relief:route","region":"demo:east","delta":1}),
        json!({"type":"add_state","key":"sample.relief:route","region":"demo:west","delta":i64::MAX}),
        json!({"type":"cash","region":"demo:west","delta":-10001}),
    ] {
        let c = edit(relief(), |v| {
            let b = &mut v["extensions"]["rules"];
            b["library"]["effects"]["sample.relief:bad"] = json!([
                {"type":"set_state","key":"sample.relief:route","region":"demo:west","value":1},
                {"type":"resource","region":"demo:west","resource":"ns:kit","delta":5},
                failure
            ]);
            let mut event = b["events"][0].clone();
            event["id"] = json!("sample.relief:failure");
            event["scheduled_only"] = json!(false);
            event["when"] = json!({"type":"always"});
            event["hook"] = json!("day_start");
            event["effects"] = json!([{"type":"invoke","key":"sample.relief:bad"}]);
            b["events"] = json!([event, b["events"][0]]);
        });
        let mut e = Engine::new(c).unwrap();
        let kits = e.audit().resources["ns:kit"];
        run(&mut e, 1);
        assert_eq!(e.audit().resources["ns:kit"], kits);
        assert_eq!(
            view(&e).events.unwrap().region_state["sample.relief:route"]["demo:west"],
            0
        );
        assert!(e.rule_records()[0].outcome.starts_with("rejected"));
    }
}

#[test]
fn named_equipment_and_stock_grants_reconcile_with_military_accounts() {
    let c = edit(relief(), |v| {
        let effects =
            &mut v["extensions"]["rules"]["library"]["effects"]["sample.relief:extra_shift"];
        for resource in ["ns:kit", "demo:food"] {
            effects.as_array_mut().unwrap().push(
                json!({"type":"resource","region":"demo:west","resource":resource,"delta":5}),
            );
        }
    });
    let mut e = Engine::new(c.clone()).unwrap();
    run(&mut e, 1);
    let before = e.audit();
    assert_eq!(choose(&mut e, 1, 0).decision, Decision::Applied);
    for key in ["ns:kit", "demo:food"] {
        assert_eq!(e.audit().resources[key], before.resources[key] + 5);
    }
    let mut restored = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    run(&mut restored, 48);
}
