use game_content::{load_locked, load_packs};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let parent = std::env::temp_dir().join(format!(
            "game-packs-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&parent).unwrap();
        Self(parent)
    }
    fn pack(&self, id: &str, version: &str, spec: &str) -> PathBuf {
        let root = self.0.join(format!("{id}-{version}"));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("manifest.toml"),
            format!("id='{id}'\nversion='{version}'\napi_version=1\n{spec}\n"),
        )
        .unwrap();
        root
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/base")
}

#[test]
fn independent_rule_packs_merge_stably_and_cannot_write_foreign_variables() {
    let tmp = Sandbox::new();
    let make = |id: &str| {
        let path = tmp.pack(id, "1.0.0", "depends=['base']\nextensions='rules.json'");
        let data = serde_json::json!({"rules":{"narrative_limit":5,"narrative_gap_days":10,"variables":{format!("{id}:count"):0},"events":[{
            "id":format!("{id}:event"),"root":format!("{id}:root"),"title":"Independent rule","region":"base:mill","hook":"day_start","kind":"automatic","days":[1,8],"every_days":1,"cooldown_days":1,"max_fires":1,"priority":10,"lifetime_days":3,"when":{"type":"always"},"effects":[{"type":"variable","key":format!("{id}:count"),"delta":1}]}]}});
        fs::write(path.join("rules.json"), serde_json::to_vec(&data).unwrap()).unwrap();
        path
    };
    let a = make("rulea");
    let b = make("ruleb");
    let first = load_packs(&[a.clone(), base(), b.clone()]).unwrap();
    let other = load_packs(&[b.clone(), a.clone(), base()]).unwrap();
    assert_eq!(first.digest(), other.digest());
    assert_eq!(first.extensions().rules.as_ref().unwrap().events.len(), 2);
    let path = a.join("rules.json");
    let text = fs::read_to_string(&path)
        .unwrap()
        .replace("rulea:count", "ruleb:count");
    fs::write(path, text).unwrap();
    assert!(load_packs(&[a, base(), b]).is_err());
}

#[test]
fn compatible_version_and_lock_do_not_depend_on_discovery_order() {
    let tmp = Sandbox::new();
    let low = tmp.pack("addon", "1.2.0", "depends=['base']");
    let high = tmp.pack("addon", "2.0.0", "depends=['base']");
    let client = tmp.pack(
        "feature",
        "1.0.0",
        "depends=['addon@^1.0']\noptional=['cosmetic']\nconflicts=['addon@>=2']",
    );
    let old = load_packs(&[low.clone(), base()]).unwrap();
    let paths = [high.clone(), base(), low.clone()];
    assert_eq!(
        load_packs(&paths).unwrap().profile().packs[1].version,
        "2.0.0"
    );
    let pinned = load_locked(&paths, Some(&old.profile().packs)).unwrap();
    assert_eq!(old.profile(), pinned.profile());
    let mut all = vec![client.clone(), low, base(), high.clone()];
    let v = load_packs(&all).unwrap();
    assert_eq!(v.profile().packs[1].version, "1.2.0");
    all.reverse();
    assert_eq!(v.profile(), load_packs(&all).unwrap().profile());
    assert!(
        load_packs(&[client, high, base()])
            .unwrap_err()
            .contains("requires")
    );
}

