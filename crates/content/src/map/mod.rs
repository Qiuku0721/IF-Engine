//! Authoring schema and deterministic, date-specific map compilation.
//! The host needs only the validated opening, never the source raster.
use super::{Cell, Lane, Region, Result, Scenario, Validated, date_at, json_file};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap as Table, BTreeSet as Set},
    fs,
    path::Path,
};
mod raster;
pub use raster::{Raster, Segment};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Land,
    Sea,
    Lake,
}

record!(Feature {
    id: String,
    rgb: u32,
    kind: Kind,
    terrain: String,
    multipart: bool
});
record!(Crossing {
    id: String,
    from: String,
    to: String,
    bidirectional: bool,
    condition: String,
    source: String
});
record!(Evidence {
    reference: String,
    locator: String,
    license: String,
    precision: String,
    confidence: String,
    review: String
});
record!(Period {from:String,until:String,owner:String,controller:String,administration:String,claims:Vec<String>,source:String});
record!(Name {
    from: String,
    until: String,
    language: String,
    text: String,
    source: String
});
record!(Place {id:String,region:String,anchor:[u32;2],port:Option<String>,priority:u8,base:String,names:Vec<Name>,aliases:Vec<String>,source:String});
record!(Polygon {regions:Table<String,[i32;2]>,rings:Vec<Vec<[i32;2]>>,source:String});
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, tag = "type", rename_all = "snake_case")]
pub enum Geometry {
    Rgb {
        file: String,
    },
    Vector {
        fill: String,
        polygons: Vec<Polygon>,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Style {
    #[serde(deserialize_with = "unique_values")]
    pub labels: Table<String, String>,
    #[serde(deserialize_with = "unique_values")]
    pub colors: Table<String, u32>,
    #[serde(default, skip_serializing_if = "Table::is_empty")]
    pub flags: Table<String, [u32; 3]>,
}
fn unique_values<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> std::result::Result<Table<String, T>, D::Error> {
    struct Unique<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Unique<T> {
        type Value = Table<String, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("unique style keys")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut entries = Table::new();
            while let Some((key, value)) = map.next_entry::<String, T>()? {
                if entries.insert(key.clone(), value).is_some() {
                    return Err(serde::de::Error::custom(format!(
                        "duplicate style key {key}"
                    )));
                }
            }
            Ok(entries)
        }
    }
    d.deserialize_map(Unique(std::marker::PhantomData))
}
record!(Source {
 format:u32,version:String,projection:String,size:[u32;2],wrap_x:bool,timezone:String,dates:Vec<String>,
 features:Vec<Feature>,geometry:Geometry,exclude:Vec<[String;2]>,crossings:Vec<Crossing>,
 countries:Vec<String>,admins:Vec<String>,history:Table<String,Vec<Period>>,places:Vec<Place>,
 sources:Table<String,Evidence>,cartographic_notes:Vec<String>,style:Style,
 days:u32,resources:Vec<String>,cells:Vec<Cell>,lanes:Vec<Lane>,units:Option<Vec<super::Unit>>
});
record!(Geography {
 version:String,land:Vec<String>,terrain:Table<String,String>,water:Table<String,Kind>,
 offsets:Vec<u32>,neighbors:Vec<u32>,coasts:Vec<[String;2]>,water_edges:Vec<[String;2]>,
 crossings:Vec<Crossing>, administration:Table<String,String>,claims:Table<String,Vec<String>>
});
record!(Signature {
    version: String,
    logic: String,
    interaction: String,
    appearance: String,
    scenario: String
});
record!(RegionOpening {
    owner: String,
    controller: String,
    owner_source: String,
    controller_source: String
});
record!(MapOpening {
    date:String, regions:Table<String,RegionOpening>
});

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub signature: Signature,
    pub warnings: Vec<String>,
    pub sources: Table<String, Evidence>,
    pub notes: Vec<String>,
    pub timezone: String,
    /// Source periods before any scenario patches.
    pub history: Table<String, Period>,
    pub places: Vec<Place>,
    /// Missing in distributions built before round 43.7.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening: Option<MapOpening>,
}

