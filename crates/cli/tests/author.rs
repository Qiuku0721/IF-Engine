use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};

struct Project(PathBuf);
impl Project {
    fn new(template: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "workserver 作者 {}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let p = Self(dir);
        p.run(&["new", template, "test.local", "draft"]);
        p
    }
    fn output(&self, args: &[&str], success: bool) -> String {
        let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let result = Command::new(env!("CARGO_BIN_EXE_game-cli"))
            .current_dir(&self.0)
            .arg("author")
            .args(args.iter().map(|a| {
                if *a == "packs" {
                    packs.to_str().unwrap()
                } else {
                    *a
                }
            }))
            .output()
            .unwrap();
        assert_eq!(result.status.success(), success, "{args:?}: {result:?}");
        String::from_utf8(if success {
            result.stdout
        } else {
            result.stderr
        })
        .unwrap()
    }
    fn run(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.output(args, true)).unwrap()
    }
    fn edit(&self, change: impl FnOnce(&mut Value)) {
        let path = self.0.join("draft/events.json");
        let mut input = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        change(&mut input);
        fs::write(path, serde_json::to_vec_pretty(&input).unwrap()).unwrap();
    }
    fn preview(&self) -> Value {
        self.run(&["preview", "packs", "draft", "test.local:supply", "2", "out"])["preview"].take()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn author_rejects_schematic_projects_and_replacement_maps() {
    let p = Project::new("mill");
    let manifest = p.0.join("draft/manifest.toml");
    for (body, reason) in [
        ("depends=['base']", "world.base"),
        (
            "[map]\nsource='map.json'\ndate='2020-01-01'\nseed=42",
            "custom maps disabled",
        ),
        ("depends=['sample.joint']", "compatibility maps are frozen"),
    ] {
        fs::write(
            &manifest,
            format!("format=3\nid='test.local'\nversion='1.0.0'\napi_version=1\n{body}\n"),
        )
        .unwrap();
        let message = p.output(&["export", "packs", "draft", "out"], false);
        assert!(message.contains(reason), "{message}");
        assert!(!p.0.join("out").exists());
    }
}

#[test]
fn mill_branches_restore_the_same_trigger_and_replay_to_day_three() {
    let p = Project::new("mill");
    let preview = p.preview();
    assert_eq!(preview["initial"]["tick"], 25);
    assert_eq!(preview["diagnostic"]["values"][0]["value"], 201);
    let options = &preview["branches"];
    assert_eq!(options[0]["result"]["industry"]["stock"], 421);
    assert_eq!(options[1]["result"]["industry"]["stock"], 501);
    assert_ne!(options[0]["world"], options[1]["world"]);
    p.run(&["test", "packs", "draft", "1", "day"]);
    assert_eq!(
        fs::read(p.0.join("day/test.json")).unwrap(),
        fs::read(p.0.join("out/before.json")).unwrap()
    );
}

#[test]
fn harbor_uses_real_production_and_skips_an_unaffordable_third_choice() {
    let p = Project::new("harbor");
    p.edit(|v| {
        let opts = v["rules"]["events"][0]["options"].as_array_mut().unwrap();
        let mut extra = opts[0].clone();
        extra["id"] = json!("test.local:unaffordable");
        extra["effects"][0]["delta"] = json!(-99999);
        opts.push(extra);
    });
    let preview = p.preview();
    let options = &preview["branches"];
    assert_eq!(options[1]["result"]["industry"]["last_output"], 150);
    assert_eq!(options[2]["skipped"], "insufficient event materials");
    assert!(!p.0.join("out/branch-2.json").exists());
}

#[test]
fn unmet_stock_condition_reports_values_without_fabricating_a_choice() {
    let p = Project::new("mill");
    p.edit(|v| v["rules"]["events"][0]["when"]["value"] = json!(5000));
    let preview = p.preview();
    assert_eq!(preview["branches"], json!([]));
    assert_eq!(preview["diagnostic"]["reason"], "conditions not met");
    assert_eq!(preview["diagnostic"]["values"][0]["value"], 201);
    assert!(!p.0.join("out/pending.json").exists());
}

#[test]
fn shared_validation_locates_the_event_option_and_invalid_reference() {
    let p = Project::new("mill");
    p.edit(|v| {
        v["rules"]["events"][0]["options"][0]["effects"][0]["resource"] = json!("base:missing")
    });
    for command in [
        &["check", "packs", "draft"][..],
        &["export", "packs", "draft", "out"],
    ] {
        let why = p.output(command, false);
        for field in [
            "test.local/events.json",
            "test.local:supply",
            "test.local:grant",
            "effects",
            "base:missing",
        ] {
            assert!(why.contains(field), "{why}");
        }
    }
    assert!(!p.0.join("out").exists());
}

#[test]
fn malformed_inputs_report_coordinates_and_duplicate_keys() {
    let p = Project::new("mill");
    p.edit(|v| v["rules"]["events"][0]["days"] = json!("wrong"));
    let why = p.output(&["check", "packs", "draft"], false);
    assert!(why.contains("line ") && why.contains("column "), "{why}");
    fs::write(
        p.0.join("draft/events.json"),
        r#"{"rules":null,"rules":null}"#,
    )
    .unwrap();
    let why = p.output(&["check", "packs", "draft"], false);
    assert!(why.contains("duplicate JSON key rules"), "{why}");
}

#[test]
fn failed_publish_does_not_replace_files_or_leave_a_partial_pack() {
    let p = Project::new("mill");
    p.output(&["new", "mill", "../oops", "bad"], false);
    p.output(
        &[
            "preview",
            "packs",
            "draft",
            "test.local:missing",
            "2",
            "bad",
        ],
        false,
    );
    p.output(&["test", "packs", "draft", "91", "bad"], false);
    assert!(!p.0.join("bad").exists());
    let report = p.run(&["export", "packs", "draft", "out"]);
    p.output(&["export", "packs", "draft", "out"], false);
    assert_eq!(p.run(&["check", "packs", "out"])["lock"], report["lock"]);
    assert_eq!(fs::read_dir(&p.0).unwrap().count(), 2);
}
