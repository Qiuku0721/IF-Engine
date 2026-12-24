use super::{Content, Scratch, pack};
use game_content::mods::{self, Catalog};
use std::{fs, path::Path};

fn catalog() -> Catalog {
    Catalog::discover(&pack("")).unwrap()
}

#[test]
fn alternate_manifest_exports_only_its_inputs_and_preserves_the_north_sea_opening() {
    let path = pack("sample.northsea/channel.toml");
    let project = catalog().project(&path).unwrap();
    let out = Scratch::new();
    assert!(
        project
            .profile
            .copy_project(path.parent().unwrap(), &out.0)
            .is_err()
    );
    let manifest = project.profile.copy_project(&path, &out.0).unwrap();
    assert_eq!(manifest, out.0.join("channel.toml"));
    assert_eq!(fs::read_dir(&out.0).unwrap().count(), 5);
    assert!(!out.0.join("manifest.toml").exists());
    let copy = Catalog::default().project(&manifest).unwrap();
    assert_eq!(project.profile, copy.profile);
    assert_eq!(copy.profile.order, ["official.channel"]);
    let old = Content::load(&[
        pack("sample.northsea"),
        pack("sample.northsea/battle.toml"),
        pack("sample.northsea/technology.toml"),
    ])
    .unwrap();
    let migrated = &copy.content.opening;
    assert_eq!(old.opening.scenario(), migrated.scenario());
    assert_eq!(old.opening.geography(), migrated.geography());
    assert_eq!(old.opening.army(), migrated.army());
    assert_eq!(old.opening.battle(), migrated.battle());
    assert_eq!(old.opening.technology(), migrated.technology());
    assert_ne!(old.opening.digest(), migrated.digest());
    assert!(migrated.extensions().rules.is_some());
}

#[test]
fn islands_are_a_standalone_map_with_their_own_object_keys() {
    let c = Catalog::default().project(&pack("ember.isles")).unwrap();
    assert_eq!(c.profile.order, ["ember.isles"]);
    let map = c.content.into_map().unwrap();
    assert!(map.report.warnings.is_empty());
    assert_eq!(map.atlas.raster.size, [240, 156]);
    assert_eq!(map.opening.scenario().countries.len(), 3);
    assert_eq!(map.opening.scenario().regions.len(), 5);
    let data = serde_json::to_string(&(&map.opening, &map.atlas)).unwrap();
    for prefix in ["ns:", "demo:", "base:", "sample.", "official."] {
        assert!(!data.contains(prefix), "unexpected reference to {prefix}");
    }
}

#[test]
fn explicit_project_pins_its_own_bytes_and_detects_export_drift() {
    let draft = Scratch::new();
    let out = Scratch::new();
    draft.write(
        "manifest.toml",
        fs::read(pack("sample.harvest/manifest.toml")).unwrap(),
    );
    draft.write("rules.json", "[]");
    draft.write("private.txt", "notes");
    let copy = catalog().project(&draft.0).unwrap();
    let installed = catalog().resolve(&ids(&["sample.harvest"])).unwrap();
    assert_ne!(copy.profile.scenario, installed.profile.scenario);
    copy.profile.copy_project(&draft.0, &out.0).unwrap();
    assert!(!out.0.join("private.txt").exists());
    assert_eq!(copy.profile, catalog().project(&out.0).unwrap().profile);
    draft.write("rules.json", "[ ]");
    let stale = Scratch::new();
    let why = copy.profile.copy_project(&draft.0, &stale.0).unwrap_err();
    assert!(why.contains("rules.json changed during export"), "{why}");
}
fn ids(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| s.to_string()).collect()
}
fn install(root: &Path, folder: &str, id: &str, version: u8, fields: &str) {
    let path = root.join(folder);
    fs::create_dir(&path).unwrap();
    fs::write(
        path.join("manifest.toml"),
        format!("id='{id}'\nversion='{version}.0.0'\napi_version=1\n{fields}\n"),
    )
    .unwrap();
    if id == "base" {
        fs::copy(pack("base/scenario.json"), path.join("scenario.json")).unwrap();
    }
}

