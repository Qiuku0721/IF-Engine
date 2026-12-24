use game_content::load_packs;
use game_session::{
    map_view::MapHost,
    room::{Cache, Room, Settings, proof},
};
use std::path::PathBuf;

#[test]
fn campaign_members_only_see_their_own_goals_and_shared_results() {
    let c =
        load_packs(&[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.corridor")])
            .unwrap();
    let mut host = MapHost::new(c.clone()).unwrap();
    assert!(host.switch("tide:west").is_err());
    host.cycle();
    assert_eq!(host.view().unwrap().seat, "tide:south");
    host.cycle();
    assert_eq!(host.view().unwrap().seat, "tide:north");
    let invite = |country: &str| (country.to_owned(), proof(country));
    assert!(
        Room::new(
            c.clone(),
            vec![invite("tide:west"), invite("tide:north")],
            Settings::default(),
            "test".into(),
            None
        )
        .is_err()
    );
    let mut room = Room::new(
        c,
        vec![invite("tide:north"), invite("tide:south")],
        Settings::default(),
        "test".into(),
        None,
    )
    .unwrap();
    let manifest = room.manifest().clone();
    assert_eq!(manifest.rules, "rules-v1.0/campaign-17");
    for (id, name, own, other) in [
        (1, "tide:north", "灯塔岛储粮", "南岸粮仓"),
        (2, "tide:south", "南岸粮仓", "灯塔岛储粮"),
    ] {
        room.join(id, name, name, &manifest, 0).unwrap();
        let frame = room.frame(id, 0, &mut Cache::default(), None).unwrap();
        let data = frame.changed["state"]["campaign"].to_string();
        assert!(data.contains(own) && data.contains("保卫白帆湾"));
        assert!(!data.contains(other) && !data.contains("西岬港整修"));
    }
}

#[test]
fn clocked_map_preserves_pending_orders_and_backup_on_damaged_load() {
    use game_session::map_view::StrategyOrder;
    let pack = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.relief");
    let c = load_packs(&[pack]).unwrap();
    let dir = std::env::temp_dir().join(format!(
        "if-pending-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("world.json");
    let mut host = MapHost::open_campaign(c.clone(), "tide:north", None).unwrap();
    host.save(&file).unwrap();
    let original = std::fs::read(&file).unwrap();
    let region = host.region("earth:r_fra").unwrap();
    host.submit(StrategyOrder::Repair(region, 3000)).unwrap();
    host.save(&file).unwrap();
    let mut bad: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    bad["checksum"] = "damaged".into();
    let bytes = serde_json::to_vec_pretty(&bad).unwrap();
    std::fs::write(&file, &bytes).unwrap();
    assert!(host.load(&file).is_err());
    assert_eq!((host.tick(), host.pending()), (0, 1));
    host.save(&file).unwrap();
    assert_eq!(
        std::fs::read(dir.join("world.damaged.json")).unwrap(),
        bytes
    );
    assert_eq!(
        std::fs::read(dir.join("world.backup.json")).unwrap(),
        original
    );
    let mut restored = MapHost::open_campaign(c, "tide:south", Some(&file)).unwrap();
    assert!(restored.tickets().is_empty());
    restored.switch("tide:north").unwrap();
    restored.pulse(4, 1000).unwrap();
    restored.pulse(4, 1249).unwrap();
    assert_eq!((restored.tick(), restored.pending()), (0, 1));
    restored.pulse(4, 1250).unwrap();
    restored.pulse(0, 1500).unwrap();
    restored.pulse(0, 5500).unwrap();
    assert_eq!((restored.tick(), restored.pending()), (1, 0));
    host.step(1).unwrap();
    assert_eq!(host.domestic().unwrap(), restored.domestic().unwrap());
    assert_eq!(host.tickets(), restored.tickets());
    for name in ["world.json", "world.backup.json", "world.damaged.json"] {
        std::fs::remove_file(dir.join(name)).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn compact_room_replays_in_transit_and_filters_private_commitments() {
    use game_session::room::Command;
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.compact");
    let tmp = std::env::temp_dir().join(format!(
        "if-commitment-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&tmp).unwrap();
    for name in ["manifest.toml", "opening.json"] {
        std::fs::copy(src.join(name), tmp.join(name)).unwrap();
    }
    let mut data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(src.join("campaign.json")).unwrap()).unwrap();
    let book = &mut data["campaign"];
    book["opponents"] = serde_json::json!({});
    for p in book["pledges"].as_array_mut().unwrap() {
        p["public"] = false.into();
    }
    for g in book["goals"].as_array_mut().unwrap().iter_mut().take(4) {
        g["country"] = "tide:north".into();
    }
    std::fs::write(
        tmp.join("campaign.json"),
        serde_json::to_vec(&data).unwrap(),
    )
    .unwrap();
    let c = load_packs(std::slice::from_ref(&tmp)).unwrap();
    for name in ["manifest.toml", "opening.json", "campaign.json"] {
        std::fs::remove_file(tmp.join(name)).unwrap();
    }
    std::fs::remove_dir(tmp).unwrap();
    let names = ["tide:north", "tide:south", "tide:west"];
    let mut room = Room::new(
        c.clone(),
        names.iter().map(|&k| (k.to_owned(), proof(k))).collect(),
        Settings::default(),
        "first".into(),
        None,
    )
    .unwrap();
    assert_eq!(room.manifest().rules, "rules-v1.0/campaign-18");
    let join = |room: &mut Room, ready: bool| {
        for (i, name) in names.iter().enumerate() {
            let id = i as u64 + 1;
            room.join(id, name, name, &room.manifest().clone(), 0)
                .unwrap();
            if ready {
                room.command(id, room.version(), Command::Ready(true), 0)
                    .unwrap();
            }
        }
    };
    join(&mut room, true);
    room.command(1, room.version(), Command::Start, 0).unwrap();
    for _ in 0..120 {
        room.command(1, room.version(), Command::Step, 0).unwrap();
    }
    let mut restored =
        Room::restore(c.clone(), "second".into(), &room.checkpoint().unwrap()).unwrap();
    join(&mut restored, false);
    for _ in 120..336 {
        for r in [&mut room, &mut restored] {
            r.command(1, r.version(), Command::Step, 0).unwrap();
        }
    }
    assert_eq!(room.world().unwrap(), restored.world().unwrap());
    for id in 1..=3 {
        let mut cache = Cache::default();
        restored.frame(id, 0, &mut cache, None).unwrap();
        let report = cache.project(&c).unwrap().0.campaign.unwrap();
        if id == 3 {
            assert!(report.pledges.is_empty());
            assert!(
                !serde_json::to_string(&cache.data)
                    .unwrap()
                    .contains("world.compact:grain")
            );
        } else {
            assert_eq!(report.pledges.len(), 2);
            assert_eq!(report.pledges[1].balance.received, 20);
        }
    }
}
