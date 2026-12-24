mod earth;
mod layers;
pub mod mods;
mod resources;
pub use resources::*;
mod strict;
mod systems;
use super::{Content, Extensions, Modifier, Result, Scenario, Validated};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LockedPack {
    pub id: String,
    pub version: String,
    pub api_version: u32,
    pub files: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub packs: Vec<LockedPack>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub appearance: Vec<LockedPack>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) resource_manifests: BTreeMap<String, String>,
    #[serde(skip)]
    pub resources: std::sync::Arc<Resources>,
    pub sources: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<Trace>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    pub definitions: BTreeMap<String, String>,
    pub changes: BTreeMap<String, Vec<Write>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Write {
    pub source: String,
    pub before: Value,
    pub after: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapRoot {
    opening: Option<String>,
    source: String,
    date: String,
    seed: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: Option<u32>,
    map: Option<MapRoot>,
    army: Option<String>,
    battle: Option<String>,
    technology: Option<String>,
    joint: Option<String>,
    population: Option<String>,
    diplomacy: Option<String>,
    style: Option<String>,
    resources: Option<String>,
    #[serde(default)]
    replace_units: bool,
    id: String,
    version: String,
    api_version: u32,
    #[serde(default)]
    depends: Vec<String>,
    #[serde(default)]
    optional: Vec<String>,
    #[serde(default)]
    conflicts: Vec<String>,
    scenario: Option<String>,
    opening: Option<String>,
    rules: Option<String>,
    definitions: Option<String>,
    patches: Option<String>,
    extensions: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Patch {
    table: String,
    id: String,
    field: String,
    value: Value,
    replaces: Option<String>,
}

struct Pack {
    root: PathBuf,
    manifest: Manifest,
    version: Version,
    lock: LockedPack,
}
type Selected<'a> = BTreeMap<String, &'a Pack>;

pub fn valid_pack_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id.split('.').all(|s| {
            s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}
use valid_pack_id as name;

pub(super) fn valid_key(id: &str) -> bool {
    id.len() <= 128
        && id
            .split_once(':')
            .is_some_and(|(prefix, key)| name(prefix) && name(key) && !key.contains('.'))
}

fn relative(file: &str) -> bool {
    !(file.is_empty()
        || file.contains(':')
        || Path::new(file)
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_))))
}

pub(crate) fn validate_profile(profile: &Profile) -> Result<()> {
    let mut ids = BTreeSet::new();
    for p in profile.packs.iter().chain(&profile.appearance) {
        if !name(&p.id)
            || !ids.insert(&p.id)
            || p.api_version != 1
            || Version::parse(&p.version).is_err()
            || !p.files.keys().any(|f| f.ends_with(".toml"))
            || p.files
                .iter()
                .any(|(f, h)| !relative(f) || blake3::Hash::from_hex(h).is_err())
        {
            return Err(format!("invalid compiled lock for {}", p.id));
        }
    }
    if let Some(trace) = &profile.trace {
        trace.validate(profile)?;
    }
    Ok(())
}

impl Trace {
    fn validate(&self, profile: &Profile) -> Result<()> {
        let provider = |source: &str| {
            let (id, file) = source.split_once('/')?;
            profile
                .packs
                .iter()
                .position(|p| p.id == id && p.files.contains_key(file))
        };
        let owner = |path: &str, index: Option<usize>| {
            index.is_some_and(|i| profile.sources.get(path) == Some(&profile.packs[i].id))
        };
        for (path, source) in &self.definitions {
            if !owner(path, provider(source)) {
                return Err(format!("invalid definition source {path}: {source}"));
            }
        }
        for (path, writes) in &self.changes {
            if !path
                .rsplit_once('/')
                .is_some_and(|(row, _)| self.definitions.contains_key(row))
            {
                return Err(format!("missing definition for {path}"));
            }
            let mut previous = None;
            let mut value = None;
            for w in writes {
                let current = provider(&w.source);
                if current <= previous || value.is_some_and(|v| v != &w.before) {
                    return Err(format!("invalid source chain for {path} at {}", w.source));
                }
                previous = current;
                value = Some(&w.after);
            }
            if !owner(path, previous) {
                return Err(format!("invalid last writer for {path}"));
            }
        }
        for path in profile.sources.keys() {
            if !path.starts_with("map/")
                && !path.starts_with("extensions/")
                && !self.definitions.contains_key(path)
                && !self.changes.contains_key(path)
            {
                return Err(format!("missing source trace for {path}"));
            }
        }
        Ok(())
    }
}

