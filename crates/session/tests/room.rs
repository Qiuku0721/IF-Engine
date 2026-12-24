use game_content::{
    Validated, diplomacy::DiplomacyBook, joint::JointPack, load_packs, map::Source,
};
use game_session::room::*;
use game_sim::{
    Execution,
    hourly::{
        diplomacy::{Clause, Terms},
        *,
    },
};
use std::{path::PathBuf, sync::OnceLock};

fn pack(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(p)
}
fn content() -> Validated {
    static DATA: OnceLock<Validated> = OnceLock::new();
    DATA.get_or_init(|| {
        Source::load(&pack("sample.joint/map.json"))
            .unwrap()
            .compile(&pack("sample.joint"), "1939-09-01", 4)
            .unwrap()
            .with_joint(JointPack::load(&pack("sample.joint/joint.json")).unwrap())
            .unwrap()
            .with_diplomacy(DiplomacyBook::load(&pack("sample.diplomacy/rules.json")).unwrap())
            .unwrap()
            .opening
    })
    .clone()
}
fn settings() -> Settings {
    Settings {
        caretaker: true,
        grace_ms: 500,
        shared_clock: false,
    }
}
fn init(c: Validated, s: Settings, save: Option<&str>) -> Room {
    let countries = &c.scenario().countries;
    let invites = vec![
        (countries[0].clone(), proof("first")),
        (countries[1].clone(), proof("second")),
    ];
    Room::new(c, invites, s, "boot".into(), save).unwrap()
}
fn join(r: &mut Room, id: u64, i: usize, now: u64) {
    let name = r.lobby(now)["seats"][i]["country"]
        .as_str()
        .unwrap()
        .to_string();
    r.join(
        id,
        &name,
        ["first", "second"][i],
        &r.manifest().clone(),
        now,
    )
    .unwrap()
}
fn cmd(r: &mut Room, id: u64, c: Command) -> Option<Ticket> {
    r.command(id, r.version(), c, 0).unwrap()
}
fn start(r: &mut Room) {
    join(r, 1, 0, 0);
    join(r, 2, 1, 0);
    cmd(r, 1, Command::Ready(true));
    cmd(r, 2, Command::Ready(true));
    cmd(r, 1, Command::Start);
}
fn game() -> Room {
    let mut r = init(content(), settings(), None);
    start(&mut r);
    r
}
fn view(r: &Room, id: u64) -> Records {
    r.frame(id, 0, &mut Cache::default(), None).unwrap().changed
}
fn gov(slot: u32) -> GovernmentId {
    GovernmentId {
        slot,
        generation: 1,
    }
}
fn submit(tick: u64, intent: Intent) -> Command {
    Command::Submit {
        tick,
        intent: Box::new(intent),
    }
}
fn repair(slot: u32, request: u64, bp: u16) -> Intent {
    Intent::Repair(SetRepair {
        government: gov(slot),
        request,
        region: RegionId(if slot == 0 { 3 } else { 0 }),
        value_bp: bp,
    })
}
fn control() -> Intent {
    Intent::Control(SetControl {
        government: gov(0),
        request: 1,
        order: serde_json::from_slice(&std::fs::read(pack("sample.ai/national.json")).unwrap())
            .unwrap(),
    })
}
fn restore(r: &Room) -> Room {
    Room::restore(content(), "next".into(), &r.checkpoint().unwrap()).unwrap()
}

