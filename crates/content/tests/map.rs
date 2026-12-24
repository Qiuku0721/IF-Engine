use game_content::map::*;
use serde_json::Value;
use std::{
    collections::{BTreeMap as Table, BTreeSet},
    path::{Path, PathBuf},
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../docs/examples/map-case.json")).unwrap()
}
fn path() -> PathBuf {
    root().join("docs/examples")
}
fn symbol(f: &Value, c: char) -> String {
    f["palette"][c.to_string()]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}
fn example() -> Source {
    Source::load(&path().join("map-sample.json")).unwrap()
}
fn compile(s: &Source) -> Result<Compiled, String> {
    s.compile(&path(), &s.dates[0], 512)
}
fn sym(a: &Atlas, index: u32) -> char {
    if index == 0 {
        return '.';
    }
    let f = fixture();
    "ABCDI~"
        .chars()
        .find(|&c| symbol(&f, c) == a.features[index as usize - 1].id)
        .unwrap()
}
#[test]
fn m01_rgb_and_diagnostics() {
    let mut s = example();
    let a = compile(&s).unwrap().atlas;
    let rows = a
        .raster
        .pixels
        .chunks(12)
        .map(|r| r.iter().map(|&i| sym(&a, i)).collect::<String>())
        .collect::<Vec<_>>();
    assert_eq!(fixture()["pixels"], serde_json::json!(rows));
    s.features
        .iter_mut()
        .find(|f| f.id == "demo:west")
        .unwrap()
        .rgb = 1;
    assert!(compile(&s).err().unwrap().contains("A80109 at 0,1"));
    s.features[0].rgb = s.features[1].rgb;
    assert!(compile(&s).err().unwrap().contains("duplicate RGB"));
}
#[test]
fn m02_m03_m06_edges_picks_and_tiling() {
    let mut s = example();
    let f = fixture();
    for mode in ["wrap", "flat"] {
        s.wrap_x = mode == "wrap";
        let m = compile(&s).unwrap();
        let a = &m.atlas;
        let lengths = a
            .raster
            .lengths()
            .into_iter()
            .filter_map(|(pair, n)| {
                let mut chars = pair.map(|v| sym(a, v));
                chars.sort();
                (!chars.contains(&'~')).then(|| (chars.iter().collect::<String>(), n))
            })
            .collect::<Table<_, _>>();
        assert_eq!(
            serde_json::json!(lengths),
            f["checks"][format!("shared_sides_{mode}")]
        );
        for p in f["checks"][format!("picks_{mode}")].as_array().unwrap() {
            assert_eq!(
                a.raster
                    .pick(p[0].as_f64().unwrap(), p[1].as_f64().unwrap())
                    .map(|i| sym(a, i).to_string())
                    .as_deref(),
                p[2].as_str()
            );
        }
        for block in [1, 2, 3, 4, 5, 6, 7, 11, 12] {
            let t = s.compile(&path(), &s.dates[0], block).unwrap();
            assert_eq!(t.atlas, *a);
            assert_eq!(t.opening.digest(), m.opening.digest());
        }
    }
}
#[test]
fn m04_crossing_and_services_are_independent() {
    let mut s = example();
    let m = compile(&s).unwrap();
    let g = m.opening.geography().unwrap();
    assert_eq!(g.crossings.len(), 1);
    assert_eq!(g.crossings[0].to, "demo:island");
    assert!(
        g.adjacent(g.land.iter().position(|k| k == "demo:island").unwrap() as u32)
            .unwrap()
            .is_empty()
    );
    let routes = &m.opening.scenario().lanes;
    assert_eq!(routes.len(), 1);
    assert_eq!(
        (&routes[0].from, &routes[0].to),
        (&g.crossings[0].from, &g.crossings[0].to)
    );
    s.exclude.push(["demo:west".into(), "demo:central".into()]);
    let other = compile(&s).unwrap();
    assert_eq!(other.atlas.raster, m.atlas.raster);
    assert_eq!(
        other.opening.geography().unwrap().neighbors.len() + 2,
        g.neighbors.len()
    );
}
#[test]
fn m05_epochs_and_borders() {
    let s = example();
    let f = fixture();
    let first = compile(&s).unwrap();
    for (i, day) in s.dates.iter().enumerate() {
        let m = s.compile(&path(), day, 3).unwrap();
        assert_eq!(m.atlas.raster, first.atlas.raster);
        assert_eq!(
            m.atlas.places[0].display(day, "zh"),
            f["states"][i]["name_B"]
        );
        for field in ["legal_borders", "control_borders"] {
            let mut got = BTreeSet::new();
            for pair in m.atlas.raster.pairs() {
                let [a, b] = pair.map(|j| &m.atlas.features[j as usize - 1].id);
                let (Some(x), Some(y)) = (m.report.history.get(a), m.report.history.get(b)) else {
                    continue;
                };
                if if field == "legal_borders" {
                    x.owner != y.owner
                } else {
                    x.controller != y.controller
                } {
                    let mut chars = pair.map(|j| sym(&m.atlas, j));
                    chars.sort();
                    got.insert(chars.iter().collect::<String>());
                }
            }
            assert_eq!(
                got,
                serde_json::from_value(f["checks"][field][i].clone()).unwrap()
            );
        }
    }
}
#[test]
fn rejects_invalid_date_port_reference_and_incomplete_history() {
    for i in 0..8 {
        let mut s = example();
        match i {
            0 => s.places[0].anchor = [7, 2],
            1 => s.history.get_mut("demo:west").unwrap()[0].until = "1940-07-02".into(),
            2 => s.places[0].names[0].until = "1939-02-29".into(),
            3 => s.crossings[0].from = "demo:bay".into(),
            4 => s.history.get_mut("demo:west").unwrap().clear(),
            5 => s.sources.clear(),
            6 => s.features.push(Feature {
                id: "demo:void".into(),
                rgb: 44,
                ..s.features[0].clone()
            }),
            _ => s.places[0].port = Some("demo:west".into()),
        }
        assert!(compile(&s).is_err(), "{i}");
    }
}
#[test]
fn m08_appearance_and_topology_compatibility() {
    assert!(
        serde_json::from_str::<Style>(r#"{"labels":{},"colors":{"demo:a":2,"demo:a":4}}"#).is_err()
    );
    let mut s = example();
    let a = compile(&s).unwrap();
    s.style.colors.insert("demo:a".into(), 3);
    let b = compile(&s).unwrap();
    assert_ne!(a.atlas.signature.appearance, b.atlas.signature.appearance);
    assert_eq!(a.opening.digest(), b.opening.digest());
    assert!(a.atlas.signature.compatible(&b.atlas.signature).is_ok());
    s.wrap_x = false;
    let c = compile(&s).unwrap();
    assert!(
        a.atlas
            .signature
            .compatible(&c.atlas.signature)
            .unwrap_err()
            .contains("logic")
    );
    s.version = "v2".into();
    let d = compile(&s).unwrap();
    assert!(
        a.atlas
            .signature
            .compatible(&d.atlas.signature)
            .unwrap_err()
            .contains("v2")
    );
}

#[test]
fn bundle_round_trip_draft_gate_and_mismatched_client_data() {
    let a = compile(&example()).unwrap();
    assert!(a.check_release().unwrap_err().contains("review"));
    let folder = std::env::temp_dir().join(format!(
        "map-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    a.export(&folder).unwrap();
    let b = Compiled::load(&folder).unwrap();
    assert_eq!(a.atlas, b.atlas);
    assert_eq!(a.opening, b.opening);
    std::fs::write(folder.join("atlas.json"), "{}").unwrap();
    assert!(Compiled::load(&folder).err().unwrap().contains("checksum"));
    for file in ["atlas.json", "logic.json", "report.json", "manifest.json"] {
        std::fs::remove_file(folder.join(file)).unwrap();
    }
    std::fs::remove_dir(folder).unwrap();
}
#[test]
fn wide_index_and_strict_adjacency_checks() {
    let mut m = compile(&example()).unwrap();
    m.atlas.raster.pixels[0] = 65536;
    assert!(m.atlas.raster.packed(false).is_err());
    assert_eq!(
        &m.atlas.raster.packed(true).unwrap()[..4],
        &65536u32.to_le_bytes()
    );
    let mut value = serde_json::to_value(m.opening).unwrap();
    value["geography"]["neighbors"][0] = serde_json::json!(9999);
    let c: game_content::Validated = serde_json::from_value(value).unwrap();
    assert!(c.revalidate().is_err());
}
#[test]
fn vector_holes_and_overlapping_faces() {
    let mut s = example();
    let mut land = s
        .features
        .iter()
        .find(|f| f.id == "demo:west")
        .unwrap()
        .clone();
    land.multipart = false;
    s.features = vec![
        land,
        s.features
            .iter()
            .find(|f| f.id == "demo:bay")
            .unwrap()
            .clone(),
    ];
    s.history.retain(|k, _| k == "demo:west");
    s.places.clear();
    s.crossings.clear();
    s.lanes.clear();
    let poly = Polygon {
        regions: Table::from([("demo:west".into(), [1000, 1000])]),
        source: "sample".into(),
        rings: vec![
            vec![[0, 0], [5000, 0], [5000, 5000], [0, 5000], [0, 0]],
            vec![
                [2000, 2000],
                [3000, 2000],
                [3000, 3000],
                [2000, 3000],
                [2000, 2000],
            ],
        ],
    };
    s.geometry = Geometry::Vector {
        fill: "demo:bay".into(),
        polygons: vec![poly.clone()],
    };
    let a = compile(&s).unwrap().atlas;
    assert_eq!(sym(&a, a.raster.index(2, 2)), '~');
    assert_eq!(sym(&a, a.raster.index(2, 3)), 'A');
    let mut other = poly.clone();
    other.regions = Table::from([("demo:east".into(), [1000, 1000])]);
    s.features.push(
        example()
            .features
            .into_iter()
            .find(|f| f.id == "demo:east")
            .unwrap(),
    );
    s.history
        .insert("demo:east".into(), s.history["demo:west"].clone());
    s.geometry = Geometry::Vector {
        fill: "demo:bay".into(),
        polygons: vec![poly, other],
    };
    assert!(compile(&s).err().unwrap().contains("overlapping polygons"));
}