impl Report {
    pub(crate) fn reconcile(&mut self, c: &Validated) -> Result<()> {
        let profile = c.profile();
        let scenario = c.scenario();
        let mut regions = Table::new();
        for r in &scenario.regions {
            let id = &r.id;
            let original = self
                .history
                .get(id)
                .ok_or_else(|| format!("missing map history {id}"))?;
            require(
                original.from <= scenario.start && scenario.start < original.until,
                format!("map history date mismatch {id}"),
            )?;
            let writer = |field: &str, before: &str, after: &str| -> Result<String> {
                let key = format!("regions/{id}/{field}");
                if let Some(changes) = profile.trace.as_ref().and_then(|t| t.changes.get(&key)) {
                    let first = changes
                        .first()
                        .ok_or_else(|| format!("empty source chain {key}"))?;
                    let last = changes.last().unwrap();
                    require(
                        first.before == before && last.after == after,
                        format!("map history/patch mismatch {key}"),
                    )?;
                    return Ok(last.source.clone());
                }
                // Older profiles only record the ID of the last writer.
                if let Some(pack) = profile.sources.get(&key) {
                    return Ok(pack.clone());
                }
                require(before == after, format!("map history mismatch {key}"))?;
                Ok(profile
                    .sources
                    .get("map/opening")
                    .or_else(|| profile.sources.get("map/source"))
                    .cloned()
                    .unwrap_or_else(|| original.source.clone()))
            };
            let row = RegionOpening {
                owner: r.owner.clone(),
                controller: r.controller.clone(),
                owner_source: writer("owner", &original.owner, &r.owner)?,
                controller_source: writer("controller", &original.controller, &r.controller)?,
            };
            if let Some(g) = c.geography() {
                require(
                    g.administration.get(id) == Some(&original.administration)
                        && g.claims.get(id) == Some(&original.claims),
                    format!("map history administration or claims mismatch {id}"),
                )?;
            }
            if let Some(saved) = &self.opening {
                require(
                    saved.regions.get(id) == Some(&row),
                    format!("report.json: opening mismatch {id}"),
                )?;
            }
            regions.insert(id.clone(), row);
        }
        require(
            self.history.len() == regions.len(),
            "unexpected map history regions",
        )?;
        if let Some(saved) = &self.opening {
            require(
                saved.date == scenario.start && saved.regions.len() == regions.len(),
                "report.json: opening date or region count mismatch",
            )?;
        }
        self.opening = Some(MapOpening {
            date: scenario.start.clone(),
            regions,
        });
        Ok(())
    }
}

record!(Atlas {projection:String,raster:Raster,places:Vec<Place>,style:Style,features:Vec<Feature>,signature:Signature});
#[derive(Clone)]
pub struct Compiled {
    pub opening: Validated,
    pub atlas: Atlas,
    pub report: Report,
}

fn require(ok: bool, why: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(why.into()) }
}
fn digest(value: &impl Serialize) -> String {
    blake3::hash(&serde_json::to_vec(value).unwrap())
        .to_hex()
        .to_string()
}
fn ordered(a: &str, b: &str) -> [String; 2] {
    if a < b {
        [a.into(), b.into()]
    } else {
        [b.into(), a.into()]
    }
}
fn date(d: &str) -> Result<()> {
    require(date_at(d, 0)? == d, format!("noncanonical date: {d}"))
}
use super::packs::valid_key as key;
// Geography and picking must match the shipped atlas. Appearance, events,
// opening dates and simulation state have independent checks.
const PRESETS: &[(&str, &str, &str)] = &[
    (
        "earth-v1",
        "a9314f61df48647abf44c6e59c5107a390fb15da1292987fa79249ee3fef1587",
        "0442a85bb6b893ff476855439766dd84489b87f9725261d580968b33a3bd19b4",
    ),
    (
        "embers-1",
        "f38f1624df12bb5fa92fa6351dd451c20b712d1038b7d7258a761a5d864436d5",
        "3963d8b6d02fd89fa2f5331e6942a410a81b3afd4dcdc6898798aa1dfaf85853",
    ),
    (
        "northsea-1",
        "4b65c3f914ceb51499e9be71f1edc281c1680f3f663de78f59d195390216f7fb",
        "0967e97d1f0e4bd0a6c626f0de048b6e27fe1c01c997e86b6d0e424cf9d37d2e",
    ),
    (
        "joint-1",
        "7c83b4da81504c8ba7f4e029676c84b6bdee0f11c561b3a4d59f820985e6e57b",
        "b3161247dc8b47296f8e450cb64fa7a6f47f441100e3ccc1573f9529d6887513",
    ),
    (
        "bay-1",
        "aef8af7bc0a26aa498e86b4e6368d00134c96f137f396f940831ba982339b791",
        "5e4a6affac8e5f0a0696efdf644364ce01990541f096649a6cbaa7c2dc5a9dda",
    ),
];

