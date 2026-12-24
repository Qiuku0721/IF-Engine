use super::{Scratch, pack};
use game_content::{Content, load_packs, locale_tag};
use std::fs;

#[test]
fn standalone_resources_survive_both_opening_kinds_and_reject_altered_blobs() {
    for root in ["base", "sample.joint"] {
        let tmp = Scratch::new();
        let opening = load_packs(&[pack(root)]).unwrap();
        let mut paths = [pack(root), pack("sample.bulletin")];
        let source = Content::load_locked(&paths, Some(&opening.profile().packs)).unwrap();
        assert_eq!(source.opening.digest(), opening.digest());
        assert_eq!(source.opening.profile().trace, opening.profile().trace);
        paths.reverse();
        assert_eq!(source.summary(), Content::load(&paths).unwrap().summary());
        let bundle = tmp.0.join("offline");
        source.export(&bundle).unwrap();
        let open = || Content::load(std::slice::from_ref(&bundle));
        assert_eq!(open().unwrap().opening, source.opening);
        let hash = &source.opening.profile().appearance[0].files["port.png"];
        let file = format!("ui-{hash}");
        fs::write(bundle.join(&file), b"bad").unwrap();
        assert!(open().unwrap_err().contains(&file));
        let index = bundle.join("manifest.json");
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
        manifest["files"][&file] = blake3::hash(b"bad").to_hex().to_string().into();
        fs::write(index, serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert!(open().unwrap_err().contains("changed resource"));
    }
}

#[test]
fn locale_falls_back_per_key_and_tracks_translation_overrides() {
    let tmp = Scratch::new();
    let m = tmp.manifest("format=3\ndepends=['sample.bulletin']\nresources='ui.json'");
    let paths = [pack("base"), m, pack("sample.bulletin")];
    tmp.write("gb.json", r#"{"base:mill":"Factory"}"#);
    tmp.write("en.json", r#"{"base:vale":"Valley"}"#);
    tmp.write("ui.json", r#"{"locales":{"en":"en.json"}}"#);
    let err = load_packs(&paths).unwrap_err();
    assert!(err.contains("sample.bulletin/en.json") && err.contains("custom/en.json"));
    tmp.write("ui.json",r#"{"locales":{"en":"en.json","en-GB":"gb.json"},"replaces":{"locales/en/base:vale":"sample.bulletin"}}"#);
    let c = load_packs(&paths).unwrap();
    let ui = &c.profile().resources;
    let tag = locale_tag("EN-gb").unwrap();
    assert_eq!(ui.text(&tag, "base:mill", ""), "Factory");
    assert_eq!(ui.text(&tag, "base:vale", ""), "Valley");
    assert_eq!(ui.text("fr", "base:mill", ""), "磨坊区");
    assert_eq!(ui.text("fr", "base:unknown", "Original"), "Original");
    assert_eq!(ui.sources["locales/en/base:vale"], "custom/en.json");
    assert!(locale_tag("-en").is_err());
}

#[test]
fn resources_cannot_mutate_logic_or_read_arbitrary_fields() {
    let tmp = Scratch::new();
    for (spec, reason) in [
        ("format=2", "format = 3"),
        ("format=3\nextensions='bad'", "appearance-only"),
        ("format=3\nstyle='bad'", "separate"),
        ("format=3\nscenario='bad'", "appearance-only"),
    ] {
        let m = tmp.manifest(&format!("{spec}\nresources='ui.json'"));
        assert!(load_packs(&[pack("base"), m]).unwrap_err().contains(reason));
    }
    let m = tmp.manifest("format=3\nresources='ui.json'");
    tmp.write("bad.png", "x");
    tmp.write(
        "big.png",
        fs::read(pack("sample.bulletin/port.png")).unwrap(),
    );
    tmp.write("en.json", r#"{"mod:key":"One","mod:key":"Two"}"#);
    for (data, reason) in [
        (r#"{"images":{"mod:key":"../bad.png"}}"#, "unsafe relative"),
        (r#"{"images":{"mod:key":"bad.png"}}"#, "bad.png"),
        (r#"{"icons":{"mod:key":"big.png"}}"#, "256x256"),
        (r#"{"locales":{"en":"en.json"}}"#, "duplicate JSON"),
        (r#"{"locales":{"en_US":"en.json"}}"#, "invalid locale"),
        (
            r#"{"panels":{"mod:key":{"title":"mod:absent"}}}"#,
            "missing text",
        ),
        (
            r#"{"panels":{"mod:key":{"title":"ui:map","icon":"mod:absent"}}}"#,
            "missing icon",
        ),
        (
            r#"{"panels":{"mod:key":{"title":"ui:map","image":"mod:absent"}}}"#,
            "missing image",
        ),
        (
            r#"{"panels":{"mod:key":{"title":"ui:map","command":"step"}}}"#,
            "unknown field",
        ),
        (
            r#"{"panels":{"mod:key":{"title":"ui:map","rows":[{"label":"ui:map","value":"opponent"}]}}}"#,
            "unknown variant",
        ),
        (
            r#"{"replaces":{"images/mod:key":"other"}}"#,
            "unused replaces",
        ),
    ] {
        tmp.write("ui.json", data);
        let err = load_packs(&[pack("base"), pack("sample.bulletin"), m.clone()]).unwrap_err();
        assert!(err.contains(reason), "{err}");
    }
}

#[test]
fn appearance_does_not_negotiate_a_different_logic_version() {
    let tmp = Scratch::new();
    let version = |v: &str| {
        tmp.write(
            v,
            format!(
                "id='addon'\nversion='{}.0.0'\napi_version=1",
                v.chars().next().unwrap()
            ),
        )
    };
    let a = version("1.toml");
    let b = version("2.toml");
    let m = tmp.manifest("format=3\nresources='ui.json'\ndepends=['addon@^1']");
    tmp.write("ui.json", "{}");
    let err = load_packs(&[pack("base"), a, b, m.clone()]).unwrap_err();
    assert!(err.contains("requires addon@^1"), "{err}");
    let logic = tmp.write(
        "other.toml",
        "id='other'\nversion='1.0.0'\napi_version=1\noptional=['custom']",
    );
    let err = load_packs(&[pack("base"), logic, m, version("1.toml")]).unwrap_err();
    assert!(err.contains("cannot depend on appearance"));
}