fn read_bytes(root: &Path, file: &str, id: &str) -> Result<Vec<u8>> {
    if !relative(file) {
        return Err(format!("{id}: unsafe relative path {file}"));
    }
    let path = root.join(file);
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let dest = path.canonicalize().map_err(fail)?;
    if !dest.starts_with(root) {
        return Err(format!("{file} escapes pack {id}"));
    }
    fs::read(dest).map_err(fail)
}

fn bytes(root: &Path, file: &str, lock: &mut LockedPack) -> Result<Vec<u8>> {
    let data = read_bytes(root, file, &lock.id)?;
    lock.files
        .insert(file.to_owned(), blake3::hash(&data).to_hex().to_string());
    Ok(data)
}

fn read(root: &Path, file: &str, lock: &mut LockedPack) -> Result<String> {
    String::from_utf8(bytes(root, file, lock)?).map_err(|e| format!("{file}: {e}"))
}

impl Manifest {
    fn appearance(&self) -> bool {
        self.style.is_some() || self.resources.is_some()
    }
    fn is_root(&self) -> bool {
        self.scenario.is_some() || self.map.is_some()
    }
    fn check(&self) -> Result<()> {
        let systems = self.army.is_some()
            || self.battle.is_some()
            || self.technology.is_some()
            || self.joint.is_some()
            || self.population.is_some()
            || self.diplomacy.is_some();
        match self.format.unwrap_or(1) {
            1 if self.map.is_none() && !systems && self.style.is_none() && !self.replace_units => {}
            1 => return Err("map and system inputs require format = 2".into()),
            2 | 3 => (),
            other => return Err(format!("unsupported manifest format {other}")),
        }
        if let Some(map) = &self.map
            && map.opening.is_some()
            && (self.format != Some(3) || map.source != "earth-v1")
        {
            return Err("map.opening requires format = 3 and earth-v1".into());
        }
        if self.opening.is_some() && (self.format != Some(3) || self.is_root() || self.appearance())
        {
            return Err("opening requires a format = 3 logic layer".into());
        }
        if self.scenario.is_some() && self.map.is_some() {
            return Err("select exactly one base scenario or map".into());
        }
        if self.resources.is_some() && (self.format != Some(3) || self.style.is_some()) {
            return Err("resources require a separate format = 3 manifest".into());
        }
        if self.appearance()
            && (self.is_root()
                || systems
                || self.extensions.is_some()
                || self.rules.is_some()
                || self.definitions.is_some()
                || self.patches.is_some())
        {
            return Err("style or resources require a separate appearance-only manifest".into());
        }
        if self.replace_units
            && self.army.is_none()
            && self.battle.is_none()
            && self.joint.is_none()
        {
            return Err("replace_units needs a roster".into());
        }
        Ok(())
    }
}

impl Pack {
    fn location(path: &Path) -> Result<(&Path, &str)> {
        if path.is_file() && path.extension().is_some_and(|e| e == "toml") {
            Ok((
                path.parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new(".")),
                path.file_name()
                    .and_then(|f| f.to_str())
                    .ok_or("invalid manifest name")?,
            ))
        } else {
            Ok((path, "manifest.toml"))
        }
    }
    fn open(path: &Path) -> Result<Self> {
        let (dir, file) = Self::location(path)?;
        let root = dir
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut lock = LockedPack {
            id: String::new(),
            version: String::new(),
            api_version: 1,
            files: BTreeMap::new(),
        };
        let text = read(&root, file, &mut lock)?;
        let manifest: Manifest =
            toml::from_str(&text).map_err(|e| format!("{}/{file}: {e}", dir.display()))?;
        manifest
            .check()
            .map_err(|e| format!("{}/{file}: {e}", dir.display()))?;
        if !name(&manifest.id) || manifest.api_version != 1 {
            return Err(format!(
                "invalid id or unsupported API in {}",
                path.display()
            ));
        }
        let version = Version::parse(&manifest.version)
            .map_err(|e| format!("{} version: {e}", manifest.id))?;
        lock.id = manifest.id.clone();
        lock.version = manifest.version.clone();
        for dep in manifest
            .depends
            .iter()
            .chain(&manifest.optional)
            .chain(&manifest.conflicts)
        {
            let (id, _) = requirement(dep)?;
            if id == manifest.id {
                return Err(format!("{} refers to itself", manifest.id));
            }
        }
        Ok(Self {
            root,
            manifest,
            version,
            lock,
        })
    }
}

