use super::{Content, Scratch, Value, fs, load_locked, load_packs, pack};
use serde_json::json;
use std::path::PathBuf;

fn foundry() -> Vec<PathBuf> {
    [
        "sample.balance",
        "sample.joint/population.toml",
        "sample.joint",
        "sample.diplomacy",
        "sample.foundry",
    ]
    .map(pack)
    .to_vec()
}

fn custom(tmp: &Scratch, base: &str, defs: Value, patches: Value) -> PathBuf {
    tmp.write("data.json", defs.to_string());
    tmp.write("patch.json", patches.to_string());
    tmp.manifest(&format!(
        "format=3\ndepends=['{base}']\ndefinitions='data.json'\npatches='patch.json'"
    ))
}

fn rejected(paths: &[PathBuf], words: &[&str]) {
    let e = load_packs(paths).unwrap_err();
    for word in words {
        assert!(e.contains(word), "missing {word} in {e}");
    }
}

#[test]
fn repeated_json_keys_cannot_erase_an_earlier_definition() {
    let tmp = Scratch::new();
    let paths = [
        pack("sample.joint"),
        custom(&tmp, "sample.joint", json!({}), json!([])),
    ];
    for text in [
        r#"{"economy.lines":[],"economy.lines":[]}"#,
        r#"{"economy.lines":[{"id":"custom:a","id":"custom:b"}]}"#,
    ] {
        tmp.write("data.json", text);
        rejected(&paths, &["custom/data.json", "duplicate JSON key"]);
    }
}

#[test]
fn common_history_follows_a_cell_when_a_second_resource_qualifies_its_key() {
    let tmp = Scratch::new();
    let paths = [
        pack("base"),
        pack("sample.factory"),
        custom(
            &tmp,
            "base",
            json!({}),
            json!([
                {"table":"cells","id":"base:mill","field":"opening","value":17}
            ]),
        ),
    ];
    let c = game_content::validate_source_fixture(&paths).unwrap();
    let trace = c.profile().trace.as_ref().unwrap();
    assert_eq!(
        trace.changes["cells/base:mill@base:grain/opening"][0].after,
        17
    );
    assert!(!trace.changes.contains_key("cells/base:mill/opening"));
}

#[test]
fn seven_systems_retain_order_and_full_source_chain_after_export() {
    let tmp = Scratch::new();
    let mut paths = foundry();
    let result = Content::load(&paths).unwrap();
    let c = &result.opening;
    paths.reverse();
    assert_eq!(&load_packs(&paths).unwrap(), c);
    let x = c.extensions();
    let tech = c.technology().unwrap();
    assert_eq!(tech.models["sample.foundry:radio"].training_hours, 12);
    assert_eq!(tech.project("sample.foundry:relay").unwrap().cost, 14);
    assert_eq!(
        x.engineering
            .as_ref()
            .unwrap()
            .projects
            .last()
            .unwrap()
            .work,
        4
    );
    assert_eq!(x.funds["sample.foundry:league"], 750);
    assert_eq!(
        x.politics.as_ref().unwrap().appointments[0].person,
        "sample.balance:minister"
    );
    assert_eq!(
        c.army().unwrap().postings["demo:reserve"].experience_bp,
        4200
    );
    assert_eq!(
        x.population.as_ref().unwrap().regions["demo:west"].jobs[1],
        810
    );
    assert!(!c.diplomacy().unwrap().require_licenses);
    assert_eq!(
        c.joint().unwrap().shipping["sample.foundry:return"],
        "demo:sound"
    );
    assert_eq!(x.freight.as_ref().unwrap().ports["demo:haven"].loading, 72);
    let trace = c.profile().trace.as_ref().unwrap();
    assert_eq!(
        trace.definitions["economy.lines/demo:west_line"],
        "sample.joint/joint.json"
    );
    assert_eq!(
        trace.definitions["population.regions/demo:west"],
        "sample.service/population.json"
    );
    assert_eq!(
        trace.definitions["countries/sample.foundry:league"],
        "sample.foundry/definitions.json"
    );
    let key = "economy.lines/demo:west_line/priority";
    let writes = &trace.changes[key];
    assert_eq!(writes.len(), 2);
    assert_eq!(writes[0].source, "sample.foundry/patches.json");
    assert_eq!(writes[1].source, "sample.balance/patches.json");
    assert_eq!(
        [&writes[0].before, &writes[1].before, &writes[1].after],
        [&json!(10), &json!(12), &json!(15)]
    );
    assert_eq!(c.profile().sources[key], "sample.balance");
    let out = tmp.0.join("compiled");
    result.export(&out).unwrap();
    assert_eq!(&load_locked(&[out], Some(&c.profile().packs)).unwrap(), c);
}