#[test]
fn closures_are_stable_and_optional_edges_do_not_activate() {
    let c = catalog();
    assert!(c.errors.is_empty(), "{:?}", c.errors);
    let cabinet = c.resolve(&ids(&["sample.cabinet"])).unwrap();
    assert_eq!(cabinet.profile.order, ["base", "sample.cabinet"]);
    let both = c
        .edit(&cabinet.profile, &ids(&["+sample.harvest"]))
        .unwrap();
    assert_eq!(
        both.profile.order,
        ["base", "sample.harvest", "sample.cabinet"]
    );
    assert_eq!(
        both.profile,
        c.resolve(&ids(&["sample.harvest", "sample.cabinet"]))
            .unwrap()
            .profile
    );
    assert_eq!(
        cabinet.profile,
        c.edit(&both.profile, &ids(&["-sample.harvest"]))
            .unwrap()
            .profile
    );
    let freight = c.resolve(&ids(&["sample.freight", "base"])).unwrap();
    assert_eq!(
        freight.profile.order,
        ["base", "sample.factory", "sample.freight"]
    );
    let err = c
        .edit(&freight.profile, &ids(&["-sample.factory"]))
        .unwrap_err();
    assert!(
        err.contains("sample.freight/manifest.toml requires sample.factory"),
        "{err}"
    );
    assert_eq!(
        c.edit(&freight.profile, &ids(&["-sample.freight"]))
            .unwrap()
            .profile
            .order,
        ["base"]
    );
}

#[test]
fn alternate_manifest_and_date_are_explicit_and_locked() {
    let c = catalog();
    let issue = c.resolve(&ids(&["sample.northsea"])).unwrap_err();
    assert!(issue.contains("sample.northsea#late.toml") && issue.contains("#manifest.toml"));
    let early = c.resolve(&ids(&["sample.northsea#manifest.toml"])).unwrap();
    let late = c
        .resolve(&ids(&[
            "sample.northsea@1.0.0#late.toml",
            "sample.contrast",
        ]))
        .unwrap();
    assert_ne!(early.profile.scenario, late.profile.scenario);
    assert_eq!(late.profile.manifests["sample.northsea"], "late.toml");
    c.verify(&late.profile).unwrap();
    assert_eq!(
        late.content.summary(),
        Content::load(&[
            pack("sample.northsea/late.toml"),
            pack("sample.northsea/contrast.toml")
        ])
        .unwrap()
        .summary()
    );
}

#[test]
fn legacy_extension_collision_names_both_providers() {
    let err = catalog()
        .resolve(&ids(&["sample.factory", "sample.engineering"]))
        .unwrap_err();
    assert!(
        err.contains("sample.factory/economy.json") && err.contains("sample.engineering/"),
        "{err}"
    );
}

#[test]
fn conflict_reports_both_writers_values_and_a_repair() {
    let c = catalog();
    let first = c.resolve(&ids(&["sample.express"])).unwrap();
    let err = c
        .edit(&first.profile, &ids(&["+sample.local"]))
        .unwrap_err();
    for part in [
        "sample.express/patches.json",
        "sample.local/patches.json",
        "lanes/base:mill>base:port/capacity",
        "90",
        "40",
        "disable",
        "replaces",
    ] {
        assert!(err.contains(part), "{err}");
    }
    let fixed = c
        .edit(&first.profile, &ids(&["+sample.local", "-sample.express"]))
        .unwrap();
    assert_eq!(fixed.content.opening.scenario().lanes[0].capacity, 40);
    assert_eq!(first.content.opening.scenario().lanes[0].capacity, 90);
}

#[test]
fn version_backtracking_drops_dependencies_from_rejected_branches() {
    let root = Scratch::new();
    install(&root.0, "base", "base", 1, "scenario='scenario.json'");
    install(&root.0, "old", "addon", 1, "depends=['base']");
    install(&root.0, "new", "addon", 2, "depends=['extra','base']");
    install(&root.0, "extra", "extra", 1, "");
    install(&root.0, "other", "other", 1, "conflicts=['addon@^2']");
    install(&root.0, "optional", "optional", 1, "optional=['addon@^1']");
    let c = Catalog::discover(&root.0).unwrap();
    for other in ["other", "optional"] {
        let result = c.resolve(&ids(&["addon", other])).unwrap();
        assert_eq!(result.profile.order, ["base", "addon", other]);
        assert_eq!(result.profile.packs[1].version, "1.0.0");
    }
    assert!(
        c.resolve(&ids(&["addon@2.0.0", "other"]))
            .unwrap_err()
            .contains("other conflicts with addon@^2")
    );
    assert_eq!(
        c.resolve(&ids(&["addon"])).unwrap().profile.order,
        ["base", "extra", "addon"]
    );
}

#[test]
fn missing_cycles_duplicates_and_unrelated_invalid_manifests() {
    let root = Scratch::new();
    install(&root.0, "base", "base", 1, "scenario='scenario.json'");
    install(&root.0, "a", "a", 1, "depends=['b','base']");
    install(&root.0, "b", "b", 1, "depends=['a']");
    install(&root.0, "broken", "broken", 1, "depends=['missing@^2']");
    install(&root.0, "bad", "bad", 1, "unknown=3");
    for f in ["one", "two"] {
        install(&root.0, f, "twice", 1, "");
    }
    let c = Catalog::discover(&root.0).unwrap();
    assert_eq!(c.errors.len(), 1);
    c.resolve(&ids(&["base"])).unwrap();
    for (input, expected) in [
        ("a", "cyclic"),
        ("broken", "broken/manifest.toml requires missing@^2"),
        ("twice", "duplicate"),
        ("base@2.0.0", "base@2.0.0"),
        ("base#../bad.toml", "expected ID"),
    ] {
        let err = c.resolve(&ids(&[input])).unwrap_err();
        assert!(err.contains(expected), "{err}");
    }
}