fn requirement(text: &str) -> Result<(&str, VersionReq)> {
    let (id, req) = text.split_once('@').unwrap_or((text, "*"));
    if !name(id) {
        return Err(format!("invalid dependency {text}"));
    }
    Ok((
        id,
        VersionReq::parse(req).map_err(|e| format!("{text}: {e}"))?,
    ))
}

fn order(selected: &Selected) -> Result<Vec<String>> {
    let mut roots = selected
        .iter()
        .filter_map(|(id, p)| p.manifest.is_root().then_some(id));
    let base = roots.next().ok_or("base scenario missing")?;
    if let Some(other) = roots.next() {
        return Err(format!(
            "select exactly one base scenario: {base} and {other}"
        ));
    }
    let mut edges = BTreeMap::new();
    for (id, p) in selected {
        let m = &p.manifest;
        let mut deps = BTreeSet::new();
        if id != base {
            deps.insert(base.clone());
        }
        for entry in m.depends.iter().chain(&m.optional) {
            let (target, req) = requirement(entry)?;
            if let Some(other) = selected.get(target) {
                if !m.appearance() && other.manifest.appearance() {
                    return Err(format!("{id} cannot depend on appearance pack {target}"));
                }
                if !req.matches(&other.version) {
                    return Err(format!("{id} requires {entry}, found {}", other.version));
                }
                deps.insert(target.to_owned());
            } else if m.depends.contains(entry) {
                return Err(format!("{id} missing dependency {entry}"));
            }
        }
        for entry in &m.conflicts {
            let (target, req) = requirement(entry)?;
            if selected
                .get(target)
                .is_some_and(|p| req.matches(&p.version))
            {
                return Err(format!("{id} conflicts with {entry}"));
            }
        }
        edges.insert(id.clone(), deps);
    }
    let mut result = Vec::new();
    let mut done = BTreeSet::new();
    while !edges.is_empty() {
        let Some((id, _)) = edges.iter().find(|(_, deps)| deps.is_subset(&done)) else {
            return Err(format!("cyclic dependencies: {edges:?}"));
        };
        let id = id.clone();
        edges.remove(&id);
        done.insert(id.clone());
        result.push(id);
    }
    Ok(result)
}

/// Select one version for each requested package. Prefer higher versions
/// in sorted package-ID order, backtrack if a dependency or conflict fails.
fn resolve<'a>(groups: &[Vec<&'a Pack>], chosen: &mut Selected<'a>) -> Result<Vec<String>> {
    let Some((group, rest)) = groups.split_first() else {
        return order(chosen);
    };
    let mut reason = String::new();
    for pack in group {
        chosen.insert(pack.manifest.id.clone(), pack);
        match resolve(rest, chosen) {
            Ok(ids) => return Ok(ids),
            Err(e) => reason = e,
        }
        chosen.remove(&pack.manifest.id);
    }
    Err(reason)
}

fn owns(id: &str, key: &str) -> Result<()> {
    if valid_key(key) && key.split_once(':').unwrap().0 == id {
        Ok(())
    } else {
        Err(format!("object {key} outside namespace {id}"))
    }
}

fn object(table: &str, v: &Value) -> Result<String> {
    let key = |field: &str| {
        v.get(field)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{table} needs {field}"))
    };
    match table {
        "countries" | "resources" => v
            .as_str()
            .map(String::from)
            .ok_or("expected stable id".into()),
        "cells" => Ok(key("region")?.into()),
        "lanes" => Ok(format!("{}>{}", key("from")?, key("to")?)),
        "regions" | "events" | "contracts" | "modifiers" => Ok(key("id")?.into()),
        _ => Err(format!("unknown definition table {table}")),
    }
}

