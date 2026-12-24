use game_content::{Validated, load_packs};
use game_sim::{Execution, hourly::*};
use serde_json::{Value, json};
use std::path::Path;

const HOME: SeatId = SeatId(0);
const PORT: SeatId = SeatId(1);
const BUYER: SeatId = SeatId(2);
const FOOD: &str = "sample.factory:food";
const TOOLS: &str = "sample.factory:equipment";
const FUEL: &str = "sample.factory:fuel";
const A: &str = "sample.freight:a_food";
const B: &str = "sample.freight:b_tools";
const IN: &str = "sample.freight:rail_in";
const OUT: &str = "sample.freight:sea_out";
const HUB: &str = "base:port";
const VALE: &str = "base:vale";
fn sample() -> Validated {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    load_packs(&[
        root.join("sample.freight"),
        root.join("base"),
        root.join("sample.factory"),
    ])
    .unwrap()
}
fn edit(f: impl FnOnce(&mut Value)) -> Validated {
    let mut v = serde_json::to_value(sample()).unwrap();
    f(&mut v);
    serde_json::from_value(v).unwrap()
}
fn isolated(f: impl FnOnce(&mut Value)) -> Validated {
    edit(|v| {
        v["extensions"]["economy"]["lines"] = json!([]);
        v["extensions"]["economy"]["sites"] = json!({});
        v["extensions"]["economy"]["payments"] = json!([]);
        v["extensions"]["economy"]["budgets"]["base:alder"]["research_days"] = json!(0);
        for c in v["scenario"]["cells"].as_array_mut().unwrap() {
            c["base_output"] = json!(0);
            c["daily_need"] = json!(0);
        }
        f(v);
    })
}
fn run(e: &mut Engine, count: usize) {
    for _ in 0..count {
        e.step(&[], None).unwrap();
    }
}
fn orders(e: &Engine) -> Vec<OrderView> {
    e.view(HOME).unwrap().orders
}
fn amount(order: &OrderView, loc: &str) -> u64 {
    order
        .batches
        .iter()
        .filter(|b| b.location == loc)
        .map(|b| b.quantity)
        .sum()
}
fn stock(e: &Engine, seat: SeatId, id: &str, res: &str) -> u64 {
    e.view(seat)
        .unwrap()
        .regions
        .iter()
        .find(|r| r.name == id)
        .unwrap()
        .industry
        .as_ref()
        .unwrap()
        .other_stocks
        .get(res)
        .copied()
        .unwrap_or(0)
}
fn global(e: &Engine) -> (u128, u128, u128) {
    let a = e.audit();
    (
        a.free_cash + a.escrow,
        a.resources[FOOD] + a.cargo[FOOD],
        a.resources[TOOLS] + a.cargo[TOOLS],
    )
}

#[test]
fn v08_mixed_port_only_next_leg_costs_and_partial_settlement() {
    let mut e = Engine::new(isolated(|_| {})).unwrap();
    let before = global(&e);
    run(&mut e, 24);
    assert_eq!(global(&e), before);
    assert_eq!(e.audit().escrow, 36);
    assert_eq!(e.view(BUYER).unwrap().authority.available, 24);
    assert_eq!(e.view(BUYER).unwrap().fiscal.unwrap().locked, 36);
    assert_eq!(orders(&e)[0].batches[0].eta, Some(71));
    assert_eq!(stock(&e, PORT, HUB, FUEL), 16);
    assert!(e.view(PORT).unwrap().orders.is_empty());
    run(&mut e, 23);
    assert_eq!(amount(&orders(&e)[0], IN), 8);
    run(&mut e, 1);
    let o = orders(&e);
    assert_eq!((amount(&o[0], OUT), amount(&o[1], OUT)), (6, 2));
    assert_eq!((amount(&o[0], HUB), amount(&o[1], HUB)), (2, 2));
    assert_eq!(stock(&e, PORT, HUB, FUEL), 6);
    assert_eq!(stock(&e, PORT, HUB, FOOD), 0);
    assert_eq!(stock(&e, BUYER, VALE, TOOLS), 0);
    assert_eq!(global(&e), before);
    run(&mut e, 24);
    assert_eq!(stock(&e, BUYER, VALE, FOOD), 6);
    assert_eq!(stock(&e, BUYER, VALE, TOOLS), 2);
    assert_eq!(e.audit().escrow, 14);
    assert_eq!(e.view(HOME).unwrap().authority.available, 147);
    assert_eq!(global(&e), before);
    run(&mut e, 24);
    assert_eq!(e.audit().escrow, 0);
    assert_eq!(e.view(HOME).unwrap().authority.available, 161);
    assert_eq!(global(&e), before);
    assert!(
        orders(&e)
            .iter()
            .all(|o| o.complete && o.batches.is_empty() && !o.overdue)
    );
}

