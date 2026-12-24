use game_content::{Validated, load_packs};
use game_protocol::{Cache, Command, Decision, MapView, StrategyOrder};
use game_session::{
    map_view::{ArmyOrder, Force, MapHost},
    room::{Room, Settings, proof},
};
use std::path::PathBuf;

const PORT: &str = "ns:r_calais";
const ROAD: &str = "ns:r_fra3";
const CITY: &str = "ns:r_lille";
const FR: &str = "ns:fra";
const BE: &str = "ns:bel";

fn content() -> Validated {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea");
    load_packs(&[p.clone(), p.join("battle.toml")]).unwrap()
}
fn attack(h: &mut MapHost, k: &str) {
    let unit = h
        .view()
        .unwrap()
        .army
        .unwrap()
        .units
        .into_iter()
        .find(|u| u.key == "ns:echo")
        .unwrap();
    let order = ArmyOrder::Attack {
        force: Force::Unit(unit.id),
        to: h.region(k).unwrap(),
    };
    h.submit(StrategyOrder::Army(order)).unwrap();
    h.step(1).unwrap();
    assert_eq!(h.tickets()[0].receipt.unwrap().decision, Decision::Applied);
}
fn province(v: &MapView, controlled: usize, owned: usize) {
    let p = v.province(PORT).unwrap();
    assert_eq!(p.id, "ns:fra_n");
    assert_eq!(
        (p.members.len(), p.controlled, p.owned, p.unknown),
        (5, controlled, owned, 5 - controlled)
    );
    assert_eq!(p.total_stock().is_some(), controlled == 5);
    println!(
        "tick={} seat={} controlled={}/5 owned={} visible={} unknown={} total={:?}",
        v.tick,
        v.seat,
        p.controlled,
        p.owned,
        p.visible_stock,
        p.unknown,
        p.total_stock()
    );
}
#[test]
fn calais_falls_without_transferring_the_province() {
    let c = content();
    let mut h = MapHost::open_campaign(c.clone(), FR, None).unwrap();
    let opening = h.view().unwrap();
    province(&opening, 5, 5);
    assert_eq!(
        opening.controlled_land_path(PORT, CITY).unwrap(),
        [PORT, ROAD, CITY]
    );
    h.switch(BE).unwrap();
    attack(&mut h, ROAD);
    h.step(11).unwrap();
    h.switch(FR).unwrap();
    let detour = h.view().unwrap();
    province(&detour, 4, 5);
    assert_eq!(
        detour.controlled_land_path(PORT, CITY).unwrap(),
        [
            PORT,
            "ns:r_fra0",
            "ns:r_fra1",
            "ns:r_fra2",
            "ns:r_arras",
            CITY
        ]
    );
    assert_eq!(detour.regions[PORT].controller, FR);
    h.switch(BE).unwrap();
    attack(&mut h, PORT);
    h.step(6).unwrap();
    h.switch(FR).unwrap();
    let before = h.view().unwrap();
    assert_eq!(before.tick, 19);
    assert_eq!(before.regions[PORT].controller, FR);
    h.step(1).unwrap();
    let after = h.view().unwrap();
    province(&after, 3, 5);
    assert!(after.controlled_land_path(PORT, CITY).is_none());
    let changed: Vec<_> = before
        .regions
        .iter()
        .filter(|(k, r)| r.controller != after.regions[*k].controller)
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(changed, [PORT]);
    for (id, r) in &before.regions {
        let now = &after.regions[id];
        assert_eq!((&r.owner, &r.admin), (&now.owner, &now.admin));
        if id != PORT {
            assert_eq!(r.stock, now.stock);
        }
    }
    assert_eq!(after.regions[PORT].controller, BE);
    assert!(after.regions[PORT].stock.is_none());
    let lost = before.regions[PORT].stock.unwrap();
    assert_eq!(
        before.province(PORT).unwrap().visible_stock - after.province(PORT).unwrap().visible_stock,
        u128::from(lost)
    );
    h.switch(BE).unwrap();
    let other = h.view().unwrap();
    province(&other, 2, 0);
    assert_eq!(other.regions[PORT].stock, Some(lost));
    assert!(other.regions[CITY].stock.is_none());
    let file = std::env::temp_dir().join(format!("if-calais-{}.json", std::process::id()));
    h.save(&file).unwrap();
    let mut resumed = MapHost::open_campaign(c.clone(), FR, Some(&file)).unwrap();
    assert_eq!(resumed.view().unwrap(), after);
    let save = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    let mut room = Room::new(
        c.clone(),
        vec![(FR.into(), proof("a")), (BE.into(), proof("b"))],
        Settings::default(),
        "test".into(),
        Some(&save),
    )
    .unwrap();
    for (id, key, name, expected) in [(1, "a", FR, &after), (2, "b", BE, &other)] {
        room.join(id, name, key, &room.manifest().clone(), 0)
            .unwrap();
        let mut cache = Cache::default();
        let frame = room.frame(id, 0, &mut Cache::default(), None).unwrap();
        cache.apply(frame).unwrap();
        let map = cache.project(&c).unwrap().0;
        assert_eq!(&map, expected);
        room.command(id, room.version(), Command::Ready(true), 0)
            .unwrap();
    }
    for id in [PORT, CITY] {
        resumed
            .submit(StrategyOrder::Repair(resumed.region(id).unwrap(), 3000))
            .unwrap();
    }
    resumed.step(1).unwrap();
    let tickets = resumed.tickets();
    assert_eq!(tickets[1].receipt.unwrap().decision, Decision::Unauthorized);
    assert_eq!(tickets[0].receipt.unwrap().decision, Decision::Applied);
    assert_eq!(resumed.view().unwrap().regions[CITY].repair, Some(3000));
}
#[test]
fn channel_shipping_and_conditional_crossing_do_not_create_a_land_edge() {
    let c = content();
    let g = c.geography().unwrap();
    let h = MapHost::open_campaign(c.clone(), FR, None).unwrap();
    let mut v = h.view().unwrap();
    let dover = "ns:r_dover";
    assert!(
        v.routes
            .iter()
            .any(|(a, b, n)| a == dover && b == PORT && *n == 24)
    );
    assert!(g.crossings.iter().any(|x| x.from == dover && x.to == PORT));
    assert!(!c.army().unwrap().open_crossings.contains_key("ns:strait"));
    for k in [PORT, dover] {
        assert!(g.coasts.contains(&[k.to_owned(), "ns:sea".to_owned()]));
    }
    assert!(v.province("ns:sea").is_none());
    // Remove control barriers only in the disposable view to isolate the physical graph.
    for r in v.regions.values_mut() {
        r.controller = FR.into();
    }
    assert!(v.controlled_land_path(PORT, dover).is_none());
    assert!(v.controlled_land_path(PORT, CITY).is_some());
}

#[test]
fn global_placeholder_does_not_create_one_worldwide_province() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.base");
    let c = load_packs(&[p]).unwrap();
    let v = MapHost::open_campaign(c, "earth:fra", None)
        .unwrap()
        .view()
        .unwrap();
    assert!(v.province("earth:r_fra").is_none());
    assert!(v.province("earth:ocean").is_none());
    assert!(
        v.controlled_land_path("earth:r_fra", "earth:r_gbr")
            .is_none()
    );
    assert!(
        v.controlled_land_path("earth:r_gbr", "earth:r_gbr")
            .is_none()
    );
    assert_eq!(
        v.controlled_land_path("earth:r_fra", "earth:r_fra")
            .unwrap(),
        ["earth:r_fra"]
    );
}