// The legacy interaction signature covers ordered IDs and the index raster,
// but not their RGB assignments. Keep that signature stable for old saves.
pub(crate) fn check_picks(c: &Validated, atlas: Option<&Atlas>) -> Result<()> {
    #[derive(Deserialize)]
    struct Catalog {
        features: Vec<Feature>,
    }
    let version = &c.geography().ok_or("missing geography")?.version;
    let source = match version.as_str() {
        "earth-v1" => include_str!("../../world/earth.json"),
        "embers-1" => include_str!("../../../../packs/ember.isles/isles.json"),
        "northsea-1" => include_str!("../../../../packs/sample.northsea/map.json"),
        "joint-1" => include_str!("../../../../packs/sample.joint/map.json"),
        "bay-1" => include_str!("../../../../docs/examples/map-sample.json"),
        _ => return Err(format!("unknown map preset {version}")),
    };
    let catalog: Catalog = serde_json::from_str(source).map_err(|e| e.to_string())?;
    let picks: Table<_, _> = catalog.features.iter().map(|f| (&f.id, f.rgb)).collect();
    for r in &c.scenario().regions {
        require(
            picks.get(&r.id) == Some(&r.pick),
            format!("immutable key regions/{}/pick", r.id),
        )?;
    }
    if let Some(a) = atlas {
        for f in &a.features {
            require(
                picks.get(&f.id) == Some(&f.rgb),
                format!("atlas.json: preset RGB mismatch {}", f.id),
            )?;
        }
    }
    Ok(())
}

impl Geography {
    /// Political groupings are scenario data. Older maps stay completely frozen.
    pub fn topology(&self) -> String {
        if self.version != "earth-v1" {
            return digest(self);
        }
        digest(&(
            &self.version,
            &self.land,
            &self.terrain,
            &self.water,
            &self.offsets,
            &self.neighbors,
            &self.coasts,
            &self.water_edges,
            &self.crossings,
        ))
    }
}
pub(crate) fn check_geography(g: &Geography) -> Result<()> {
    let hash = g.topology();
    require(
        PRESETS
            .iter()
            .any(|&(version, logic, _)| version == g.version && logic == hash),
        "custom map geography disabled",
    )
}

impl Signature {
    pub(crate) fn check_preset(&self, opening: &Validated) -> Result<()> {
        let g = opening.geography().ok_or("missing geography")?;
        require(
            self.version == g.version
                && self.logic == digest(g)
                && PRESETS.contains(&(
                    self.version.as_str(),
                    g.topology().as_str(),
                    self.interaction.as_str(),
                )),
            "custom map geometry disabled",
        )
    }