fn definitions(
    s: &mut Value,
    data: BTreeMap<String, Vec<Value>>,
    m: &Manifest,
    file: &str,
    profile: &mut Profile,
    base: bool,
) -> Result<()> {
    let id = m.id.as_str();
    for (table, items) in data {
        let list = s
            .get_mut(&table)
            .and_then(Value::as_array_mut)
            .ok_or_else(|| format!("unknown table {table}"))?;
        for item in items {
            let mut key = object(&table, &item)?;
            let mut source = base
                .then(|| profile.sources.get("map/opening").cloned())
                .flatten();
            if base && matches!(table.as_str(), "resources" | "contracts") {
                source = profile
                    .sources
                    .get(&format!("map/{table}"))
                    .cloned()
                    .or(source);
            }
            if matches!(table.as_str(), "cells" | "lanes") {
                let resource = item
                    .get("resource")
                    .and_then(Value::as_str)
                    .ok_or("missing resource")?;
                if base && table == "cells" {
                    source = profile
                        .sources
                        .get(&format!("map/cells/{key}@{resource}"))
                        .cloned()
                        .or(source);
                }
                if list.iter().any(|v| {
                    object(&table, v).is_ok_and(|other| other == key) && v["resource"] == resource
                }) {
                    let short = format!("{table}/{key}");
                    let full = format!("{short}@{resource}");
                    let first = profile
                        .sources
                        .get(&full)
                        .or_else(|| profile.sources.get(&short));
                    return Err(format!(
                        "duplicate {full} from {} and {id}",
                        first.map_or("root", String::as_str)
                    ));
                }
                if list
                    .iter()
                    .any(|v| object(&table, v).is_ok_and(|other| other == key))
                {
                    let previous = list
                        .iter()
                        .find(|v| object(&table, v).is_ok_and(|other| other == key))
                        .unwrap();
                    let old_key = format!("{table}/{key}");
                    if let Some(origin) = profile.sources.remove(&old_key) {
                        let qualified =
                            format!("{old_key}@{}", previous["resource"].as_str().unwrap());
                        if let Some(trace) = &mut profile.trace
                            && let Some(file) = trace.definitions.remove(&old_key)
                        {
                            trace.definitions.insert(qualified.clone(), file);
                        }
                        profile.sources.insert(qualified.clone(), origin);
                        // An earlier patch bound to the then-unique item.
                        // Carry its provenance to the qualified identity.
                        let fields: Vec<_> = profile
                            .sources
                            .keys()
                            .filter(|k| k.starts_with(&format!("{old_key}/")))
                            .cloned()
                            .collect();
                        for path in fields {
                            let value = profile.sources.remove(&path).unwrap();
                            let field = format!("{qualified}{}", &path[old_key.len()..]);
                            if let Some(trace) = &mut profile.trace
                                && let Some(writes) = trace.changes.remove(&path)
                            {
                                trace.changes.insert(field.clone(), writes);
                            }
                            profile.sources.insert(field, value);
                        }
                    }
                    key = format!("{key}@{resource}");
                }
            }
            if !base && !matches!(table.as_str(), "cells" | "lanes") {
                owns(id, &key)?;
            }
            let path = format!("{table}/{key}");
            let owner = source
                .as_deref()
                .and_then(|s| s.split_once('/'))
                .map_or(id, |(pack, _)| pack);
            if let Some(old) = profile.sources.insert(path.clone(), owner.into()) {
                return Err(format!("duplicate {path}: {old} and {id}"));
            }
            if let Some(trace) = &mut profile.trace {
                trace
                    .definitions
                    .insert(path, source.unwrap_or_else(|| format!("{id}/{file}")));
            }
            list.push(item);
        }
    }
    Ok(())
}

fn patch(s: &mut Value, p: Patch, m: &Manifest, profile: &mut Profile) -> Result<()> {
    let Patch {
        table, id, field, ..
    } = &p;
    let (key, resource) = id
        .split_once('@')
        .map_or((id.as_str(), None), |(k, r)| (k, Some(r)));
    let matches = |v: &Value| {
        object(table, v).is_ok_and(|other| other == key)
            && resource.is_none_or(|r| v["resource"] == r)
    };
    let items = s
        .get(table)
        .and_then(Value::as_array)
        .ok_or("unknown patch table")?;
    if items.iter().filter(|v| matches(v)).count() > 1 {
        return Err(format!("ambiguous {table}/{id}, use @resource"));
    }
    let short = format!("{table}/{key}");
    let path = if profile.sources.contains_key(&short) {
        format!("{short}/{field}")
    } else {
        format!("{table}/{id}/{field}")
    };
    if field == "id"
        || (table == "regions" && field == "pick")
        || (matches!(table.as_str(), "cells" | "lanes") && field == "resource")
        || (table == "lanes" && matches!(field.as_str(), "from" | "to"))
        || (table == "cells" && field == "region")
    {
        return Err(format!("immutable key {path}"));
    }
    let item = s
        .get_mut(table)
        .and_then(Value::as_array_mut)
        .and_then(|items| items.iter_mut().find(|v| matches(v)))
        .and_then(|v| v.get_mut(field))
        .ok_or_else(|| format!("unknown patch target {path}"))?;
    write_field(item, path, p, m, profile)
}