#[test]
fn broken_compiled_source_chain_is_rejected_even_with_new_checksum() {
    let tmp = Scratch::new();
    let out = tmp.0.join("bundle");
    Content::load(&foundry()).unwrap().export(&out).unwrap();
    let file = out.join("content.json");
    let manifest = out.join("manifest.json");
    let mut index: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    assert_eq!(index["format"], 3);
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    data[1]["trace"]["changes"]["economy.lines/demo:west_line/priority"][1]["before"] = json!(17);
    let bytes = serde_json::to_vec(&data).unwrap();
    fs::write(file, &bytes).unwrap();
    index["files"]["content.json"] = json!(blake3::hash(&bytes).to_hex().to_string());
    fs::write(manifest, index.to_string()).unwrap();
    rejected(&[out], &["source chain", "demo:west_line"]);
}

#[test]
fn legacy_extensions_and_new_tables_can_share_a_plain_scenario() {
    let tmp = Scratch::new();
    let input = custom(
        &tmp,
        "sample.population",
        json!({
            "economy.lines":[{"id":"custom:third","region":"base:mill","recipe":"sample.factory:machines","priority":3,"batches":1}]
        }),
        json!([
            {"table":"economy.lines","id":"sample.factory:a","field":"batches","value":5},
            {"table":"population.needs","id":"sample.factory:food","field":"value","value":3}
        ]),
    );
    let inputs = [
        input,
        pack("sample.factory"),
        pack("sample.population"),
        pack("base"),
    ];
    let c = load_packs(&inputs).unwrap();
    let e = c.extensions().economy.as_ref().unwrap();
    assert_eq!(e.lines[0].id, "custom:third");
    assert_eq!(e.lines[1].batches, 5);
    assert_eq!(
        c.extensions().population.as_ref().unwrap().needs["sample.factory:food"],
        3
    );
    let trace = c.profile().trace.as_ref().unwrap();
    assert_eq!(
        trace.definitions["economy.lines/sample.factory:a"],
        "sample.factory/economy.json"
    );
    assert_eq!(
        trace.definitions["population.adults/base:mill"],
        "sample.factory/economy.json"
    );
    tmp.write("patch.json", "[]");
    assert!(
        load_locked(&inputs, Some(&c.profile().packs))
            .unwrap_err()
            .contains("custom/patch.json")
    );
    tmp.manifest("format=2\ndefinitions='data.json'");
    rejected(&inputs, &["unknown table", "economy.lines"]);
}