    pub fn compatible(&self, other: &Self) -> Result<()> {
        for (label, a, b) in [
            ("version", &self.version, &other.version),
            ("logic", &self.logic, &other.logic),
            ("interaction", &self.interaction, &other.interaction),
            ("scenario", &self.scenario, &other.scenario),
        ] {
            require(a == b, format!("map {label} mismatch: {a} vs {b}"))?;
        }
        Ok(())
    }
}
impl Place {
    pub fn display(&self, day: &str, lang: &str) -> &str {
        [lang, "local"]
            .into_iter()
            .find_map(|l| {
                self.names
                    .iter()
                    .find(|n| n.language == l && n.from.as_str() <= day && day < n.until.as_str())
            })
            .map_or(&self.base, |n| &n.text)
    }
    pub fn matches(&self, term: &str) -> bool {
        let q = term.to_lowercase();
        std::iter::once(&self.base)
            .chain(&self.aliases)
            .chain(self.names.iter().map(|n| &n.text))
            .any(|n| n.to_lowercase().contains(&q))
    }
}
impl Geography {
    pub fn adjacent(&self, region: u32) -> Option<&[u32]> {
        let i = region as usize;
        self.neighbors
            .get(*self.offsets.get(i)? as usize..*self.offsets.get(i + 1)? as usize)
    }
    pub(super) fn check(&self, s: &Scenario) -> Result<()> {
        let land = |k: &String| self.land.binary_search(k).is_ok();
        let water = |k: &String| self.water.get(k).is_some_and(|v| *v != Kind::Land);
        require(
            !self.version.is_empty()
                && self.land.iter().eq(s.regions.iter().map(|r| &r.id))
                && self.administration.len() == self.land.len()
                && self.claims.len() == self.land.len()
                && self.land.iter().all(|k| {
                    self.terrain.get(k).is_some_and(|t| !t.is_empty())
                        && self.administration.get(k).is_some_and(|a| key(a))
                        && self
                            .claims
                            .get(k)
                            .is_some_and(|c| c.iter().all(|id| s.countries.contains(id)))
                })
                && self.water.keys().all(|k| key(k) && !land(k) && water(k)),
            "map region catalog mismatch",
        )?;
        require(
            self.offsets.len() == self.land.len() + 1
                && self.offsets[0] == 0
                && self.offsets.last().copied() == Some(self.neighbors.len() as u32),
            "invalid adjacency offsets",
        )?;
        for i in 0..self.land.len() as u32 {
            let row = self.adjacent(i).ok_or("invalid adjacency range")?;
            require(
                row.windows(2).all(|w| w[0] < w[1])
                    && row.iter().all(|&j| {
                        i != j
                            && self
                                .adjacent(j)
                                .is_some_and(|back| back.binary_search(&i).is_ok())
                    }),
                "invalid adjacency",
            )?;
        }
        require(
            self.coasts.iter().all(|[a, b]| land(a) && water(b))
                && self
                    .water_edges
                    .iter()
                    .all(|[a, b]| water(a) && water(b) && a < b)
                && self.crossings.iter().all(|c| {
                    land(&c.from) && land(&c.to) && c.from != c.to && !c.condition.is_empty()
                }),
            "invalid coast, water edge or crossing",
        )
    }
}
impl Source {
    pub fn load(path: &Path) -> Result<Self> {
        json_file(path)
    }
    pub fn overlay(&mut self, patch: Style) -> Result<()> {
        for (k, v) in &patch.labels {
            require(
                self.style.labels.contains_key(k) && !v.is_empty(),
                format!("invalid label {k}"),
            )?;
        }
        for (k, v) in &patch.colors {
            require(
                self.style.colors.contains_key(k) && *v <= 0xffffff,
                format!("invalid color {k}"),
            )?;
        }
        for (k, flag) in patch.flags {
            require(
                self.countries.contains(&k) && flag.iter().all(|c| *c <= 0xffffff),
                format!("invalid flag {k}"),
            )?;
            self.style.flags.insert(k, flag);
        }
        self.style.labels.extend(patch.labels);
        self.style.colors.extend(patch.colors);
        Ok(())
    }
    fn evidence(&self, k: &str) -> Result<()> {
        require(self.sources.contains_key(k), format!("unknown source {k}"))
    }
    fn validate(&self) -> Result<()> {
        let [w, h] = self.size;
        require(
            self.format == 1
                && w > 0
                && h > 0
                && u64::from(w) * u64::from(h) <= 16384 * 8192
                && !self.projection.is_empty()
                && !self.timezone.is_empty()
                && !self.dates.is_empty(),
            "invalid format, size, projection, dates or timezone",
        )?;
        require(
            self.dates.iter().collect::<Set<_>>().len() == self.dates.len(),
            "duplicate opening date",
        )?;
        for (k, s) in &self.sources {
            require(
                [
                    &s.reference,
                    &s.locator,
                    &s.license,
                    &s.precision,
                    &s.confidence,
                ]
                .iter()
                .all(|f| !f.trim().is_empty())
                    && matches!(s.review.as_str(), "draft" | "checked" | "approved"),
                format!("incomplete evidence {k}"),
            )?;
        }
        let mut ids = Set::new();
        let mut rgb = Set::new();
        for f in &self.features {
            require(
                key(&f.id) && ids.insert(&f.id),
                format!("invalid/duplicate feature {}", f.id),
            )?;
            require(
                (1..=0xffffff).contains(&f.rgb) && rgb.insert(f.rgb),
                format!("reserved or duplicate RGB {:06X} at {}", f.rgb, f.id),
            )?;
        }
        for k in self.countries.iter().chain(&self.admins) {
            require(
                key(k) && ids.insert(k),
                format!("invalid/duplicate key {k}"),
            )?;
        }
        require(
            self.style.colors.values().all(|&c| c <= 0xffffff)
                && self.style.flags.iter().all(|(id, flag)| {
                    self.countries.contains(id) && flag.iter().all(|c| *c <= 0xffffff)
                }),
            "invalid style color",
        )?;
        for p in &self.places {
            require(
                key(&p.id) && ids.insert(&p.id) && !p.base.is_empty(),
                format!("invalid place {}", p.id),
            )?;
            self.evidence(&p.source)?;
            let mut end = Table::new();
            let mut names = p.names.iter().collect::<Vec<_>>();
            names.sort_by_key(|n| &n.from);
            for n in names {
                self.evidence(&n.source)?;
                date(&n.from)?;
                date(&n.until)?;
                require(
                    !n.text.is_empty()
                        && !n.language.is_empty()
                        && n.from < n.until
                        && end
                            .insert(&n.language, &n.until)
                            .is_none_or(|e| e <= &n.from),
                    format!("invalid or overlapping name {}", p.id),
                )?;
            }
        }
        for c in &self.crossings {
            self.evidence(&c.source)?;
            require(
                key(&c.id) && ids.insert(&c.id),
                format!("invalid crossing {}", c.id),
            )?;
        }
        for d in &self.dates {
            date(d)?;
        }
        let land = self
            .features
            .iter()
            .filter(|f| f.kind == Kind::Land)
            .map(|f| &f.id)
            .collect::<Set<_>>();
        require(
            self.history.keys().eq(land),
            "history must cover exactly land features",
        )?;
        for (k, rows) in &self.history {
            let mut rows = rows.iter().collect::<Vec<_>>();
            rows.sort_by_key(|p| &p.from);
            let mut end = None;
            for p in &rows {
                date(&p.from)?;
                date(&p.until)?;
                self.evidence(&p.source)?;
                require(
                    p.from < p.until && end.is_none_or(|e| e <= &p.from),
                    format!("invalid/overlapping period {k}"),
                )?;
                end = Some(&p.until);
                require(
                    self.admins.contains(&p.administration)
                        && [&p.owner, &p.controller]
                            .into_iter()
                            .chain(&p.claims)
                            .all(|c| self.countries.contains(c)),
                    format!("invalid country/admin {k}"),
                )?;
            }
            for d in &self.dates {
                require(
                    rows.iter().any(|p| p.from <= *d && *d < p.until),
                    format!("missing history {k} at {d}"),
                )?;
            }
        }
        Ok(())
    }
    pub fn compile(&self, root: &Path, day: &str, block: u32) -> Result<Compiled> {
        let mut map = self.compile_with(day, 42, block, |file| {
            fs::read(root.join(file)).map_err(|e| format!("{file}: {e}"))
        })?;
        map.report.reconcile(&map.opening)?;
        Ok(map)
    }
    pub(crate) fn compile_with(
        &self,
        day: &str,
        seed: u64,
        block: u32,
        png: impl FnOnce(&str) -> Result<Vec<u8>>,
    ) -> Result<Compiled> {
        self.validate()?;
        date(day)?;
        let mut features = self.features.clone();
        features.sort_by(|a, b| a.id.cmp(&b.id));
        let (raster, warnings) = Raster::compile(self, png, &features, block)?;
        let mut g = Geography {
            version: self.version.clone(),
            land: vec![],
            terrain: Table::new(),
            water: Table::new(),
            offsets: vec![0],
            neighbors: vec![],
            coasts: vec![],
            water_edges: vec![],
            crossings: self.crossings.clone(),
            administration: Table::new(),
            claims: Table::new(),
        };
        g.crossings.sort_by(|a, b| a.id.cmp(&b.id));
        let mut regions = vec![];
        let mut history = Table::new();
        for f in &features {
            let k = &f.id;
            if f.kind != Kind::Land {
                g.water.insert(k.clone(), f.kind);
                continue;
            }
            let p = self.history[k]
                .iter()
                .find(|p| p.from.as_str() <= day && day < p.until.as_str())
                .ok_or_else(|| format!("missing history {k} at {day}"))?;
            history.insert(k.clone(), p.clone());
            g.land.push(k.clone());
            g.terrain.insert(k.clone(), f.terrain.clone());
            g.administration.insert(k.clone(), p.administration.clone());
            g.claims.insert(k.clone(), p.claims.clone());
            regions.push(Region {
                id: k.clone(),
                pick: f.rgb,
                owner: p.owner.clone(),
                controller: p.controller.clone(),
                repair_bp: 0,
            });
        }
        let mut exclude = Set::new();
        for [a, b] in &self.exclude {
            require(exclude.insert(ordered(a, b)), "duplicate exclusion")?;
        }
        let mut rows = vec![Set::new(); g.land.len()];
        for [i, j] in raster.pairs() {
            let a = &features[i as usize - 1].id;
            let b = &features[j as usize - 1].id;
            match (g.land.binary_search(a), g.land.binary_search(b)) {
                (Ok(i), Ok(j)) => {
                    if !exclude.remove(&ordered(a, b)) {
                        rows[i].insert(j as u32);
                        rows[j].insert(i as u32);
                    }
                }
                (Ok(_), Err(_)) => g.coasts.push([a.clone(), b.clone()]),
                (Err(_), Ok(_)) => g.coasts.push([b.clone(), a.clone()]),
                _ => g.water_edges.push(ordered(a, b)),
            }
        }
        require(exclude.is_empty(), format!("no such land edge {exclude:?}"))?;
        for row in rows {
            g.neighbors.extend(row);
            g.offsets.push(g.neighbors.len() as u32);
        }
        for p in &self.places {
            let [x, y] = p.anchor;
            require(
                x < self.size[0]
                    && y < self.size[1]
                    && g.land.contains(&p.region)
                    && raster
                        .index(x, y)
                        .checked_sub(1)
                        .is_some_and(|i| features[i as usize].id == p.region)
                    && p.port
                        .as_ref()
                        .is_none_or(|w| g.coasts.contains(&[p.region.clone(), w.clone()])),
                format!("place/port {} outside {} at {x},{y}", p.id, p.region),
            )?;
        }
        let mut opening = Validated::new(
            Scenario {
                start: day.into(),
                days: self.days,
                seed,
                countries: self.countries.clone(),
                resources: self.resources.clone(),
                regions,
                lanes: self.lanes.clone(),
                cells: self.cells.clone(),
                contracts: vec![],
                events: vec![],
                modifiers: vec![],
            },
            vec![],
        )?;
        g.check(opening.scenario())?;
        opening.geography = Some(g);
        if let Some(units) = &self.units {
            opening.extensions.units = units.clone();
            opening = opening.revalidate()?;
        }
        let signature = signature(
            &opening,
            &self.projection,
            &raster,
            &features,
            &self.places,
            &self.style,
        )?;
        let report = Report {
            opening: None,
            signature: signature.clone(),
            warnings,
            sources: self.sources.clone(),
            notes: self.cartographic_notes.clone(),
            timezone: self.timezone.clone(),
            history,
            places: self.places.clone(),
        };
        Ok(Compiled {
            opening,
            report,
            atlas: Atlas {
                projection: self.projection.clone(),
                signature,
                raster,
                places: self.places.clone(),
                style: self.style.clone(),
                features,
            },
        })
    }
}
pub fn compile_file(path: &Path, day: &str, block: u32, style: Option<&Path>) -> Result<Compiled> {
    let mut src = Source::load(path)?;
    if let Some(p) = style {
        src.overlay(json_file(p)?)?;
    }
    let map = src
        .compile(path.parent().unwrap_or(Path::new(".")), day, block)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    map.check_preset()?;
    Ok(map)
}
fn signature(
    opening: &Validated,
    projection: &str,
    raster: &Raster,
    features: &[Feature],
    places: &[Place],
    style: &Style,
) -> Result<Signature> {
    let g = opening.geography().ok_or("missing map geography")?;
    let anchors = places
        .iter()
        .map(|p| (&p.id, (&p.region, p.anchor, &p.port)))
        .collect::<Table<_, _>>();
    Ok(Signature {
        version: g.version.clone(),
        logic: digest(g),
        interaction: digest(&(
            projection,
            &raster.size,
            raster.wrap_x,
            features.iter().map(|f| &f.id).collect::<Vec<_>>(),
            raster.hash(),
            anchors,
        )),
        appearance: digest(&(style, places)),
        scenario: opening.digest(),
    })
}
impl Compiled {
    pub fn check_preset(&self) -> Result<()> {
        self.atlas.signature.check_preset(&self.opening)?;
        check_picks(&self.opening, Some(&self.atlas))
    }