fn write_field(
    item: &mut Value,
    path: String,
    p: Patch,
    m: &Manifest,
    profile: &mut Profile,
) -> Result<()> {
    let Patch {
        value, replaces, ..
    } = p;
    if let Some(previous) = profile.sources.get(&path) {
        if replaces.as_ref() != Some(previous)
            || !m
                .depends
                .iter()
                .any(|d| d.split('@').next() == Some(previous.as_str()))
        {
            let origin = profile
                .trace
                .as_ref()
                .and_then(|t| t.changes.get(&path))
                .and_then(|v| v.last())
                .map_or(previous.as_str(), |w| &w.source);
            return Err(format!(
                "conflict {path}: {origin} set {item}, {} wants {value}. Depend on {previous} and specify replaces or disable one pack",
                m.id
            ));
        }
    } else if replaces.is_some() {
        return Err(format!("no earlier patch for {path}"));
    }
    if let Some(trace) = &mut profile.trace {
        trace.changes.entry(path.clone()).or_default().push(Write {
            source: format!("{}/{}", m.id, m.patches.as_deref().unwrap()),
            before: item.clone(),
            after: value.clone(),
        });
    }
    *item = value;
    profile.sources.insert(path, m.id.clone());
    Ok(())
}

fn extend(extra: &mut Extensions, addition: Extensions, id: &str) -> Result<()> {
    for key in addition
        .units
        .iter()
        .map(|u| &u.id)
        .chain(addition.parties.iter().map(|p| &p.id))
        .chain(addition.triggers.iter().map(|t| &t.id))
    {
        owns(id, key)?;
    }
    for (key, v) in addition.adults {
        if extra.adults.insert(key.clone(), v).is_some() {
            return Err(format!("duplicate adults for {key}"));
        }
    }
    for (key, v) in addition.funds {
        if extra.funds.insert(key.clone(), v).is_some() {
            return Err(format!("duplicate funds for {key}"));
        }
    }
    if let Some(book) = addition.campaign {
        for pledge in &book.pledges {
            owns(id, &pledge.id)?;
        }
        for goal in &book.goals {
            owns(id, &goal.id)?;
        }
        if extra.campaign.replace(book).is_some() {
            return Err("multiple campaign definitions".into());
        }
    }
    if let Some(n) = addition.freight {
        for key in n.edges.iter().map(|e| &e.id).chain(n.fleets.keys()) {
            owns(id, key)?;
        }
        if extra.freight.replace(n).is_some() {
            return Err("multiple freight networks".into());
        }
    }
    if let Some(e) = addition.economy {
        for key in e
            .recipes
            .iter()
            .map(|r| &r.id)
            .chain(e.lines.iter().map(|l| &l.id))
            .chain(e.payments.iter().map(|p| &p.id))
        {
            owns(id, key)?;
        }
        if extra.economy.replace(e).is_some() {
            return Err("multiple economy definitions".into());
        }
    }
    if let Some(p) = addition.population
        && extra.population.replace(p).is_some()
    {
        return Err("multiple population definitions".into());
    }
    if let Some(w) = addition.engineering {
        for p in &w.projects {
            owns(id, &p.id)?;
        }
        if extra.engineering.replace(w).is_some() {
            return Err("multiple engineering definitions".into());
        }
    }
    if let Some(book) = addition.rules {
        if let Some(lib) = &book.library {
            for key in lib
                .conditions
                .keys()
                .chain(lib.effects.keys())
                .chain(lib.region_state.keys())
            {
                owns(id, key)?;
            }
        }
        for key in book
            .events
            .iter()
            .map(|r| &r.id)
            .chain(book.variables.keys())
        {
            owns(id, key)?;
        }
        if let Some(existing) = &mut extra.rules {
            if (existing.narrative_limit, existing.narrative_gap_days)
                != (book.narrative_limit, book.narrative_gap_days)
            {
                return Err("rule packs must agree on narrative budgets".into());
            }
            for (key, n) in book.variables {
                if existing.variables.insert(key, n).is_some() {
                    return Err("duplicate rule variable".into());
                }
            }
            if let Some(lib) = book.library {
                // Keys are owned by distinct package namespaces, checked above.
                let target = existing.library.get_or_insert_default();
                target.conditions.extend(lib.conditions);
                target.effects.extend(lib.effects);
                target.region_state.extend(lib.region_state);
            }
            existing.events.extend(book.events);
        } else {
            extra.rules = Some(book);
        }
    }
    if let Some(mut politics) = addition.politics {
        if extra.politics.is_some() {
            return Err("multiple politics definitions".into());
        }
        for group in &mut politics.interest_groups {
            if !group.id.contains(":") {
                group.id = format!("{id}:{}", group.id);
            }
            owns(id, &group.id)?;
        }
        for person in &mut politics.persons {
            if let Some(party) = &mut person.party
                && !party.contains(":")
            {
                *party = format!("{id}:{party}");
            }
            if let Some(party) = &mut person.support_party
                && !party.contains(":")
            {
                *party = format!("{id}:{party}");
            }
            if !person.id.contains(":") {
                person.id = format!("{id}:{}", person.id);
            }
            owns(id, &person.id)?;
        }
        for ap in &mut politics.appointments {
            if !ap.person.contains(":") {
                ap.person = format!("{id}:{}", ap.person);
            }
        }
        for party in &mut politics.parties {
            if !party.id.contains(':') {
                party.id = format!("{id}:{}", party.id);
            }
            owns(id, &party.id)?;
        }
        for region in &mut politics.regions {
            region.shares = std::mem::take(&mut region.shares)
                .into_iter()
                .map(|(key, value)| {
                    let resolved = if key.contains(':') {
                        key
                    } else {
                        format!("{id}:{key}")
                    };
                    (resolved, value)
                })
                .collect();
        }
        extra.politics = Some(politics);
    }
    extra.units.extend(addition.units);
    extra.parties.extend(addition.parties);
    extra.obligations.extend(addition.obligations);
    extra.triggers.extend(addition.triggers);
    Ok(())
}