#[test]
fn declarations_cannot_shadow_base_objects_or_other_namespaces() {
    let tmp = Scratch::new();
    for (defs, words) in [
        (
            json!({"economy.budgets":[{"id":"demo:a"}]}),
            vec![
                "duplicate",
                "demo:a",
                "sample.joint/joint.json",
                "custom/data.json",
            ],
        ),
        (
            json!({"army.commands":[{"id":"foreign:staff","name":"staff","parent":null}]}),
            vec!["namespace", "foreign:staff"],
        ),
        (
            json!({"economy.sites":[{"id":"demo:west"}]}),
            vec!["duplicate", "demo:west", "sample.joint/joint.json"],
        ),
        (
            json!({"population.adults":[{"id":"demo:west","value":1}]}),
            vec![
                "conflicting adults",
                "demo:west",
                "sample.service/population.json",
                "custom/data.json",
            ],
        ),
        (
            json!({"freight.fleets":[{"id":"custom:a","value":2,"noise":0}]}),
            vec!["custom:a", "only id and value"],
        ),
        (
            json!({"technology.unknown":[]}),
            vec!["unknown table", "custom/data.json"],
        ),
    ] {
        let mut paths = foundry();
        paths.push(custom(&tmp, "sample.balance", defs, json!([])));
        rejected(&paths, &words);
    }
}

#[test]
fn replacement_requires_last_writer_and_direct_dependency() {
    let tmp = Scratch::new();
    let mut paths = foundry();
    let mut edit =
        json!([{"table":"economy.lines","id":"demo:west_line","field":"priority","value":20}]);
    paths.push(custom(&tmp, "sample.balance", json!({}), edit.clone()));
    rejected(
        &paths,
        &[
            "conflict",
            "sample.balance/patches.json",
            "custom/patch.json",
            "15",
            "20",
            "replaces",
        ],
    );
    edit[0]["replaces"] = json!("sample.foundry");
    custom(&tmp, "sample.balance", json!({}), edit.clone());
    rejected(&paths, &["conflict", "sample.balance"]);
    edit[0]["replaces"] = json!("sample.balance");
    tmp.write("patch.json", edit.to_string());
    tmp.manifest("format=3\noptional=['sample.balance']\npatches='patch.json'");
    rejected(&paths, &["conflict", "sample.balance"]);
    custom(&tmp, "sample.balance", json!({}), edit);
    let c = game_content::validate_source_fixture(&paths).unwrap();
    assert_eq!(
        c.profile().trace.as_ref().unwrap().changes["economy.lines/demo:west_line/priority"].len(),
        3
    );
}

#[test]
fn keys_and_collection_boundaries_are_immutable() {
    let tmp = Scratch::new();
    for (table, id, field, value, why) in [
        (
            "politics.appointments",
            "sample.foundry:league>economy_industry",
            "role",
            json!("military"),
            "immutable",
        ),
        (
            "technology.projects",
            "ns:signals",
            "id",
            json!("custom:signal"),
            "immutable",
        ),
        (
            "technology.settings",
            "opening",
            "projects",
            json!([]),
            "unknown patch",
        ),
        (
            "joint.forces",
            "demo:a_fighter",
            "count",
            json!(-1),
            "invalid",
        ),
        (
            "freight.fleets",
            "demo:ships",
            "size",
            json!(1),
            "unknown patch",
        ),
        (
            "battle.settings",
            "other",
            "sides",
            json!([]),
            "unknown patch",
        ),
    ] {
        let mut paths = foundry();
        paths.push(custom(
            &tmp,
            "sample.balance",
            json!({}),
            json!([{"table":table,"id":id,"field":field,"value":value}]),
        ));
        rejected(&paths, &[why, "custom/patch.json", table, id, field]);
    }
}