#[test]
fn conflicting_writes_require_explicit_author_resolution() {
    let tmp = Sandbox::new();
    let first = tmp.pack("mod1", "1.0.0", "depends=['base']\npatches='data.json'");
    let second = tmp.pack("mod2", "1.0.0", "depends=['mod1']\npatches='data.json'");
    let patch = r#"[{"table":"cells","id":"base:mill","field":"base_output","value":90}]"#;
    fs::write(first.join("data.json"), patch).unwrap();
    fs::write(second.join("data.json"), patch.replace("90", "120")).unwrap();
    let paths = [second.clone(), base(), first];
    let err = load_packs(&paths).unwrap_err();
    for key in ["base:mill", "mod1", "mod2", "90", "120", "replaces"] {
        assert!(err.contains(key), "{err}");
    }
    let data = patch.replace("90", r#"120,"replaces":"mod1""#);
    fs::write(second.join("data.json"), &data).unwrap();
    let c = load_packs(&paths).unwrap();
    assert_eq!(c.scenario().cells[0].base_output, 120);
    assert_eq!(c.profile().sources["cells/base:mill/base_output"], "mod2");
    fs::write(second.join("data.json"), data + " ").unwrap();
    assert_eq!(load_packs(&paths).unwrap().digest(), c.digest());
    assert!(
        load_locked(&paths, Some(&c.profile().packs))
            .unwrap_err()
            .contains("mod2/data.json")
    );
}

#[test]
fn rejects_bad_namespace_cycles_conflicts_and_paths() {
    let tmp = Sandbox::new();
    let a = tmp.pack("aaa", "1.0.0", "depends=['bbb']");
    let b = tmp.pack("bbb", "1.0.0", "depends=['aaa']");
    assert!(load_packs(&[base(), a, b]).unwrap_err().contains("cyclic"));
    let c = tmp.pack("ccc", "1.0.0", "depends=['base']\nconflicts=['base@^0.1']");
    assert!(load_packs(&[base(), c]).unwrap_err().contains("conflicts"));
    let d = tmp.pack("ddd", "1.0.0", "depends=['base']\npatches='../other.json'");
    assert!(load_packs(&[base(), d]).unwrap_err().contains("unsafe"));
    let e = tmp.pack("eee", "1.0.0", "depends=['base']\ndefinitions='add.json'");
    fs::write(e.join("add.json"), r#"{"countries":["other:country"]}"#).unwrap();
    assert!(
        load_packs(&[base(), e.clone()])
            .unwrap_err()
            .contains("namespace")
    );
    fs::write(e.join("add.json"), r#"{"countries":["eee:country"]}"#).unwrap();
    assert_eq!(
        load_packs(&[base(), e]).unwrap().scenario().countries.len(),
        4
    );
    let f = tmp.pack("fff", "oops", "depends=['base']");
    assert!(load_packs(&[base(), f]).unwrap_err().contains("version"));
}

#[test]
fn multi_resource_patch_keeps_provenance_and_never_guesses() {
    let tmp = Sandbox::new();
    let prior = tmp.pack("early", "1.0.0", "depends=['base']\npatches='data.json'");
    let factory = base().parent().unwrap().join("sample.factory");
    let later = tmp.pack(
        "later",
        "1.0.0",
        "depends=['sample.factory']\npatches='data.json'",
    );
    let patch = r#"[{"table":"cells","id":"base:mill","field":"opening","value":17}]"#;
    fs::write(prior.join("data.json"), patch).unwrap();
    fs::write(later.join("data.json"), patch).unwrap();
    let paths = [base(), factory, prior, later.clone()];
    assert!(load_packs(&paths).unwrap_err().contains("ambiguous"));
    fs::write(
        later.join("data.json"),
        patch.replace("base:mill", "base:mill@base:grain"),
    )
    .unwrap();
    assert!(load_packs(&paths).unwrap_err().contains("conflict"));
    fs::write(
        later.join("data.json"),
        patch
            .replace("base:mill", "base:mill@sample.factory:metal")
            .replace("17", "21"),
    )
    .unwrap();
    let result = load_packs(&paths).unwrap();
    assert_eq!(
        result.profile().sources["cells/base:mill@base:grain/opening"],
        "early"
    );
    assert_eq!(
        result.profile().sources["cells/base:mill@sample.factory:metal/opening"],
        "later"
    );
    let quantity = |k: &str| {
        result
            .scenario()
            .cells
            .iter()
            .find(|c| c.resource == k)
            .unwrap()
            .opening
    };
    assert_eq!(
        (quantity("base:grain"), quantity("sample.factory:metal")),
        (17, 21)
    );
}