/// Validate authoring fixtures without opening a playable content bundle.
/// This keeps legacy patch diagnostics testable independently of distribution rules.
pub fn validate_source_fixture(paths: &[PathBuf]) -> Result<Validated> {
    Ok(compile(paths, None)?.opening)
}

pub fn load_packs(paths: &[PathBuf]) -> Result<Validated> {
    Ok(Content::load(paths)?.opening)
}

pub fn load_locked(paths: &[PathBuf], locked: Option<&[LockedPack]>) -> Result<Validated> {
    Ok(Content::load_locked(paths, locked)?.opening)
}

pub(crate) fn compile(paths: &[PathBuf], locked: Option<&[LockedPack]>) -> Result<Content> {
    let mut candidates = BTreeMap::<String, Vec<Pack>>::new();
    for path in paths {
        let p = Pack::open(path)?;
        let variants = candidates.entry(p.manifest.id.clone()).or_default();
        if variants.iter().any(|old| old.version == p.version) {
            return Err(format!("duplicate pack {} {}", p.manifest.id, p.version));
        }
        if variants
            .iter()
            .any(|old| old.manifest.appearance() != p.manifest.appearance())
        {
            return Err(format!(
                "{} mixes logic and appearance versions",
                p.manifest.id
            ));
        }
        variants.push(p);
    }
    if let Some(lock) = locked {
        for item in lock {
            let list = candidates
                .get_mut(&item.id)
                .ok_or_else(|| format!("missing {} {}", item.id, item.version))?;
            list.retain(|p| p.manifest.version == item.version);
            if list.is_empty() {
                return Err(format!(
                    "{} requires locked version {}",
                    item.id, item.version
                ));
            }
        }
    }
    let (visual, logic): (Vec<Vec<&Pack>>, Vec<Vec<&Pack>>) = candidates
        .values_mut()
        .map(|g| {
            g.sort_by(|a, b| b.version.cmp(&a.version));
            g.iter().collect::<Vec<_>>()
        })
        .partition(|g| g[0].manifest.appearance());
    let mut selected = Selected::new();
    // A skin must never select a different simulation version.
    let mut order = resolve(&logic, &mut selected)?;
    if !visual.is_empty() {
        order = resolve(&visual, &mut selected)?;
    }
    assemble(&order, &selected, locked)
}