#[test]
fn cross_book_validators_run_after_all_patches() {
    let tmp = Scratch::new();
    for (table, id, field, value, why) in [
        (
            "technology.projects",
            "ns:signals",
            "requires",
            json!(["sample.foundry:relay"]),
            "cycle",
        ),
        (
            "technology.projects",
            "ns:signals",
            "requires",
            json!(["custom:unknown"]),
            "custom:unknown",
        ),
        (
            "technology.issue",
            "demo:guard",
            "value",
            json!("custom:unknown"),
            "invalid issued model",
        ),
        (
            "technology.models",
            "sample.foundry:radio",
            "recipe",
            json!("custom:missing"),
            "exclusive production",
        ),
        (
            "engineering.projects",
            "sample.foundry:workshop",
            "materials_centi_per_work",
            json!({"custom:none":1}),
            "invalid project",
        ),
        (
            "politics.regions",
            "demo:west",
            "unaffiliated",
            json!(0),
            "1000000",
        ),
        (
            "population.regions",
            "demo:west",
            "unavailable",
            json!(2200),
            "workforce",
        ),
        (
            "joint.bases",
            "demo:west",
            "berths",
            json!(1),
            "over capacity",
        ),
        (
            "freight.edges",
            "demo:passage",
            "capacity",
            json!(0),
            "invalid freight",
        ),
        (
            "diplomacy.settings",
            "opening",
            "opening_goal",
            json!(" "),
            "opening objective",
        ),
        (
            "regions",
            "demo:west",
            "owner",
            json!("custom:missing"),
            "unknown country",
        ),
    ] {
        let mut paths = foundry();
        paths.push(custom(
            &tmp,
            "sample.balance",
            json!({}),
            json!([{"table":table,"id":id,"field":field,"value":value}]),
        ));
        rejected(&paths, &[why, "custom/patch.json", table]);
    }
}

#[test]
fn new_roster_entries_require_matching_posting_profile_and_issue() {
    let tmp = Scratch::new();
    let mut defs = json!({
        "army.units":[{"id":"custom:staff","region":"demo:west","personnel":10,"equipment":1}],
        "army.templates":[{"id":"custom:team","name":"Observer","formation":"column","branch":"infantry","components":[{"role":"observer","personnel":10,"equipment":1}],"speed_kmh":3,"countries":["demo:a"],"from":"1939-01-01","until":"1941-01-01"}],
        "army.postings":[{"id":"custom:staff","name":"Staff","template":"custom:team","hq":null,"reserve":true,"organization_bp":7000,"experience_bp":2000}],
        "battle.profiles":[{"id":"custom:team","fire":5,"defense":4,"idle":[1,0,0],"travel":[1,0,0],"fight":[1,1,0],"carry":[2,2,0]}],
        "technology.issue":[{"id":"custom:staff","value":"ns:kit"}]
    });
    let paths = [
        pack("sample.joint"),
        custom(
            &tmp,
            "sample.joint",
            defs.clone(),
            json!([
                {"table":"technology.models","id":"ns:kit","field":"templates","value":["ns:line_v1","custom:team"]}
            ]),
        ),
    ];
    assert_eq!(
        game_content::validate_source_fixture(&paths)
            .unwrap()
            .extensions()
            .units
            .len(),
        4
    );
    defs["battle.profiles"] = json!([]);
    tmp.write("data.json", defs.to_string());
    rejected(&paths, &["profiles", "custom/data.json"]);
}

#[test]
fn diplomacy_and_paid_license_must_resolve_to_one_payment() {
    let tmp = Scratch::new();
    let mut defs = json!({
        "diplomacy.settings":[{"id":"opening","opening_goal":"护航","require_licenses":true,"require_transit":true}],
        "technology.agreements":[{"id":"custom:license","provider":"demo:a","recipient":"demo:b","project":"ns:signals",
        "first_day":1,"until_day":5,"fee":7,"joint":false,"continue_production":false}],
        "economy.payments":[{"id":"custom:license","day":1,"payer":"demo:b","recipient":"demo:a","amount":7}]
    });
    let paths = [
        pack("sample.joint"),
        custom(&tmp, "sample.joint", defs.clone(), json!([])),
    ];
    let c = game_content::validate_source_fixture(&paths).unwrap();
    assert_eq!(c.diplomacy().unwrap().opening_goal.as_deref(), Some("护航"));
    let payment = defs["economy.payments"][0].clone();
    defs["technology.agreements"][0]["fee"] = json!(0);
    tmp.write("data.json", defs.to_string());
    rejected(&paths, &["unexpected payment", "custom:license"]);
    defs["technology.agreements"][0]["fee"] = json!(7);
    defs["economy.payments"]
        .as_array_mut()
        .unwrap()
        .push(payment);
    tmp.write("data.json", defs.to_string());
    rejected(&paths, &["duplicate economy.payments/custom:license"]);
    defs["economy.payments"] = json!([]);
    tmp.write("data.json", defs.to_string());
    rejected(&paths, &["invalid research agreement", "custom:license"]);
}