    /// Development packages may retain open research items. Publishing is explicit.
    pub fn check_release(&self) -> Result<()> {
        let pending = self
            .report
            .sources
            .iter()
            .filter(|(_, s)| s.review != "approved")
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>();
        require(
            pending.is_empty() && self.report.warnings.is_empty(),
            format!(
                "release blocked: review {pending:?}, {} unresolved geometry warnings",
                self.report.warnings.len()
            ),
        )
    }
    pub fn load(folder: &Path) -> Result<Self> {
        crate::Content::load_dir(folder)?.into_map()
    }
    pub(crate) fn load_legacy(folder: &Path) -> Result<Self> {
        let checks: Table<String, String> = json_file(&folder.join("manifest.json"))?;
        let read = |file: &str| -> Result<Vec<u8>> {
            let bytes = fs::read(folder.join(file)).map_err(|e| format!("{file}: {e}"))?;
            require(
                checks.get(file) == Some(&blake3::hash(&bytes).to_hex().to_string()),
                format!("map checksum mismatch: {file}"),
            )?;
            Ok(bytes)
        };
        let opening = serde_json::from_slice::<Validated>(&read("logic.json")?)
            .map_err(|e| e.to_string())?
            .revalidate()?;
        let atlas: Atlas =
            serde_json::from_slice(&read("atlas.json")?).map_err(|e| e.to_string())?;
        let report: Report =
            serde_json::from_slice(&read("report.json")?).map_err(|e| e.to_string())?;
        Self::checked(opening, atlas, report)
    }
    pub(crate) fn checked(opening: Validated, atlas: Atlas, mut report: Report) -> Result<Self> {
        atlas.signature.check_preset(&opening)?;
        check_picks(&opening, Some(&atlas))?;
        report.reconcile(&opening)?;
        let [w, h] = atlas.raster.size;
        require(
            w > 0
                && h > 0
                && u64::from(w) * u64::from(h) == atlas.raster.pixels.len() as u64
                && atlas
                    .raster
                    .pixels
                    .iter()
                    .all(|&i| i as usize <= atlas.features.len())
                && atlas.signature == report.signature
                && atlas.places == report.places
                && atlas.signature
                    == signature(
                        &opening,
                        &atlas.projection,
                        &atlas.raster,
                        &atlas.features,
                        &atlas.places,
                        &atlas.style,
                    )?,
            "map package mismatch",
        )?;
        Ok(Self {
            opening,
            atlas,
            report,
        })
    }
    pub fn export(&self, folder: &Path) -> Result<()> {
        if !self.opening.profile().packs.is_empty() {
            return crate::Content::from(self.clone()).export(folder);
        }
        fs::create_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let mut checks = Table::new();
        for (file, data) in [
            ("logic.json", serde_json::to_vec(&self.opening)),
            ("atlas.json", serde_json::to_vec(&self.atlas)),
            ("report.json", serde_json::to_vec_pretty(&self.report)),
        ] {
            let bytes = data.map_err(|e| e.to_string())?;
            checks.insert(file, blake3::hash(&bytes).to_hex().to_string());
            fs::write(folder.join(file), bytes).map_err(|e| e.to_string())?;
        }
        fs::write(
            folder.join("manifest.json"),
            serde_json::to_vec_pretty(&checks).unwrap(),
        )
        .map_err(|e| e.to_string())
    }
}
impl Style {
    pub fn load(path: &Path) -> Result<Self> {
        json_file(path)
    }
}
