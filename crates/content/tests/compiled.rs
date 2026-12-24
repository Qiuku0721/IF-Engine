use game_content::{Content, load_locked, load_packs, map::Compiled};
use serde_json::Value;
#[path = "compiled/mods.rs"]
mod mods;
#[path = "compiled/resources.rs"]
mod resources;
#[path = "compiled/systems.rs"]
mod systems;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

fn pack(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(name)
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "workserver-compiled-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn write(&self, file: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(file);
        fs::write(&path, bytes).unwrap();
        path
    }
    fn manifest(&self, spec: &str) -> PathBuf {
        self.write(
            "manifest.toml",
            format!("id='custom'\nversion='1.0.0'\napi_version=1\n{spec}\n"),
        )
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn locks_sources_and_metadata_survive_standalone_distribution() {
    let tmp = Scratch::new();
    for (i, mut paths) in [
        vec![pack("base"), pack("sample.cabinet"), pack("sample.harvest")],
        vec![
            pack("sample.joint"),
            pack("sample.diplomacy"),
            pack("sample.joint/population.toml"),
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let result = Content::load(&paths).unwrap();
        paths.reverse();
        let c = &result.opening;
        assert_eq!(load_packs(&paths).unwrap(), *c);
        assert_eq!(c.profile().packs.len(), 3);
        let folder = tmp.0.join(i.to_string());
        result.export(&folder).unwrap();
        assert!(result.export(&folder).is_err());
        assert!(!folder.join("logic.json").exists());
        assert!(load_packs(&[folder.join("content.json")]).is_err());
        assert_eq!(
            Content::load(std::slice::from_ref(&folder))
                .unwrap()
                .summary(),
            result.summary()
        );
        assert_eq!(
            load_locked(std::slice::from_ref(&folder), Some(&c.profile().packs)).unwrap(),
            *c
        );
        assert!(load_locked(std::slice::from_ref(&folder), Some(&[])).is_err());
        if i == 1 {
            assert_eq!(Compiled::load(&folder).unwrap().opening, *c);
            assert_eq!(
                c.profile().sources["map/payments"],
                "sample.joint/joint.json"
            );
            assert!(
                c.profile()
                    .packs
                    .iter()
                    .all(|p| !p.files.contains_key("declare.json"))
            );
        }
    }
}

#[test]
fn compiled_output_rechecks_lock_scenario_and_interaction_even_with_new_checksums() {
    let tmp = Scratch::new();
    let folder = tmp.0.join("compiled");
    Content::load(&[pack("sample.joint")])
        .unwrap()
        .export(&folder)
        .unwrap();
    let manifest = folder.join("manifest.json");
    let index: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    for (file, field, reason) in [
        ("content.json", "/1/packs/0/version", "lock"),
        ("content.json", "/0/scenario/seed", "scenario"),
        ("atlas.json", "/projection", "map package"),
        ("atlas.json", "/features/0/rgb", "preset RGB mismatch"),
        ("report.json", "/signature/appearance", "map package"),
        (
            "report.json",
            "/opening/regions/demo:west/controller",
            "opening mismatch demo:west",
        ),
        (
            "report.json",
            "/opening/regions/demo:west/owner_source",
            "opening mismatch demo:west",
        ),
        (
            "report.json",
            "/history/demo:west/owner",
            "history mismatch",
        ),
    ] {
        let path = folder.join(file);
        let original = fs::read(&path).unwrap();
        let mut value: Value = serde_json::from_slice(&original).unwrap();
        *value.pointer_mut(field).unwrap() = if field.ends_with("seed") || field.ends_with("rgb") {
            123.into()
        } else {
            "1.2.3".into()
        };
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(&path, &bytes).unwrap();
        let load = || Content::load(std::slice::from_ref(&folder)).unwrap_err();
        assert!(load().contains(file));
        let mut changed = index.clone();
        changed["files"][file] = blake3::hash(&bytes).to_hex().to_string().into();
        fs::write(&manifest, serde_json::to_vec(&changed).unwrap()).unwrap();
        let e = load();
        assert!(e.contains(reason), "{e}");
        fs::write(&path, original).unwrap();
        fs::write(&manifest, serde_json::to_vec(&index).unwrap()).unwrap();
    }
}

#[test]
fn preset_pick_is_frozen_even_for_old_patch_formats() {
    let tmp = Scratch::new();
    tmp.write(
        "patch.json",
        r#"[{"table":"regions","id":"earth:r_fra","field":"pick","value":16777000}]"#,
    );
    for format in 1..=3 {
        let extra = tmp.manifest(&format!(
            "format={format}\ndepends=['world.base']\npatches='patch.json'"
        ));
        let error = load_packs(&[pack("world.base"), extra]).unwrap_err();
        assert!(
            error.contains("custom/patch.json: immutable key regions/earth:r_fra/pick"),
            "{error}"
        );
    }
}

#[test]
fn report_distinguishes_original_period_from_final_field_writers() {
    let tmp = Scratch::new();
    let extra = tmp.manifest("format=3\ndepends=['world.base']\npatches='patch.json'");
    tmp.write(
        "patch.json",
        r#"[{"table":"regions","id":"earth:r_fra","field":"owner","value":"earth:ita"},
        {"table":"regions","id":"earth:r_fra","field":"controller","value":"earth:gbr"}]"#,
    );
    let later = Scratch::new();
    later.write("manifest.toml","id='later'\nformat=3\nversion='1.0.0'\napi_version=1\ndepends=['custom']\npatches='change.json'");
    later.write("change.json",r#"[{"table":"regions","id":"earth:r_fra","field":"controller","value":"earth:bel","replaces":"custom"}]"#);
    let content = Content::load(&[later.0.clone(), extra, pack("world.base")]).unwrap();
    let report = content.map_report().unwrap();
    let final_state = report.opening.as_ref().unwrap();
    let row = &final_state.regions["earth:r_fra"];
    assert_eq!(report.history["earth:r_fra"].owner, "earth:fra");
    assert_eq!(report.history["earth:r_fra"].controller, "earth:fra");
    assert_eq!(row.owner, "earth:ita");
    assert_eq!(row.owner_source, "custom/patch.json");
    assert_eq!(row.controller, "earth:bel");
    assert_eq!(row.controller_source, "later/change.json");
    assert_eq!(
        final_state.regions["earth:r_gbr"].owner_source,
        "world.base/opening.json"
    );
    let dir = tmp.0.join("bundle");
    content.export(&dir).unwrap();
    let open = || Content::load(std::slice::from_ref(&dir)).unwrap();
    assert_eq!(open().map_report(), Some(report));
    // Old reports contain only the base period. Reconstruct without the original packs.
    let path = dir.join("report.json");
    let mut data: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    data.as_object_mut().unwrap().remove("opening");
    let bytes = serde_json::to_vec(&data).unwrap();
    fs::write(&path, &bytes).unwrap();
    let manifest = dir.join("manifest.json");
    let mut index: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    index["files"]["report.json"] = blake3::hash(&bytes).to_hex().to_string().into();
    fs::write(manifest, index.to_string()).unwrap();
    assert_eq!(open().map_report(), Some(report));
    assert_eq!(open().summary(), content.summary());
}

#[test]
fn independent_opening_layer_reuses_the_embedded_world_map() {
    let root = Scratch::new();
    root.write("manifest.toml", "id='world.earth'\nversion='1.0.0'\napi_version=1\nformat=3\n[map]\nsource='earth-v1'\ndate='2020-01-01'\nseed=42");
    let layer = Scratch::new();
    layer.write("manifest.toml", "id='world.standard'\nversion='1.0.0'\napi_version=1\nformat=3\ndepends=['world.earth']\nopening='opening.json'");
    layer.write(
        "opening.json",
        fs::read(pack("world.base/opening.json")).unwrap(),
    );
    let first = Content::load(&[root.0.clone(), layer.0.clone()]).unwrap();
    let second = Content::load(&[layer.0.clone(), root.0.clone()]).unwrap();
    assert_eq!(first.opening.geography().unwrap().version, "earth-v1");
    assert_eq!(
        first.opening.geography().unwrap(),
        second.opening.geography().unwrap()
    );
    assert_eq!(first.opening.scenario(), second.opening.scenario());
    assert_eq!(first.opening.scenario().countries.len(), 242);
    assert_eq!(
        first
            .opening
            .profile()
            .sources
            .get("map/source")
            .map(String::as_str),
        Some("world.earth/earth-v1")
    );
    assert_eq!(
        first
            .opening
            .profile()
            .trace
            .as_ref()
            .unwrap()
            .definitions
            .get("regions/earth:r_gbr")
            .map(String::as_str),
        Some("world.standard/opening.json")
    );
}

#[test]
fn rejects_conflicting_openings_and_invalid_assignments() {
    let layer = Scratch::new();
    let spec = layer.manifest("format=3\ndepends=['world.base']\nopening='opening.json'");
    let error = Content::load(&[pack("world.base"), spec]).unwrap_err();
    assert!(error.contains("without map.opening"), "{error}");

    let src = pack("world.alternate");
    let original: Value =
        serde_json::from_slice(&fs::read(src.join("opening.json")).unwrap()).unwrap();
    layer.write(
        "manifest.toml",
        fs::read(src.join("manifest.toml")).unwrap(),
    );
    for (path, value, expected) in [
        ("/zones/1/regions/0", "earth:r_gbr", "repeated land region"),
        (
            "/zones/1/controller",
            "tide:missing",
            "unknown opening country",
        ),
        (
            "/fallback/administration",
            "tide:missing",
            "unknown administration",
        ),
    ] {
        let mut data = original.clone();
        *data.pointer_mut(path).unwrap() = Value::from(value);
        layer.write("opening.json", serde_json::to_vec(&data).unwrap());
        let error = Content::load(std::slice::from_ref(&layer.0)).unwrap_err();
        assert!(
            error.contains(expected) && error.contains("world.alternate/opening.json"),
            "{error}"
        );
    }
}

#[test]
fn alternate_world_uses_the_same_geography() {
    let a = Content::load(&[pack("world.base")]).unwrap();
    let b = Content::load(&[pack("world.alternate")]).unwrap();
    let ga = a.opening.geography().unwrap();
    let gb = b.opening.geography().unwrap();
    assert_eq!(ga.topology(), gb.topology());
    assert_ne!(ga.administration, gb.administration);
    let ra = a.map_report().unwrap();
    let rb = b.map_report().unwrap();
    assert_eq!(ra.signature.interaction, rb.signature.interaction);
    let place = rb
        .places
        .iter()
        .find(|p| p.region == "earth:r_fra")
        .unwrap();
    assert_eq!(place.base, "白帆湾");
    assert!(
        ra.places
            .iter()
            .any(|p| p.id == place.id && p.anchor == place.anchor && p.base != place.base)
    );
    assert_eq!(b.opening.scenario().days, 30);
    assert_eq!(b.opening.scenario().countries.len(), 2);
    assert_eq!(b.opening.scenario().start.to_string(), "2048-03-01");
    assert_eq!(
        b.country_flag("tide:north"),
        Some([0x235078, 0xffffff, 0x319599])
    );
    let row = &b.map_report().unwrap().opening.as_ref().unwrap().regions["earth:r_fra"];
    assert_eq!(row.owner, "tide:south");
    assert_eq!(row.controller, "tide:north");
    let tmp = Scratch::new();
    let out = tmp.0.join("bundle");
    b.export(&out).unwrap();
    assert_eq!(Content::load(&[out]).unwrap().opening, b.opening);
}

#[test]
fn only_embedded_world_or_frozen_compatibility_maps_are_accepted() {
    let tmp = Scratch::new();
    let spec = "format=2\n[map]\nsource='custom.json'\ndate='1939-09-01'\nseed=42";
    let paths = [tmp.manifest(spec)];
    assert!(
        load_packs(&paths)
            .unwrap_err()
            .contains("custom maps disabled")
    );
    tmp.manifest(&spec.replace("custom.json", "earth-v1"));
    tmp.write("earth.png", b"ignored");
    let c = load_packs(&paths).unwrap();
    assert_eq!(
        c.geography(),
        load_packs(&[pack("world.base")]).unwrap().geography()
    );
    assert_eq!(c.scenario().start.to_string(), "1939-09-01");
    tmp.write(
        "manifest.toml",
        fs::read(pack("sample.joint/manifest.toml")).unwrap(),
    );
    tmp.write("map.json", b"{}");
    assert!(
        load_packs(&paths)
            .unwrap_err()
            .contains("frozen compatibility")
    );
}

#[test]
fn map_and_ordinary_fields_share_dependencies_and_patch_provenance() {
    let tmp = Scratch::new();
    let extra = tmp.manifest("depends=['sample.joint@^1']\npatches='patch.json'");
    let root = pack("sample.joint");
    let base = load_packs(std::slice::from_ref(&root)).unwrap();
    let contract = &base.scenario().contracts[0];
    let patches = serde_json::json!([{"table":"contracts","id":contract.id,"field":"priority","value":contract.priority}]);
    tmp.write("patch.json", serde_json::to_vec(&patches).unwrap());
    let paths = [extra.clone(), root.clone()];
    assert!(
        load_packs(&paths)
            .unwrap_err()
            .contains("compatibility maps are frozen")
    );
    let c = game_content::validate_source_fixture(&paths).unwrap();
    assert_eq!(base.digest(), c.digest());
    assert_eq!(
        c.profile().sources[&format!("contracts/{}/priority", contract.id)],
        "custom"
    );
    let lock = &c.profile().packs;
    tmp.manifest("depends=['sample.joint@^1']\npatches='patch.json'\n");
    assert!(
        load_locked(&[extra.clone(), root.clone()], Some(lock))
            .unwrap_err()
            .contains("custom/manifest.toml")
    );
    tmp.write(
        "manifest.toml",
        "id='custom'\nversion='1.1.0'\napi_version=1\n",
    );
    assert!(
        load_locked(&[extra, root], Some(lock))
            .unwrap_err()
            .contains("locked version 1.0.0")
    );
}

#[test]
fn rejects_dual_roots_missing_dependencies_and_implicit_overwrites() {
    let tmp = Scratch::new();
    let north = pack("sample.northsea");
    for (paths, reason) in [
        (vec![north.clone(), pack("base")], "exactly one"),
        (
            vec![north.clone(), pack("sample.northsea/technology.toml")],
            "missing dependency",
        ),
        (
            vec![
                north.clone(),
                pack("sample.northsea/battle.toml"),
                pack("sample.northsea/army.toml"),
            ],
            "conflict map/roster",
        ),
        (
            vec![pack("sample.joint"), pack("sample.northsea")],
            "exactly one",
        ),
    ] {
        let error = load_packs(&paths).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
    for (spec, reason) in [
        ("army='x'", "format = 2"),
        ("format=4", "unsupported manifest"),
        ("format=3\nstyle='x'\npatches='y'", "appearance-only"),
        ("format=3\ncommands='orders.json'", "unknown field"),
        ("format=2\narmy='x'", "replace_units"),
        ("format=2\nstyle='x'\npatches='y'", "appearance-only"),
        ("format=2\nstyle='../x'", "unsafe relative path"),
        ("format=2\ncommands='orders.json'", "unknown field"),
        ("format=2\nsettings='room.json'", "unknown field"),
    ] {
        let error = load_packs(&[north.clone(), tmp.manifest(spec)]).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn style_only_pack_preserves_logic_lock_and_legacy_map_compatibility() {
    let late = pack("sample.northsea/late.toml");
    let c = Content::load(std::slice::from_ref(&late))
        .unwrap()
        .into_map()
        .unwrap();
    let styled = Content::load_locked(
        &[pack("sample.northsea/contrast.toml"), late],
        Some(&c.opening.profile().packs),
    )
    .unwrap()
    .into_map()
    .unwrap();
    let a = &c.atlas.signature;
    let b = &styled.atlas.signature;
    a.compatible(b).unwrap();
    assert_ne!(a.appearance, b.appearance);
    assert_eq!(styled.opening.profile().appearance.len(), 1);
    assert_eq!(
        a.scenario,
        "d0c013a35b72a5524b8425e213fa3c4d55e1009474aaf821136c3f847fd73ba5"
    );
    assert_ne!(
        a.scenario,
        load_packs(&[pack("sample.northsea")]).unwrap().digest()
    );
}

#[test]
fn rejects_conflicting_industry_initialization_and_reports_both_inputs() {
    let tmp = Scratch::new();
    let spec = tmp.manifest("extensions='extra.json'");
    tmp.write("extra.json", r#"{"funds":{"demo:a":1}}"#);
    let error = load_packs(&[spec, pack("sample.joint")]).unwrap_err();
    for item in ["funds", "sample.joint/joint.json", "custom/extra.json"] {
        assert!(error.contains(item), "{error}");
    }
}

#[test]
fn technology_and_roster_writes_are_attributed_to_their_input_layers() {
    let content = load_packs(&[
        pack("sample.northsea/technology.toml"),
        pack("sample.northsea"),
        pack("sample.northsea/battle.toml"),
    ])
    .unwrap();
    let origins = &content.profile().sources;
    assert_eq!(origins["map/roster"], "sample.battle/battle.json");
    assert_eq!(origins["map/sites"], "sample.technology/technology.json");
    assert!(
        origins
            .iter()
            .any(|(k, v)| k.starts_with("cells/") && v == "sample.technology")
    );
    assert!(
        origins
            .iter()
            .any(|(k, v)| k.starts_with("cells/") && v == "sample.northsea")
    );
}

#[test]
fn campaign_rejects_invalid_references_and_survives_offline_export() {
    let src = pack("world.corridor");
    let tmp = Scratch::new();
    for f in ["manifest.toml", "opening.json"] {
        tmp.write(f, fs::read(src.join(f)).unwrap());
    }
    let original: Value =
        serde_json::from_slice(&fs::read(src.join("campaign.json")).unwrap()).unwrap();
    for (key, value) in [
        ("/campaign/goals/0/deadline", Value::from(31)),
        ("/campaign/goals/0/required_days", Value::from(0)),
        ("/campaign/goals/0/region", Value::from("earth:missing")),
        ("/campaign/goals/0/country", Value::from("tide:missing")),
        (
            "/campaign/goals/1/id",
            original["campaign"]["goals"][0]["id"].clone(),
        ),
        (
            "/campaign/opponents/tide:west/repair_max_bp",
            Value::from(10001),
        ),
    ] {
        let mut copy = original.clone();
        *copy.pointer_mut(key).unwrap() = value;
        tmp.write("campaign.json", serde_json::to_vec(&copy).unwrap());
        let err = Content::load(std::slice::from_ref(&tmp.0)).unwrap_err();
        assert!(
            err.contains("invalid campaign objective") || err.contains("invalid opponent"),
            "{err}"
        );
    }
    let c = Content::load(&[src]).unwrap();
    let out = tmp.0.join("export");
    c.export(&out).unwrap();
    assert_eq!(Content::load(&[out]).unwrap().opening, c.opening);
}

#[test]
fn compact_rejects_invalid_clauses_and_cross_seat_dependencies() {
    let src = pack("world.compact");
    let tmp = Scratch::new();
    for name in ["manifest.toml", "opening.json"] {
        tmp.write(name, fs::read(src.join(name)).unwrap());
    }
    let original: Value =
        serde_json::from_slice(&fs::read(src.join("campaign.json")).unwrap()).unwrap();
    for (key, value) in [
        ("/campaign/pledges/0/due_day", Value::from(2)),
        ("/campaign/pledges/0/quantity", Value::from(61)),
        (
            "/campaign/pledges/1/requires",
            Value::from("world.compact:return"),
        ),
        ("/campaign/pledges/0/public", Value::from(false)),
        ("/campaign/pledges/0/supplier", Value::from("tide:west")),
        (
            "/campaign/goals/0/metric/all/0",
            Value::from("world.compact:union"),
        ),
        (
            "/campaign/goals/0/metric/all/1",
            Value::from("world.compact:out"),
        ),
        (
            "/campaign/goals/4/metric/any/1",
            Value::from("world.compact:south"),
        ),
        ("/campaign/goals/1/deadline", Value::from(6)),
        (
            "/campaign/opponents/tide:west/sites/earth:r_irl/repair_max_bp",
            Value::from(4001),
        ),
    ] {
        let mut data = original.clone();
        *data.pointer_mut(key).unwrap() = value;
        tmp.write("campaign.json", serde_json::to_vec(&data).unwrap());
        let e = Content::load(std::slice::from_ref(&tmp.0)).unwrap_err();
        assert!(
            e.contains("invalid campaign") || e.contains("invalid opponent"),
            "{key}: {e}"
        );
    }
    let c = Content::load(&[src]).unwrap();
    let out = tmp.0.join("bundle");
    c.export(&out).unwrap();
    assert_eq!(Content::load(&[out]).unwrap().opening, c.opening);
}