#[test]
fn libraries_merge_without_cross_namespace_calls_or_state_writes() {
    let tmp = Scratch::new();
    let mut paths = foundry();
    paths.push(pack("sample.relief"));
    paths.push(tmp.manifest("format=3\ndepends=['sample.relief']\nextensions='rules.json'"));
    let mut data = json!({"rules":{"variables":{},"events":[],"narrative_limit":5,"narrative_gap_days":10,
        "library":{"region_state":{"custom:route":{"demo:west":8}},
        "effects":{"custom:reserve":[{"type":"add_state","key":"custom:route","region":"demo:west","delta":1}]}}}});
    tmp.write("rules.json", data.to_string());
    let c = game_content::validate_source_fixture(&paths).unwrap();
    let lib = c
        .extensions()
        .rules
        .as_ref()
        .unwrap()
        .library
        .as_ref()
        .unwrap();
    assert_eq!(lib.region_state["custom:route"]["demo:west"], 8);
    assert_eq!(lib.region_state["sample.relief:route"]["demo:west"], 0);
    for bad in [
        json!({"type":"add_state","key":"sample.relief:route","region":"demo:west","delta":1}),
        json!({"type":"invoke","key":"sample.relief:reserve"}),
        json!({"type":"set_state","key":"custom:route","region":"demo:east","value":1}),
    ] {
        data["rules"]["library"]["effects"]["custom:reserve"][0] = bad;
        tmp.write("rules.json", data.to_string());
        rejected(&paths, &["custom:reserve"]);
    }
    data["rules"]["library"]["region_state"]["sample.relief:route"] = json!({"demo:west":0});
    tmp.write("rules.json", data.to_string());
    rejected(&paths, &["custom/rules.json", "outside namespace"]);
}

#[test]
fn rule_library_requires_v3_and_checks_unused_entries_and_expansion_limits() {
    let tmp = Scratch::new();
    let paths = [
        pack("base"),
        tmp.manifest("format=2\ndepends=['base']\nextensions='rules.json'"),
    ];
    let mut data = json!({"rules":{"variables":{"custom:x":0},"events":[],"narrative_limit":1,"narrative_gap_days":0,
        "library":{}}});
    tmp.write("rules.json", data.to_string());
    rejected(&paths, &["format 3"]);
    tmp.manifest("format=3\ndepends=['base']\nextensions='rules.json'");
    let leaf = json!({"type":"variable","key":"custom:x","delta":1});
    for (lib, why) in [
        (
            json!({"conditions":{"custom:a":{"type":"named","key":"custom:a"}}}),
            "16 levels",
        ),
        (
            json!({"conditions":{"custom:a":{"type":"named","key":"custom:z"}}}),
            "unknown or foreign",
        ),
        (
            json!({"conditions":{"custom:a":{"type":"compare","query":{"type":"law_level","group":"recruitment"},"op":"eq","value":0}}}),
            "unavailable query",
        ),
        (
            json!({"region_state":{"custom:x":{"base:missing":1}}}),
            "unknown state region",
        ),
        (
            json!({"effects":{"custom:a":[{"type":"invoke","key":"custom:b"}],"custom:b":[{"type":"invoke","key":"custom:a"}]}}),
            "recursive",
        ),
        (
            json!({"effects":{"custom:a":[{"type":"invoke","key":"custom:b"},{"type":"invoke","key":"custom:b"}],"custom:b":vec![leaf;33]}}),
            "64 expanded",
        ),
    ] {
        data["rules"]["library"] = lib;
        tmp.write("rules.json", data.to_string());
        rejected(&paths, &[why]);
    }
}