fn assemble(
    order: &[String],
    selected: &Selected,
    locked: Option<&[LockedPack]>,
) -> Result<Content> {
    let mut profile = Profile::default();
    let mut map = layers::build(order, selected, &mut profile)?;
    profile.load_resources(|id, file| read_bytes(&selected[id].root, file, id))?;
    let mut systems = systems::Registry::default();
    if profile
        .packs
        .iter()
        .any(|p| selected[&p.id].manifest.format == Some(3))
    {
        profile.trace = Some(Trace::default());
    }
    let mut extra = map
        .as_mut()
        .map(|m| std::mem::take(&mut m.opening.extensions))
        .unwrap_or_default();
    let mut scenario = None;
    let locks = std::mem::take(&mut profile.packs);
    for mut lock in locks {
        let pack = selected[&lock.id];
        let id = &pack.manifest.id;
        let m = &pack.manifest;
        macro_rules! json {
            ($file:expr,$ty:ty) => {{
                let data = read(&pack.root, $file, &mut lock)?;
                if m.format == Some(3) {
                    strict::parse::<$ty>(&data)
                } else {
                    serde_json::from_str::<$ty>(&data)
                }
                .map_err(|e| format!("{id}/{}: {e}", $file))?
            }};
        }
        if m.is_root() {
            let input = if let Some(file) = &m.scenario {
                json!(file, Scenario)
            } else {
                map.as_ref().unwrap().opening.scenario().clone()
            };
            let mut data = serde_json::to_value(input).map_err(|e| e.to_string())?;
            let mut tables = BTreeMap::new();
            for (key, v) in data.as_object_mut().unwrap() {
                if let Some(list) = v.as_array_mut() {
                    tables.insert(key.clone(), std::mem::take(list));
                }
            }
            let file = m
                .scenario
                .as_deref()
                .unwrap_or_else(|| &m.map.as_ref().unwrap().source);
            // Embedded geography is selected by the locked manifest, not a file in the mod.
            let file = if m.map.is_some() && file == "earth-v1" {
                m.map
                    .as_ref()
                    .unwrap()
                    .opening
                    .as_ref()
                    .unwrap_or_else(|| pack.lock.files.keys().next().unwrap())
            } else {
                file
            };
            definitions(&mut data, tables, m, file, &mut profile, true)?;
            scenario = Some(data);
        }
        let s = scenario.as_mut().ok_or("missing scenario")?;
        if let Some(file) = &m.definitions {
            let mut tables = json!(file,BTreeMap<String,Vec<Value>>);
            if m.format == Some(3) {
                tables.retain(|table, rows| {
                    if !table.contains('.') {
                        return true;
                    }
                    systems.add(m, table, std::mem::take(rows));
                    false
                });
            }
            definitions(s, tables, m, file, &mut profile, false)
                .map_err(|e| format!("{id}/{file}: {e}"))?;
        }
        if let Some(file) = &m.rules {
            let rules = json!(file, Vec<Modifier>);
            let values = rules
                .into_iter()
                .map(|r| serde_json::to_value(r).unwrap())
                .collect();
            definitions(
                s,
                BTreeMap::from([("modifiers".into(), values)]),
                m,
                file,
                &mut profile,
                false,
            )?;
        }
        if let Some(file) = &m.patches {
            for change in json!(file, Vec<Patch>) {
                if m.format == Some(3) && change.table.contains('.') {
                    systems.patch(m, change);
                    continue;
                }
                patch(s, change, m, &mut profile).map_err(|e| format!("{id}/{file}: {e}"))?;
            }
        }
        if let Some(file) = &m.extensions {
            let extension = json!(file, Extensions);
            if extension.campaign.is_some() && m.format != Some(3) {
                return Err(format!("{id}/{file}: campaign requires format 3"));
            }
            if m.format != Some(3)
                && extension
                    .rules
                    .as_ref()
                    .is_some_and(|b| b.library.is_some())
            {
                return Err(format!(
                    "{id}/{file}: rule library requires manifest format 3"
                ));
            }
            if !extension.units.is_empty()
                && map.as_ref().is_some_and(|m| m.opening.army().is_some())
            {
                return Err(format!("{id}/{file}: units conflict with army roster"));
            }
            for (role, present) in [
                ("population", extension.population.is_some()),
                ("engineering", extension.engineering.is_some()),
                ("freight", extension.freight.is_some()),
                ("economy", extension.economy.is_some()),
                ("funds", !extension.funds.is_empty()),
            ] {
                if present && let Some(origin) = profile.sources.get(&format!("map/{role}")) {
                    return Err(format!("conflict {role}: {origin} and {id}/{file}"));
                }
            }
            // Legacy packs retain their acceptance rules. On a failed merge
            // include the earlier provider even when no trace is serialized.
            let conflict = systems.provider(&extension, &format!("{id}/{file}")).err();
            if profile.trace.is_some()
                && let Some(e) = &conflict
            {
                return Err(e.clone());
            }
            extend(&mut extra, extension, id)
                .map_err(|e| conflict.unwrap_or_else(|| format!("{id}/{file}: {e}")))?;
            profile
                .sources
                .insert(format!("extensions/{id}"), format!("{id}/{file}"));
        }
        profile.packs.push(lock);
    }
    if let Some(lock) = locked {
        check_lock(lock, &profile.packs)?;
    }
    let data =
        serde_json::from_value(scenario.unwrap()).map_err(|e| format!("merged scenario: {e}"))?;
    if profile.trace.is_some() {
        systems.apply(
            &mut extra,
            map.as_mut().map(|c| &mut c.opening),
            &mut profile,
        )?;
        validate_profile(&profile)?;
    }
    let sources: BTreeMap<_, _> = profile
        .sources
        .iter()
        .filter_map(|(key, path)| {
            key.strip_prefix("extensions/")
                .map(|id| (id.to_owned(), path.clone()))
        })
        .collect();
    let diagnose = |e: String| {
        if let Some((id, _)) = e.split_once(':')
            && let Some(file) = sources.get(id)
        {
            return format!("{file}: {e}");
        }
        systems.diagnose(e)
    };
    if let Some(mut compiled) = map {
        compiled.opening.scenario = data;
        compiled.opening.extensions = extra;
        compiled.opening.profile = profile;
        compiled.opening = compiled.opening.revalidate().map_err(diagnose)?;
        compiled.atlas.signature.scenario = compiled.opening.digest();
        compiled.report.signature = compiled.atlas.signature.clone();
        compiled.report.reconcile(&compiled.opening)?;
        return Ok(compiled.into());
    }
    let mut validated =
        Validated::validate_scenario(data, vec![], extra.freight.as_ref()).map_err(diagnose)?;
    extra.normalize();
    extra.check(validated.scenario()).map_err(diagnose)?;
    validated.extensions = extra;
    validated.profile = profile;
    Ok(Content::plain(validated))
}