#[test]
fn v08_distinct_sources_and_sinks_share_a_port_five_each() {
    let c = isolated(|v| {
        let s = &mut v["scenario"];
        for (name, n, who) in [
            ("test:source", 640, "base:alder"),
            ("test:sink", 641, "base:cedar"),
        ] {
            s["regions"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":name,"pick":n,"owner":who,"controller":who,"repair_bp":0}));
        }
        s["cells"].as_array_mut().unwrap().push(json!({"region":"test:source","resource":FOOD,"opening":8,"base_output":0,"daily_need":0}));
        let contract = s["contracts"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["id"] == B)
            .unwrap();
        contract["from"] = json!("test:source");
        contract["to"] = json!("test:sink");
        contract["quantity"] = json!(8);
        contract["resource"] = json!(FOOD);
        let edges = v["extensions"]["freight"]["edges"].as_array_mut().unwrap();
        let mut inbound = edges.iter().find(|e| e["id"] == IN).unwrap().clone();
        inbound["id"] = json!("test:inbound");
        inbound["from"] = json!("test:source");
        inbound["fuel_per_load"] = json!(0);
        let mut outbound = edges.iter().find(|e| e["id"] == OUT).unwrap().clone();
        outbound["id"] = json!("test:outbound");
        outbound["to"] = json!("test:sink");
        edges.extend([inbound, outbound]);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 48);
    let o = orders(&e);
    assert_eq!((amount(&o[0], OUT), amount(&o[1], "test:outbound")), (5, 5));
    assert_eq!((amount(&o[0], HUB), amount(&o[1], HUB)), (3, 3));
    run(&mut e, 24);
    assert_eq!(stock(&e, BUYER, VALE, FOOD), 5);
    assert_eq!(stock(&e, BUYER, "test:sink", FOOD), 5);
}

#[test]
fn v09_frozen_freight_keeps_escrow_and_resumes_exactly_once() {
    let c = isolated(|_| {});
    let mut e = Engine::new(c.clone()).unwrap();
    let initial = global(&e);
    run(&mut e, 48);
    e.rule_freight(A, Ruling::Freeze).unwrap();
    let data = e.save_json().unwrap();
    let info = Engine::inspect_json(&data).unwrap().unwrap();
    assert_eq!(info.format, 4);
    assert_eq!(info.routes.len(), 4);
    let mut reloaded = Engine::restore_json(c.clone(), &data).unwrap();
    for game in [&mut e, &mut reloaded] {
        run(game, 48);
        assert_eq!(orders(game)[0].escrow, 16);
        assert_eq!(orders(game)[0].accepted, 0);
        assert!(orders(game)[0].batches.iter().all(|b| b.detained));
        assert_eq!(stock(game, BUYER, VALE, FOOD), 0);
        assert!(game.rule_freight(A, Ruling::Cancel).is_err());
        game.rule_freight(A, Ruling::Resume).unwrap();
        run(game, 1);
        assert_eq!(orders(game)[0].accepted, 6);
        assert_eq!(orders(game)[0].escrow, 4);
        run(game, 47);
        assert_eq!(global(game), initial);
        assert_eq!(orders(game)[0].accepted, 8);
        assert_eq!(orders(game)[0].settled, 16);
        assert_eq!(game.audit().escrow, 0);
    }
    assert_eq!(e.save_json().unwrap(), reloaded.save_json().unwrap());
}

#[test]
fn v09_split_detains_instead_of_gifting_inventory_or_destroying_it() {
    let c = isolated(|v| {
        v["scenario"]["regions"].as_array_mut().unwrap().push(json!({"id":"test:capital","pick":565,"owner":"base:cedar","controller":"base:cedar","repair_bp":0}));
    });
    let mut e = Engine::new(c.clone()).unwrap();
    let before = global(&e);
    run(&mut e, 47);
    let buyer = e.view(BUYER).unwrap().government;
    e.step(
        &[],
        Some(Transition::Split {
            from: buyer,
            region: RegionId(2),
        }),
    )
    .unwrap();
    let mut e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    run(&mut e, 24);
    let o = orders(&e);
    assert_eq!(o[0].recipient, buyer);
    assert_eq!(o[0].accepted, 0);
    assert!(
        o[0].batches
            .iter()
            .any(|b| b.detained && b.location == VALE)
    );
    assert_eq!(e.audit().escrow, 36);
    let other = e.view(BUYER).unwrap().authority.choices[1];
    e.choose_side(BUYER, other).unwrap();
    assert!(e.view(BUYER).unwrap().orders.is_empty());
    assert_eq!(stock(&e, BUYER, VALE, FOOD), 0);
    e.rule_freight(A, Ruling::Confiscate).unwrap();
    run(&mut e, 1);
    assert_eq!(stock(&e, BUYER, VALE, FOOD), 6);
    assert_eq!((orders(&e)[0].seized, orders(&e)[0].lost), (6, 0));
    assert_eq!(orders(&e)[0].escrow, 4);
    assert_eq!(global(&e), before);
    e.rule_freight(A, Ruling::Confiscate).unwrap();
    run(&mut e, 1);
    assert_eq!(global(&e), before);
}

#[test]
fn closure_pause_and_alternate_routes_preserve_freight() {
    let mut e = Engine::new(isolated(|_| {})).unwrap();
    run(&mut e, 24);
    e.set_route_closed(OUT, true).unwrap();
    run(&mut e, 24);
    assert_eq!(amount(&orders(&e)[0], HUB), 8);
    assert_eq!(stock(&e, PORT, HUB, FUEL), 16);
    assert_eq!(orders(&e)[0].reason.as_deref(), Some("route"));
    e.set_route_closed(OUT, false).unwrap();
    run(&mut e, 24);
    assert_eq!(amount(&orders(&e)[0], OUT), 6);
    let c = isolated(|v| {
        let edges = v["extensions"]["freight"]["edges"].as_array_mut().unwrap();
        let mut alternate = edges.iter().find(|e| e["id"] == OUT).unwrap().clone();
        alternate["hours"] = json!(26);
        alternate["id"] = json!("test:alternate");
        edges.push(alternate);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    e.set_route_closed(OUT, true).unwrap();
    run(&mut e, 24);
    assert_eq!(amount(&orders(&e)[0], "test:alternate"), 6);
    assert_eq!(
        orders(&e)[0]
            .batches
            .iter()
            .find(|b| b.arrival.is_some())
            .unwrap()
            .arrival,
        Some(73)
    );
}

#[test]
fn no_dispatch_when_fuel_cash_or_time_is_insufficient() {
    for mode in ["fuel", "cash", "deadline"] {
        let c = isolated(|v| match mode {
            "fuel" => v["extensions"]["freight"]["edges"][0]["fuel_per_load"] = json!(30),
            "cash" => v["extensions"]["funds"]["base:cedar"] = json!(1),
            _ => {
                for c in v["scenario"]["contracts"].as_array_mut().unwrap() {
                    c["due_day"] = json!(2);
                }
            }
        });
        let mut e = Engine::new(c).unwrap();
        let before = e.audit();
        run(&mut e, 24);
        assert_eq!(before, e.audit(), "{mode}");
        assert!(orders(&e).iter().all(|o| o.sent == 0));
        if mode == "deadline" {
            e.rule_freight(A, Ruling::ApproveLate).unwrap();
            run(&mut e, 72);
            let a = &orders(&e)[0];
            assert_eq!((a.accepted, a.late), (8, 8));
        }
    }
}

#[test]
fn fleet_is_occupied_across_midnight_and_unloading_queues() {
    let c = isolated(|v| {
        v["extensions"]["freight"]["edges"][0]["hours"] = json!(36);
        v["extensions"]["freight"]["fleets"]["sample.freight:rail"] = json!(8);
        v["extensions"]["freight"]["ports"][HUB]["unloading"] = json!(3);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 24);
    let first = orders(&e);
    assert_eq!(
        first
            .iter()
            .flat_map(|o| &o.batches)
            .map(|b| b.load)
            .sum::<u64>(),
        8
    );
    run(&mut e, 24);
    assert_eq!(
        orders(&e).iter().map(|o| o.sent).sum::<u64>(),
        first.iter().map(|o| o.sent).sum::<u64>()
    );
    run(&mut e, 12);
    assert_eq!(
        orders(&e)
            .iter()
            .flat_map(|o| &o.batches)
            .filter(|b| b.location == HUB)
            .map(|b| b.load)
            .sum::<u64>(),
        3
    );
    assert!(
        orders(&e)
            .iter()
            .flat_map(|o| &o.batches)
            .any(|b| b.location.starts_with("dock/"))
    );
    run(&mut e, 12);
    let sent_load = orders(&e)
        .iter()
        .map(|o| o.sent * if o.resource == TOOLS { 2 } else { 1 })
        .sum::<u64>();
    assert_eq!(
        sent_load, 11,
        "only 3 units of rail capacity are released until the dock finishes unloading"
    );
}

#[test]
fn snapshots_match_hourly_and_reject_invalid_networks() {
    let c = sample();
    let mut serial = Engine::new(c.clone()).unwrap();
    let mut parallel = Engine::new(c.clone()).unwrap();
    for hour in 1..=192 {
        serial.step(&[], None).unwrap();
        parallel.step_with(&[], None, Execution::Parallel).unwrap();
        if [24, 46, 47, 48, 71, 72, 95, 96].contains(&hour) {
            parallel = Engine::restore_json(c.clone(), &parallel.save_json().unwrap()).unwrap();
        }
        assert_eq!(
            serial.state_digest().unwrap(),
            parallel.state_digest().unwrap(),
            "hour {hour}"
        );
    }
    for field in ["hours", "capacity"] {
        assert!(
            Engine::new(edit(
                |v| v["extensions"]["freight"]["edges"][0][field] = json!(0)
            ))
            .is_err()
        );
    }
    assert!(
        Engine::new(edit(
            |v| v["extensions"]["freight"]["edges"][0]["permits"] = json!(["base:cedar"])
        ))
        .is_err()
    );
    assert!(
        Engine::new(edit(
            |v| v["extensions"]["freight"]["ports"][HUB]["loading"] = json!(1)
        ))
        .is_err()
    );
}

#[test]
fn cancellation_refunds_once_and_returns_over_real_edges() {
    let c = isolated(|_| {});
    let mut e = Engine::new(c.clone()).unwrap();
    let baseline = global(&e);
    run(&mut e, 24);
    e.rule_freight(A, Ruling::Cancel).unwrap();
    run(&mut e, 1);
    assert_eq!(orders(&e)[0].escrow, 0);
    assert_eq!(orders(&e)[0].returned, 0);
    assert_eq!(stock(&e, HOME, "base:mill", FOOD), 4);
    assert_eq!(e.view(BUYER).unwrap().authority.available, 40);
    assert!(e.rule_freight(A, Ruling::Cancel).is_err());
    run(&mut e, 23);
    assert_eq!(amount(&orders(&e)[0], "sample.freight:return_rail"), 6);
    assert_eq!(amount(&orders(&e)[0], HUB), 2);
    let mut e = Engine::restore_json(c, &e.save_json().unwrap()).unwrap();
    run(&mut e, 24);
    assert_eq!(orders(&e)[0].returned, 6);
    assert_eq!(stock(&e, HOME, "base:mill", FOOD), 10);
    run(&mut e, 24);
    assert_eq!(orders(&e)[0].returned, 8);
    assert_eq!(stock(&e, HOME, "base:mill", FOOD), 12);
    assert_eq!(global(&e), baseline);
}

#[test]
fn actual_loss_refunds_without_recreating_goods_or_paying_twice() {
    let mut e = Engine::new(isolated(|_| {})).unwrap();
    let before = global(&e);
    run(&mut e, 72);
    e.rule_freight(A, Ruling::Destroy).unwrap();
    run(&mut e, 1);
    let first = orders(&e)[0].clone();
    assert_eq!(
        (first.accepted, first.lost, first.escrow, first.settled),
        (6, 2, 0, 12)
    );
    assert_eq!(global(&e), (before.0, before.1 - 2, before.2));
    e.rule_freight(A, Ruling::Destroy).unwrap();
    run(&mut e, 1);
    assert_eq!(first, orders(&e)[0]);
}

#[test]
fn succession_before_receipt_updates_owner_and_leaves_escrow_intact() {
    let mut e = Engine::new(isolated(|_| {})).unwrap();
    let seller = e.view(HOME).unwrap().government;
    run(&mut e, 23);
    e.step(&[], Some(Transition::Succeed(seller))).unwrap();
    run(&mut e, 1);
    assert_ne!(orders(&e)[0].owner, seller);
    assert_eq!(orders(&e)[0].escrow, 16);
    run(&mut e, 71);
    assert_eq!(e.view(HOME).unwrap().authority.available, 161);
    assert_eq!(e.audit().escrow, 0);
}

#[test]
fn failed_receipt_rolls_back_docks_money_and_released_fleet() {
    let c = isolated(|v| {
        v["scenario"]["cells"].as_array_mut().unwrap().push(json!({"region":VALE,"resource":FOOD,"opening":u64::MAX,"base_output":0,"daily_need":0}));
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 71);
    let json = e.save_json().unwrap();
    assert!(e.step(&[], None).is_err());
    assert_eq!(e.save_json().unwrap(), json);
    assert_eq!(e.audit().escrow, 36);
    e.rule_freight(A, Ruling::Freeze).unwrap();
    run(&mut e, 1);
    assert_eq!(orders(&e)[0].accepted, 0);
    assert_eq!(orders(&e)[1].accepted, 2);
}

#[test]
fn loading_quota_is_independent_from_unloading_and_priority_is_stable() {
    for reverse in [false, true] {
        let c = isolated(|v| {
            if reverse {
                v["extensions"]["freight"]["edges"]
                    .as_array_mut()
                    .unwrap()
                    .reverse();
                v["scenario"]["contracts"].as_array_mut().unwrap().reverse();
            }
            let contracts = v["scenario"]["contracts"].as_array_mut().unwrap();
            contracts.iter_mut().find(|c| c["id"] == B).unwrap()["priority"] = json!(7);
        });
        let mut e = Engine::new(c).unwrap();
        run(&mut e, 48);
        let o = orders(&e);
        assert_eq!((amount(&o[0], OUT), amount(&o[1], OUT)), (2, 4));
        let other = e.view(PORT).unwrap().regions[1].daily.clone().unwrap();
        assert_eq!(
            (other.flows[FUEL].closing, other.flows[FUEL].transport_fuel),
            (6, 10)
        );
    }
}

#[test]
fn ties_use_edge_id_closed_intervals_and_live_residual_capacity() {
    let c = isolated(|v| {
        let edges = v["extensions"]["freight"]["edges"].as_array_mut().unwrap();
        let mut alternative = edges.iter().find(|e| e["id"] == OUT).unwrap().clone();
        alternative["id"] = json!("sample.freight:aaa");
        alternative["capacity"] = json!(4);
        edges.push(alternative);
    });
    let mut e = Engine::new(c).unwrap();
    run(&mut e, 48);
    let list = orders(&e);
    assert_eq!(
        list.iter()
            .map(|o| amount(o, "sample.freight:aaa"))
            .sum::<u64>(),
        3
    );
    assert_eq!(
        list.iter()
            .flat_map(|o| &o.batches)
            .filter(|b| b.arrival.is_some())
            .map(|b| b.load)
            .sum::<u64>(),
        10
    );
    assert!(list.iter().map(|o| amount(o, OUT)).sum::<u64>() > 0);
    let mut e = Engine::new(isolated(|v| {
        let edges = v["extensions"]["freight"]["edges"].as_array_mut().unwrap();
        edges.iter_mut().find(|e| e["id"] == OUT).unwrap()["closed"] = json!([[47, 71]]);
    }))
    .unwrap();
    // The projected closure makes the route infeasible at day 1.
    run(&mut e, 24);
    assert!(orders(&e).iter().all(|o| o.sent == 0));
    run(&mut e, 72);
    assert!(orders(&e).iter().any(|o| o.accepted > 0));
}

#[test]
fn no_reverse_route_preserves_returns_and_disputed_freight_cannot_be_discarded() {
    let c = isolated(|v| {
        v["extensions"]["freight"]["edges"]
            .as_array_mut()
            .unwrap()
            .retain(|e| !e["id"].as_str().unwrap().contains("return"));
        v["scenario"]["regions"].as_array_mut().unwrap().push(json!({"id":"test:other","pick":919,"owner":"base:birch","controller":"base:birch","repair_bp":0}));
    });
    let mut e = Engine::new(c).unwrap();
    let totals = global(&e);
    run(&mut e, 24);
    e.rule_freight(A, Ruling::Cancel).unwrap();
    run(&mut e, 24);
    assert_eq!(amount(&orders(&e)[0], HUB), 8);
    assert_eq!(orders(&e)[0].returned, 0);
    assert_eq!(orders(&e)[0].escrow, 0);
    assert_eq!(global(&e), totals);
    run(&mut e, 23);
    let from = e.view(PORT).unwrap().government;
    e.step(
        &[],
        Some(Transition::Split {
            from,
            region: RegionId(1),
        }),
    )
    .unwrap();
    run(&mut e, 1);
    assert!(e.rule_freight(A, Ruling::Destroy).is_err());
    e.rule_freight(A, Ruling::Confiscate).unwrap();
    run(&mut e, 1);
    assert_eq!(global(&e), totals);
}

#[test]
fn partial_escrow_dispatch_never_spends_one_payment_twice() {
    let mut e = Engine::new(isolated(|v| {
        v["extensions"]["funds"]["base:cedar"] = json!(10)
    }))
    .unwrap();
    run(&mut e, 24);
    let o = orders(&e);
    assert_eq!(o.iter().map(|o| o.escrow).sum::<u64>(), 9);
    assert_eq!((o[0].sent, o[1].sent), (2, 1));
    assert_eq!(e.view(BUYER).unwrap().authority.available, 1);
    run(&mut e, 72);
    assert_eq!(e.view(HOME).unwrap().authority.available, 134);
    assert_eq!(orders(&e).iter().map(|o| o.sent).sum::<u64>(), 3);
    assert_eq!(e.audit().escrow, 0);
}

#[test]
fn equal_input_with_restored_pending_closure_and_ruling_matches_all_workers() {
    let c = isolated(|_| {});
    let mut e = Engine::new(c.clone()).unwrap();
    run(&mut e, 24);
    e.rule_freight(A, Ruling::Freeze).unwrap();
    e.set_route_closed(OUT, true).unwrap();
    let save = e.save_json().unwrap();
    let mut checkpoints = Vec::new();
    for _ in 24..120 {
        if e.view(HOME).unwrap().next_tick == 72 {
            e.rule_freight(A, Ruling::Resume).unwrap();
            e.set_route_closed(OUT, false).unwrap();
        }
        e.step(&[], None).unwrap();
        checkpoints.push(e.state_digest().unwrap());
    }
    for workers in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap();
        let mut e = Engine::restore_json(c.clone(), &save).unwrap();
        for hash in &checkpoints {
            if e.view(HOME).unwrap().next_tick == 72 {
                e.rule_freight(A, Ruling::Resume).unwrap();
                e.set_route_closed(OUT, false).unwrap();
            }
            pool.install(|| e.step_with(&[], None, Execution::Parallel))
                .unwrap();
            assert_eq!(&e.state_digest().unwrap(), hash);
        }
    }
}