#[test]
fn mismatches_do_not_claim_seats() {
    let mut r = init(content(), settings(), None);
    let m = r.manifest().clone();
    for k in ["protocol", "game", "rules", "API", "digest"] {
        let mut bad = m.clone();
        match k {
            "protocol" => bad.protocol += 1,
            "game" => bad.game.clear(),
            "rules" => bad.rules.clear(),
            "API" => bad.api += 1,
            _ => bad.digest.clear(),
        }
        assert!(
            r.join(1, "demo:a", "first", &bad, 0)
                .unwrap_err()
                .contains(k)
        );
    }
    join(&mut r, 1, 0, 0);
}
#[test]
fn lock_file_api_version_order_and_missing_differences() {
    let c = load_packs(&[pack("base"), pack("sample.harvest"), pack("sample.cabinet")]).unwrap();
    let m = Manifest::new(&c);
    for k in ["file", "order", "missing", "version"] {
        let mut bad = m.clone();
        match k {
            "file" => bad.packs[0].files.values_mut().next().unwrap().clear(),
            "order" => bad.packs.swap(0, 1),
            "missing" => {
                bad.packs.pop();
            }
            _ => bad.packs[0].api_version += 1,
        }
        assert!(m.check(&bad).unwrap_err().contains(k));
    }
}
#[test]
fn lobby_permissions_and_stale_controls() {
    let mut r = init(content(), settings(), None);
    assert!(r.command(1, r.version(), Command::Step, 0).is_err());
    join(&mut r, 1, 0, 0);
    cmd(&mut r, 1, Command::Ready(true));
    assert!(r.command(1, r.version(), Command::Start, 0).is_err());
    join(&mut r, 2, 1, 0);
    cmd(&mut r, 2, Command::Ready(true));
    assert!(r.command(2, r.version(), Command::Start, 0).is_err());
    cmd(&mut r, 1, Command::Start);
    for c in [Command::Step, Command::Speed(4)] {
        assert!(r.command(2, r.version(), c, 0).is_err())
    }
    let v = r.version();
    cmd(&mut r, 1, Command::Step);
    assert!(r.command(1, v, Command::Step, 0).is_err());
    assert_eq!(r.tick(), 1);
}
#[test]
fn duplicate_connections_wrong_invite_and_late_close() {
    let mut r = game();
    let m = r.manifest().clone();
    assert!(r.join(3, "demo:a", "first", &m, 0).is_err());
    assert!(r.join(1, "demo:b", "second", &m, 0).is_err());
    r.leave(1, 10);
    assert!(r.join(3, "demo:a", "second", &m, 80_000).is_err());
    join(&mut r, 3, 0, 80_001);
    r.leave(1, 80_002);
    assert!(r.frame(1, 80_003, &mut Cache::default(), None).is_err());
    assert_eq!(view(&r, 3)["country"], "demo:a");
}
#[test]
fn one_hour_mixed_orders_match_local_engine() {
    let mut r = game();
    let batch = [
        (SeatId(1), repair(1, 1, 1122)),
        (SeatId(0), control()),
        (SeatId(0), repair(0, 2, 1200)),
    ];
    let mut last = 0;
    for (seat, c) in &batch {
        let t = cmd(&mut r, 1 + u64::from(seat.0), submit(0, c.clone())).unwrap();
        assert!(t.sequence > last && t.receipt.is_none());
        last = t.sequence;
    }
    let mut e = Engine::new(content()).unwrap();
    let receipts = e.step_batch(&batch, Execution::Serial).unwrap();
    assert!(
        receipts
            .iter()
            .all(|r| r.decision == Decision::Applied && r.tick == 0)
    );
    cmd(&mut r, 1, Command::Step);
    assert_eq!(r.world().unwrap(), e.save_json().unwrap());
    assert_eq!(view(&r, 1)["ticket/2"]["receipt"]["tick"], 0);
    assert!(!view(&r, 2).contains_key("ticket/2"));
}
#[test]
fn accepted_and_settled_retries_survive_restart() {
    let mut r = game();
    let c = submit(0, control());
    let accepted = cmd(&mut r, 1, c.clone());
    assert_eq!(accepted, cmd(&mut r, 1, c.clone()));
    assert!(
        r.command(1, r.version(), submit(0, repair(0, 1, 0)), 0)
            .is_err()
    );
    let mut r = restore(&r);
    join(&mut r, 10, 0, 0);
    join(&mut r, 11, 1, 0);
    assert_eq!(accepted, cmd(&mut r, 10, c.clone()));
    cmd(&mut r, 10, Command::Step);
    let mut r = restore(&r);
    join(&mut r, 4, 0, 0);
    join(&mut r, 5, 1, 0);
    let v = r.version();
    assert_eq!(
        cmd(&mut r, 4, c).unwrap().receipt.unwrap().decision,
        Decision::Applied
    );
    assert_eq!(v, r.version());
    cmd(&mut r, 4, Command::Step);
    assert_eq!(view(&r, 4)["next_request"], 6);
    for bad in [
        submit(2, repair(0, 2, 0)),
        submit(1, repair(0, 6, 0)),
        submit(2, repair(1, 6, 0)),
        submit(2, repair(0, u64::MAX, 0)),
    ] {
        assert!(r.command(4, r.version(), bad, 0).is_err());
    }
    assert_eq!(r.tick(), 2);
}
#[test]
fn private_records_never_enter_the_other_stream() {
    let mut r = game();
    cmd(&mut r, 1, submit(0, control()));
    cmd(&mut r, 1, Command::Step);
    let a = view(&r, 1);
    let b = view(&r, 2);
    assert!(a.contains_key("unit/demo:marines") && !b.contains_key("unit/demo:marines"));
    assert!(a["region/demo:west"]["industry"].is_object());
    assert!(b["region/demo:west"]["industry"].is_null());
    assert!(b["ai"]["pending"].is_null() && !b.contains_key("ticket/1"));
    let text = serde_json::to_string(&b).unwrap();
    assert!(!text.contains(&proof("first")) && !text.contains("production_target"));
}
#[test]
fn missing_or_corrupt_delta_falls_back_atomically() {
    let mut r = game();
    let mut server = Cache::default();
    let mut peer = Cache::default();
    let full = r.frame(1, 10, &mut server, None).unwrap();
    peer.apply(full.clone()).unwrap();
    let ack = peer.stamp.clone();
    cmd(&mut r, 1, submit(0, repair(0, 1, 900)));
    let lost = r.frame(1, 11, &mut server, ack.as_ref()).unwrap();
    assert!(lost.base.is_some() && lost.changed.len() < full.changed.len());
    cmd(&mut r, 1, Command::Step);
    let gap = r.frame(1, 12, &mut server, Some(&lost.target)).unwrap();
    let unchanged = peer.clone();
    assert!(peer.apply(gap).is_err());
    assert_eq!(peer, unchanged);
    let reset = r.frame(1, 13, &mut server, ack.as_ref()).unwrap();
    assert!(reset.base.is_none());
    peer.apply(reset).unwrap();
    assert!(peer.apply(full).is_err());
    assert_eq!(peer, server);
    let mut bad = r.frame(1, 14, &mut server, peer.stamp.as_ref()).unwrap();
    bad.removed.push("country".into());
    assert!(peer.apply(bad).is_err());
    assert!(peer.data.contains_key("country"));
}
#[test]
fn reconnect_and_new_epoch_replace_stream() {
    let mut r = game();
    let mut cache = Cache::default();
    r.frame(1, 0, &mut cache, None).unwrap();
    let prior = cache.stamp.clone();
    r.leave(1, 1);
    join(&mut r, 3, 0, 2);
    let update = r.frame(3, 2, &mut cache, prior.as_ref()).unwrap();
    assert!(update.base.is_none());
    let mut fresh = restore(&r);
    join(&mut fresh, 3, 0, 0);
    let new = fresh
        .frame(3, 3, &mut Cache::default(), cache.stamp.as_ref())
        .unwrap();
    assert!(new.base.is_none());
    assert!(cache.apply(new).is_err());
}
#[test]
fn caretaker_waits_is_limited_and_releases_once() {
    let mut r = game();
    r.leave(2, 10);
    assert!(r.command(1, r.version(), Command::Step, 509).is_err());
    r.command(1, r.version(), Command::Step, 510).unwrap();
    r.command(1, r.version(), Command::Step, 511).unwrap();
    join(&mut r, 3, 1, 512);
    let b = view(&r, 3);
    let mandate = &b["ai"]["active"]["order"]["delegate"];
    assert_eq!(mandate["repair_max_bp"], 1500);
    for field in ["task", "research_limit", "production_limit"] {
        assert!(mandate[field].is_null())
    }
    let next = b["next_request"].clone();
    r.leave(3, 513);
    join(&mut r, 4, 1, 514);
    assert_eq!(view(&r, 4)["next_request"], next);
    for now in [515, 516] {
        r.command(1, r.version(), Command::Step, now).unwrap();
    }
    assert!(view(&r, 4)["ai"]["active"].is_null());
    assert_eq!(restore(&r).world(), r.world());
}
#[test]
fn disconnect_does_not_replace_pending_player_authorization() {
    let mut r = game();
    cmd(&mut r, 1, submit(0, control()));
    cmd(&mut r, 1, Command::Step);
    cmd(&mut r, 1, Command::Speed(4));
    r.leave(1, 1);
    r.pulse(350).unwrap();
    assert_eq!(r.tick(), 1);
    r.pulse(700).unwrap();
    assert_eq!(r.tick(), 2);
    join(&mut r, 3, 0, 701);
    let a = view(&r, 3);
    assert!(a["ai"]["active"]["order"]["national"].is_object());
    assert_eq!(a["next_request"], 6);
}
#[test]
fn no_caretaker_waits_indefinitely_and_no_catchup_burst() {
    let mut r = init(
        content(),
        Settings {
            shared_clock: true,
            ..Default::default()
        },
        None,
    );
    start(&mut r);
    cmd(&mut r, 2, Command::Speed(2));
    r.pulse(499).unwrap();
    assert_eq!(r.tick(), 0);
    r.pulse(500).unwrap();
    r.leave(2, 501);
    r.pulse(99999).unwrap();
    assert_eq!(r.tick(), 1);
    join(&mut r, 3, 1, 100000);
    r.pulse(100001).unwrap();
    assert_eq!(r.tick(), 1);
    r.pulse(200000).unwrap();
    assert_eq!(r.tick(), 2);
}
fn transition(t: Transition) -> Room {
    let mut e = Engine::new(content()).unwrap();
    for _ in 0..23 {
        e.step(&[], None).unwrap();
    }
    e.step(&[], Some(t)).unwrap();
    let mut r = init(content(), settings(), Some(&e.save_json().unwrap()));
    start(&mut r);
    r
}
#[test]
fn succession_invalidates_already_queued_command_and_old_view() {
    let mut r = transition(Transition::Succeed(gov(0)));
    let mut cache = Cache::default();
    let old = r.frame(1, 0, &mut cache, None).unwrap();
    cmd(&mut r, 1, submit(24, repair(0, 1, 400)));
    cmd(&mut r, 1, Command::Step);
    let new = r.frame(1, 1, &mut cache, Some(&old.target)).unwrap();
    assert!(new.base.is_none());
    assert_ne!(new.target.government, old.target.government);
    assert_eq!(
        cache.data["ticket/1"]["receipt"]["decision"],
        "StaleGovernment"
    );
    assert!(
        r.command(1, r.version(), submit(25, repair(0, 2, 400)), 0)
            .is_err()
    );
}
#[test]
fn split_requires_owner_choice_and_replaces_visibility() {
    let mut r = transition(Transition::Split {
        from: gov(0),
        region: RegionId(2),
    });
    cmd(&mut r, 1, Command::Step);
    assert!(r.command(1, r.version(), Command::Step, 9999).is_err());
    let a = view(&r, 1);
    let g = serde_json::from_value(a["state"]["authority"]["choices"][1].clone()).unwrap();
    assert!(r.command(2, r.version(), Command::Side(g), 0).is_err());
    cmd(&mut r, 1, Command::Side(g));
    assert!(view(&r, 1)["region/demo:west"]["industry"].is_null());
    assert!(r.command(1, r.version(), Command::Side(gov(0)), 0).is_err());
    assert_eq!(restore(&r).world(), r.world());
}
#[test]
fn guest_private_treaty_stops_host_and_survives_disconnect() {
    let mut r = game();
    let draft = Terms {
        parties: vec![gov(0), gov(1)],
        deadline: 400,
        public: false,
        until: None,
        clauses: vec![Clause::NonAggression],
    };
    let order = |id, n, order| {
        submit(
            n - 1,
            Intent::Diplomacy(SetDiplomacy {
                government: gov(id),
                request: n,
                order,
            }),
        )
    };
    cmd(&mut r, 1, order(0, 1, DiplomaticOrder::Draft(draft)));
    cmd(&mut r, 1, Command::Step);
    let a = view(&r, 1);
    let t = &a["diplomacy"]["treaties"][0];
    let revision = t["revision"].as_u64().unwrap();
    assert_eq!(
        view(&r, 2)["diplomacy"]["treaties"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    cmd(
        &mut r,
        1,
        order(
            0,
            2,
            DiplomaticOrder::Propose {
                revision,
                digest: t["digest"].as_str().unwrap().into(),
            },
        ),
    );
    cmd(&mut r, 1, Command::Step);
    assert_eq!(view(&r, 2)["decisions"][0]["Treaty"], revision);
    r.leave(2, 0);
    assert!(r.command(1, r.version(), Command::Step, 1000).is_err());
    join(&mut r, 3, 1, 1001);
    let answer = |order| {
        submit(
            2,
            Intent::Diplomacy(SetDiplomacy {
                government: gov(1),
                request: 1,
                order,
            }),
        )
    };
    assert!(
        r.command(
            3,
            r.version(),
            answer(DiplomaticOrder::Approve {
                revision,
                digest: "bad".into()
            }),
            1001
        )
        .is_err()
    );
    assert!(r.command(1, r.version(), Command::Step, 1001).is_err());
    cmd(&mut r, 3, answer(DiplomaticOrder::Reject { revision }));
    cmd(&mut r, 1, Command::Step);
    assert_eq!(r.tick(), 3);
}
#[test]
fn event_decision_blocks_invalid_answer() {
    let c = load_packs(&[
        pack("base"),
        pack("sample.engineering"),
        pack("sample.events"),
    ])
    .unwrap();
    let mut e = Engine::new(c.clone()).unwrap();
    let AutoStop::Event(instance) = e.auto_advance(SeatId(0), 192, Execution::Serial).unwrap()
    else {
        panic!()
    };
    let mut r = init(c, settings(), Some(&e.save_json().unwrap()));
    start(&mut r);
    let a = view(&r, 1);
    let answer = |option| {
        submit(
            r.tick(),
            Intent::Event(ChooseEvent {
                request: 1,
                government: gov(0),
                instance,
                option,
            }),
        )
    };
    let bad = answer(u32::MAX);
    let option = a["state"]["events"]["pending"]
        .as_array()
        .unwrap()
        .iter()
        .find(|event| event["instance"] == instance)
        .unwrap()["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["available"] == true)
        .unwrap()["index"]
        .as_u64()
        .unwrap();
    let good = answer(option as u32);
    assert!(r.command(1, r.version(), bad, 0).is_err());
    assert!(r.command(1, r.version(), Command::Step, 0).is_err());
    cmd(&mut r, 1, good);
    cmd(&mut r, 1, Command::Step);
}
#[test]
fn damaged_or_incompatible_checkpoint_rejected() {
    let r = game();
    let bytes = r.checkpoint().unwrap();
    assert!(Room::restore(load_packs(&[pack("base")]).unwrap(), "other".into(), &bytes).is_err());
    let mut data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    data["snapshot"]["settings"]["grace_ms"] = 1.into();
    assert!(
        Room::restore(
            content(),
            "other".into(),
            &serde_json::to_vec(&data).unwrap()
        )
        .is_err()
    );
}

#[test]
fn duplicate_in_mixed_batch_cannot_replace_receipt_or_execute_twice() {
    let mut e = Engine::new(content()).unwrap();
    let s = SeatId(0);
    let manual = Intent::Control(SetControl {
        government: gov(0),
        request: 1,
        order: ControlOrder::Manual,
    });
    let a = e
        .step_batch(
            &[(s, control()), (s, control()), (s, manual)],
            Execution::Serial,
        )
        .unwrap();
    assert_eq!(a[0], a[1]);
    assert_eq!(a[2].decision, Decision::Conflict);
    let mut direct = Engine::new(content()).unwrap();
    direct
        .step_batch(&[(s, control())], Execution::Serial)
        .unwrap();
    assert_eq!(e.save_json(), direct.save_json());
}
#[test]
fn authorized_pause_works_when_the_clock_outruns_polling() {
    let mut r = game();
    cmd(&mut r, 1, Command::Speed(4));
    let stale = r.version();
    r.pulse(250).unwrap();
    assert!(r.command(2, stale, Command::Speed(0), 251).is_err());
    r.command(1, stale, Command::Speed(0), 252).unwrap();
    r.pulse(10_000).unwrap();
    assert_eq!(r.tick(), 1);
}
#[test]
fn ordinary_queue_backpressure_keeps_previously_accepted_commands() {
    let mut r = game();
    for n in 1..=128 {
        cmd(&mut r, 1, submit(0, repair(0, n, n as u16)));
    }
    let v = r.version();
    assert!(
        r.command(1, v, submit(0, repair(0, 129, 129)), 0)
            .unwrap_err()
            .contains("full")
    );
    assert_eq!(r.version(), v);
    cmd(&mut r, 1, Command::Step);
    assert_eq!(
        view(&r, 1)["region/demo:west"]["industry"]["repair_bp"],
        128
    );
}

#[test]
fn local_clock_and_room_match_across_pause_retry_rejection_and_restart() {
    use game_session::map_view::StrategyOrder;
    let c = content();
    let seats = c.scenario().countries[..2].to_vec();
    let mut local = LocalClock::new(c.clone(), seats.clone(), None).unwrap();
    let mut room = game();
    let mut retries = vec![];
    for bp in [1100, 10001, 3200] {
        let command = local
            .prepare(StrategyOrder::Repair(RegionId(3), bp))
            .unwrap();
        let ticket = local.command(command.clone(), 0).unwrap().unwrap();
        assert_eq!(Some(ticket.clone()), cmd(&mut room, 1, command.clone()));
        assert!(ticket.receipt.is_none());
        retries.push(command);
    }
    assert!(local.command(submit(0, repair(0, 1, 11)), 0).is_err());
    assert!(local.command(submit(1, repair(0, 4, 11)), 0).is_err());
    assert!(local.export_world().is_err());
    local.pulse(5000).unwrap();
    assert_eq!(local.view().unwrap().next_tick, 0);
    local.switch(&seats[1]).unwrap();
    assert!(local.ticket(1).is_none());
    assert_eq!(local.next_request().unwrap(), 1);
    let second = submit(0, repair(1, 1, 1700));
    assert_eq!(
        local.command(second.clone(), 5000).unwrap(),
        cmd(&mut room, 2, second)
    );
    let bytes = local.checkpoint().unwrap();
    assert!(Room::restore(c.clone(), "remote".into(), &bytes).is_err());
    assert!(LocalClock::restore(c.clone(), &seats[0], &room.checkpoint().unwrap()).is_err());
    let mut local = LocalClock::restore(c.clone(), &seats[0], &bytes).unwrap();
    let mut room = restore(&room);
    join(&mut room, 1, 0, 0);
    join(&mut room, 2, 1, 0);
    assert_eq!(
        local.command(retries[0].clone(), 0).unwrap(),
        cmd(&mut room, 1, retries[0].clone())
    );
    local.command(Command::Step, 0).unwrap();
    cmd(&mut room, 1, Command::Step);
    assert_eq!(local.export_world().unwrap(), room.world().unwrap());
    let mut local = LocalClock::restore(c, &seats[0], &local.checkpoint().unwrap()).unwrap();
    for (command, expected) in
        retries
            .into_iter()
            .zip([Decision::Applied, Decision::InvalidRatio, Decision::Applied])
    {
        let t = local.command(command.clone(), 0).unwrap().unwrap();
        assert_eq!(Some(t.clone()), cmd(&mut room, 1, command));
        assert_eq!(local.ticket(t.request), Some(&t));
        assert_eq!(t.receipt.unwrap().decision, expected);
        assert_eq!(t.receipt.unwrap().tick, 0);
    }
    assert_eq!(local.view().unwrap().next_tick, 1);
    assert_eq!(local.next_request().unwrap(), 4);
    local.command(Command::Speed(4), 0).unwrap();
    cmd(&mut room, 1, Command::Speed(4));
    assert!(local.command(Command::Step, 1).is_err());
    for now in [249, 250, 500] {
        local.pulse(now).unwrap();
        room.pulse(now).unwrap();
        assert_eq!(local.export_world().unwrap(), room.world().unwrap());
    }
    assert_eq!(local.view().unwrap().next_tick, 3);
}

#[test]
fn local_clock_single_seat_imports_world_and_preserves_network_minimum() {
    let c = content();
    let name = c.scenario().countries[0].clone();
    let save = game().world().unwrap();
    let mut local = LocalClock::new(c.clone(), vec![name.clone()], Some(&save)).unwrap();
    assert_eq!(local.export_world().unwrap(), save);
    local.command(Command::Step, 0).unwrap();
    assert_eq!(local.view().unwrap().next_tick, 1);
    assert!(
        Room::new(
            c,
            vec![(name, proof("one"))],
            settings(),
            "boot".into(),
            None
        )
        .is_err()
    );
}

#[test]
fn protocol_projects_identical_local_and_wire_views_across_delta_and_restore() {
    use game_protocol::StrategyOrder;
    use game_session::map_view::MapHost;
    let c = content();
    let mut host = MapHost::open_campaign(c.clone(), &c.scenario().countries[0], None).unwrap();
    let mut room = game();
    let mut sender = Cache::default();
    let mut receiver = Cache::default();
    for phase in 0..4 {
        let frame = room
            .frame(1, phase, &mut sender, receiver.stamp.as_ref())
            .unwrap();
        assert_eq!(frame.base.is_some(), matches!(phase, 1 | 2));
        let bytes = serde_json::to_vec(&frame).unwrap();
        receiver
            .apply(serde_json::from_slice(&bytes).unwrap())
            .unwrap();
        let (map, details) = receiver.project(&c).unwrap();
        assert_eq!(map, host.view().unwrap());
        assert_eq!(details.tickets.iter().collect::<Vec<_>>(), host.tickets());
        match phase {
            0 => {
                let order = StrategyOrder::Repair(RegionId(3), 3000);
                let request = map.context.prepare(order.clone()).unwrap();
                assert_eq!(cmd(&mut room, 1, request), host.submit(order).unwrap());
            }
            1 => {
                cmd(&mut room, 1, Command::Step);
                host.step(1).unwrap();
            }
            2 => {
                room = restore(&room);
                join(&mut room, 1, 0, 0);
                join(&mut room, 2, 1, 0);
                receiver = Cache::default();
            }
            _ => assert_eq!(
                details.tickets[0].receipt.unwrap().decision,
                Decision::Applied
            ),
        }
    }
}

#[test]
fn protocol_projection_rejects_inconsistent_rows_and_keeps_seats_separate() {
    let c = load_packs(&[pack("world.relief")]).unwrap();
    let mut room = init(c.clone(), settings(), None);
    start(&mut room);
    let mut first = Cache::default();
    let mut second = Cache::default();
    room.frame(1, 0, &mut first, None).unwrap();
    room.frame(2, 0, &mut second, None).unwrap();
    for cache in [&first, &second] {
        let (map, _) = cache.project(&c).unwrap();
        let host =
            game_session::map_view::MapHost::open_campaign(c.clone(), &map.seat, None).unwrap();
        assert_eq!(map, host.view().unwrap());
        assert!(map.army.as_ref().unwrap().battle.is_some());
    }
    let mut invalid = first.clone();
    invalid.data.remove("region/earth:r_fra");
    assert!(invalid.project(&c).is_err());
    let mut invalid = first.clone();
    invalid.stamp = second.stamp;
    assert!(invalid.project(&c).is_err());
    let mut invalid = first.clone();
    invalid.data.get_mut("region/earth:r_fra").unwrap()["controller_country"] =
        serde_json::json!(9999);
    assert!(invalid.project(&c).is_err());
    assert!(first.project(&c).is_ok());
}

#[test]
fn remote_map_has_no_local_world_or_opening_seat() {
    use game_session::map_view::{MapHost, StrategyOrder};
    let mut host = MapHost::remote(content());
    let blank = host.view().unwrap();
    assert!(blank.seat.is_empty() && blank.regions.is_empty());
    assert!(blank.events.is_none() && blank.army.is_none() && blank.diplomacy.is_none());
    assert!(host.domestic().is_err());
    assert!(host.step(1).is_err());
    assert!(
        host.submit(StrategyOrder::Repair(RegionId(0), 1000))
            .is_err()
    );
    assert!(host.switch("demo:a").is_err());
    assert_eq!(host.view().unwrap(), blank);
}