pub fn check_lock(expected: &[LockedPack], actual: &[LockedPack]) -> Result<()> {
    for item in expected {
        if !actual.iter().any(|p| p.id == item.id) {
            return Err(format!("missing pack {} {}", item.id, item.version));
        }
    }
    if let Some(extra) = actual
        .iter()
        .find(|p| !expected.iter().any(|item| item.id == p.id))
    {
        return Err(format!("unexpected pack {}", extra.id));
    }
    for (i, item) in expected.iter().enumerate() {
        let other = actual
            .iter()
            .find(|p| p.id == item.id)
            .ok_or_else(|| format!("missing pack {} {}", item.id, item.version))?;
        if item.version != other.version || item.api_version != other.api_version {
            return Err(format!(
                "{}: expected version {} API {}, found {} API {}",
                item.id, item.version, item.api_version, other.version, other.api_version
            ));
        }
        if let Some(file) = item
            .files
            .keys()
            .chain(other.files.keys())
            .find(|f| item.files.get(*f) != other.files.get(*f))
        {
            return Err(format!("changed pack file {}/{file}", item.id));
        }
        if actual.get(i) != Some(item) {
            return Err(format!("pack order changed near {}", item.id));
        }
    }
    if let Some(extra) = actual.get(expected.len()) {
        return Err(format!("unexpected pack {}", extra.id));
    }
    Ok(())
}