#[test]
fn appearance_cannot_select_downgrade_or_add_logic() {
    let root = Scratch::new();
    for version in [1, 2] {
        install(
            &root.0,
            &version.to_string(),
            "base",
            version,
            "scenario='scenario.json'",
        );
    }
    install(
        &root.0,
        "skin",
        "skin",
        1,
        "format=3\nresources='ui.json'\ndepends=['base@^1']",
    );
    root.write("skin/ui.json", "{}");
    let c = Catalog::discover(&root.0).unwrap();
    assert!(
        c.resolve(&ids(&["base", "skin"]))
            .unwrap_err()
            .contains("requires base@^1, found 2.0.0")
    );
    c.resolve(&ids(&["base@1.0.0", "skin"])).unwrap();
    let e = catalog()
        .resolve(&ids(&["base", "sample.dusk"]))
        .unwrap_err();
    assert!(e.contains("enable logic pack sample.relief"), "{e}");
}

#[test]
fn edit_keeps_exact_versions_update_is_separate_and_old_snapshot_is_offline() {
    let root = Scratch::new();
    let store = Scratch::new();
    install(&root.0, "old", "base", 1, "scenario='scenario.json'");
    install(&root.0, "skin", "skin", 1, "format=3\nresources='ui.json'");
    root.write("skin/ui.json", "{}");
    let first = Catalog::discover(&root.0)
        .unwrap()
        .resolve(&ids(&["base"]))
        .unwrap();
    first.save(&store.0, "old").unwrap();
    install(&root.0, "new", "base", 2, "scenario='scenario.json'");
    let c = Catalog::discover(&root.0).unwrap();
    let retained = c.edit(&first.profile, &ids(&["+skin"])).unwrap();
    assert_eq!(retained.profile.packs, first.profile.packs);
    let newer = c.update(&first.profile).unwrap();
    assert_eq!(newer.profile.packs[0].version, "2.0.0");
    newer.save(&store.0, "new").unwrap();
    assert!(newer.save(&store.0, "old").is_err());
    assert!(newer.save(&store.0, "../out").is_err());
    assert_eq!(mods::list(&store.0).unwrap(), ["new", "old"]);
    assert!(mods::active(&store.0).is_err());
    drop(root);
    for (id, expected) in [("old", &first), ("new", &newer), ("old", &first)] {
        mods::switch(&store.0, id).unwrap();
        assert_eq!(mods::active(&store.0).unwrap(), id);
        assert_eq!(
            Content::load(std::slice::from_ref(&store.0))
                .unwrap()
                .summary(),
            expected.content.summary()
        );
    }
}

#[test]
fn drift_detected_for_both_locks_and_failed_switch_preserves_selection() {
    let root = Scratch::new();
    let store = Scratch::new();
    install(&root.0, "base", "base", 1, "scenario='scenario.json'");
    install(&root.0, "skin", "skin", 1, "format=3\nresources='ui.json'");
    root.write("skin/ui.json", "{}");
    let c = Catalog::discover(&root.0).unwrap();
    let plain = c.resolve(&ids(&["base"])).unwrap();
    let skin = c.edit(&plain.profile, &ids(&["+skin"])).unwrap();
    plain.save(&store.0, "plain").unwrap();
    skin.save(&store.0, "skin").unwrap();
    mods::switch(&store.0, "plain").unwrap();
    root.write("skin/ui.json", "{} ");
    assert!(
        c.verify(&skin.profile)
            .unwrap_err()
            .contains("skin/ui.json")
    );
    let data = fs::read_to_string(pack("base/scenario.json")).unwrap();
    root.write("base/scenario.json", format!("{data}\n"));
    assert!(
        c.verify(&plain.profile)
            .unwrap_err()
            .contains("base/scenario.json")
    );
    store.write("set-skin/profile.mods", "{}");
    for id in ["skin", "absent", "../other"] {
        assert!(mods::switch(&store.0, id).is_err());
    }
    assert_eq!(mods::active(&store.0).unwrap(), "plain");
    store.write("set-plain/bundle/content.json", "{}");
    assert!(mods::load(&store.0).unwrap_err().contains("checksum"));
    store.write("active.mods", r#""../unsafe""#);
    assert!(
        mods::load(&store.0)
            .unwrap_err()
            .contains("invalid profile name")
    );
}
