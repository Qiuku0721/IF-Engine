//! Format 3 registers typed rows, never arbitrary JSON paths or array offsets.
//! Providers (including generated map defaults) are installed before row edits.
//! Operations on each table retain dependency order. Cross-table references
//! are resolved by the same final checks used when reopening a distribution.
use super::{Extensions, Manifest, Patch, Profile, Result, Validated, owns, write_field};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;

enum Edit {
    Add(Vec<Value>),
    Patch(Patch),
}

#[derive(Default)]
pub(super) struct Registry<'a> {
    edits: BTreeMap<String, Vec<(&'a Manifest, Edit)>>,
    providers: BTreeMap<String, String>,
    touched: BTreeMap<String, String>,
}

#[derive(Clone, Copy)]
enum Shape {
    List(&'static [&'static str]),
    Record,
    Scalar,
}

fn encode(v: &impl Serialize) -> Value {
    serde_json::to_value(v).expect("integer content serializes")
}

fn decode<T: DeserializeOwned>(v: Value, path: &str) -> Result<T> {
    serde_json::from_value(v).map_err(|e| format!("{path}: {e}"))
}

impl Shape {
    fn split(self, mut row: Value) -> Result<(String, Value)> {
        let fields = row.as_object_mut().ok_or("expected an object")?;
        let key = |k: &str| {
            fields
                .get(k)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && !s.contains(['/', '>', '@']))
                .ok_or_else(|| format!("missing or invalid key {k}"))
        };
        if let Self::List(keys) = self {
            let parts = keys.iter().map(|k| key(k)).collect::<Result<Vec<_>>>()?;
            return Ok((parts.join(">"), row));
        }
        let id = key("id")?.to_owned();
        fields.remove("id");
        if let Self::Scalar = self {
            if fields.len() != 1 || !fields.contains_key("value") {
                return Err(format!("{id}: expected only id and value"));
            }
            return Ok((id, fields.remove("value").unwrap()));
        }
        Ok((id, row))
    }
}

impl<'a> Registry<'a> {
    pub(super) fn add(&mut self, m: &'a Manifest, table: &str, rows: Vec<Value>) {
        self.edits
            .entry(table.into())
            .or_default()
            .push((m, Edit::Add(rows)));
    }

    pub(super) fn patch(&mut self, m: &'a Manifest, p: Patch) {
        self.edits
            .entry(p.table.clone())
            .or_default()
            .push((m, Edit::Patch(p)));
    }

    // Most extension books have one provider. These independent collections
    // can have a different provider per key, even in a format 1 pack.
    pub(super) fn provider(&mut self, x: &Extensions, source: &str) -> Result<()> {
        let mut claim = |key: String| -> Result<()> {
            if let Some(first) = self.providers.insert(key.clone(), source.into()) {
                return Err(format!("duplicate {key}: {first} and {source}"));
            }
            Ok(())
        };
        for (role, present) in [
            ("campaign", x.campaign.is_some()),
            ("politics", x.politics.is_some()),
            ("economy", x.economy.is_some()),
            ("population", x.population.is_some()),
            ("engineering", x.engineering.is_some()),
            ("freight", x.freight.is_some()),
        ] {
            if present {
                claim(role.into())?;
            }
        }
        for k in x.funds.keys() {
            claim(format!("economy.funds/{k}"))?;
        }
        for k in x.adults.keys() {
            claim(format!("population.adults/{k}"))?;
        }
        for u in &x.units {
            claim(format!("army.units/{}", u.id))?;
        }
        for p in &x.parties {
            claim(format!("politics.factions/{}", p.id))?;
        }
        for o in &x.obligations {
            claim(format!("freight.obligations/{}", o.contract))?;
        }
        Ok(())
    }

    pub(super) fn diagnose(&self, why: String) -> String {
        let mut matches = self
            .touched
            .iter()
            .filter(|(k, _)| k.split('/').nth(1).is_some_and(|id| why.contains(id)))
            .peekable();
        let rows: Vec<_> = if matches.peek().is_some() {
            matches.collect()
        } else {
            self.touched.iter().collect()
        };
        if rows.is_empty() {
            return why;
        }
        let context = rows
            .iter()
            .map(|(k, s)| format!("{s} {k}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{why}; check definitions and references in {context}")
    }

    fn origin(&self, table: &str, path: &str) -> Result<&str> {
        let role = match table.split_once('.').unwrap().0 {
            "army" => "roster",
            other => other,
        };
        self.providers
            .get(path)
            .or_else(|| self.providers.get(role))
            .map(String::as_str)
            .ok_or_else(|| format!("missing provider for {path}"))
    }

    fn register(profile: &mut Profile, path: &str, source: &str) -> Result<()> {
        let trace = profile.trace.as_mut().unwrap();
        if let Some(first) = trace.definitions.insert(path.into(), source.into()) {
            return Err(format!(
                "duplicate {path}: {first} and {source}. Patch the existing object instead"
            ));
        }
        profile
            .sources
            .insert(path.into(), source.split_once('/').unwrap().0.into());
        Ok(())
    }

    fn update<T: Serialize + DeserializeOwned>(
        &mut self,
        profile: &mut Profile,
        table: &str,
        rows: &mut BTreeMap<String, T>,
        shape: Shape,
        owned: bool,
    ) -> Result<Vec<String>> {
        for id in rows.keys() {
            let path = format!("{table}/{id}");
            Self::register(profile, &path, self.origin(table, &path)?)?;
        }
        let mut added = vec![];
        for (m, edit) in self.edits.remove(table).unwrap_or_default() {
            match edit {
                Edit::Add(items) => {
                    let source = format!("{}/{}", m.id, m.definitions.as_ref().unwrap());
                    for item in items {
                        let (id, value) = shape
                            .split(item)
                            .map_err(|e| format!("{source} {table}: {e}"))?;
                        let path = format!("{table}/{id}");
                        Self::register(profile, &path, &source)?;
                        if owned {
                            owns(&m.id, &id).map_err(|e| format!("{source} {path}: {e}"))?;
                        }
                        let row = decode(value, &format!("{source} {path}"))?;
                        self.touched.insert(path, source.clone());
                        rows.insert(id.clone(), row);
                        added.push(id);
                    }
                }
                Edit::Patch(p) => {
                    let path = format!("{table}/{}/{}", p.id, p.field);
                    let source = format!("{}/{}", m.id, m.patches.as_ref().unwrap());
                    let row = rows
                        .get_mut(&p.id)
                        .ok_or_else(|| format!("{source}: unknown patch target {path}"))?;
                    if p.field == "id"
                        || matches!(shape,Shape::List(keys) if keys.contains(&p.field.as_str()))
                    {
                        return Err(format!("{source}: immutable key {path}"));
                    }
                    let mut value = encode(row);
                    let field = if matches!(shape, Shape::Scalar) {
                        (p.field == "value").then_some(&mut value)
                    } else {
                        value.get_mut(&p.field)
                    }
                    .ok_or_else(|| format!("{source}: unknown patch target {path}"))?;
                    write_field(field, path.clone(), p, m, profile)
                        .map_err(|e| format!("{source}: {e}"))?;
                    *row = decode(value, &format!("{source} {path}"))?;
                }
            }
        }
        Ok(added)
    }

    fn list<T: Serialize + DeserializeOwned>(
        &mut self,
        profile: &mut Profile,
        table: &str,
        rows: &mut Vec<T>,
        keys: &'static [&'static str],
    ) -> Result<()> {
        let shape = Shape::List(keys);
        let mut index = BTreeMap::new();
        let mut order = Vec::with_capacity(rows.len());
        for row in rows.drain(..) {
            let (key, _) = shape.split(encode(&row))?;
            if index.insert(key.clone(), row).is_some() {
                return Err(format!("duplicate {table}/{key}"));
            }
            order.push(key);
        }
        order.extend(self.update(profile, table, &mut index, shape, keys == ["id"])?);
        // Some legacy arrays carry author order (notably research projects).
        rows.extend(order.into_iter().map(|k| index.remove(&k).unwrap()));
        Ok(())
    }

    // Only policy fields can be patched here. Nested tables must go through
    // their own registry entries so replacing a book cannot bypass conflicts.
    fn settings<T: Serialize + DeserializeOwned>(
        &mut self,
        profile: &mut Profile,
        table: &str,
        book: &mut T,
        allowed: &[&str],
    ) -> Result<()> {
        let path = format!("{table}/opening");
        Self::register(profile, &path, self.origin(table, &path)?)?;
        for (m, op) in self.edits.remove(table).unwrap_or_default() {
            let Edit::Patch(p) = op else {
                return Err(format!("{}: {table} accepts only patches to opening", m.id));
            };
            let source = format!("{}/{}", m.id, m.patches.as_ref().unwrap());
            let path = format!("{table}/{}/{}", p.id, p.field);
            if p.id != "opening" || !allowed.contains(&p.field.as_str()) {
                return Err(format!("{source}: unknown patch target {path}"));
            }
            let mut value = encode(book);
            let field = value
                .get_mut(&p.field)
                .ok_or_else(|| format!("unknown field {path}"))?;
            write_field(field, path.clone(), p, m, profile)
                .map_err(|e| format!("{source}: {e}"))?;
            *book = decode(value, &format!("{source} {path}"))?;
        }
        Ok(())
    }

    pub(super) fn apply(
        &mut self,
        x: &mut Extensions,
        opening: Option<&mut Validated>,
        profile: &mut Profile,
    ) -> Result<()> {
        for (path, source) in &profile.sources {
            if let Some(role) = path.strip_prefix("map/") {
                self.providers.insert(role.into(), source.clone());
            }
        }
        if let Some(source) = self.providers.get("source").cloned() {
            self.providers.entry("roster".into()).or_insert(source);
        }
        macro_rules! list {
            ($name:literal, $rows:expr, $($key:literal),+) => {
                self.list(profile, $name, &mut $rows, &[$($key),+])?
            }
        }
        macro_rules! map {
            ($name:literal, $rows:expr, $shape:ident, $owned:literal) => {
                self.update(profile, $name, &mut $rows, Shape::$shape, $owned)?
            };
        }
        list!("army.units", x.units, "id");
        list!("politics.factions", x.parties, "id");
        list!("freight.obligations", x.obligations, "contract");
        map!("economy.funds", x.funds, Scalar, false);
        map!("population.adults", x.adults, Scalar, false);
        if self.edits.contains_key("politics.parties") {
            x.politics.get_or_insert_default();
        }
        if let Some(b) = &mut x.politics {
            list!("politics.parties", b.parties, "id");
            list!("politics.persons", b.persons, "id");
            list!("politics.interest_groups", b.interest_groups, "id");
            list!("politics.regions", b.regions, "region");
            list!("politics.laws", b.laws, "group");
            list!("politics.appointments", b.appointments, "country", "role");
        }
        if let Some(b) = &mut x.population {
            map!("population.regions", b.regions, Record, false);
            map!("population.needs", b.needs, Scalar, false);
            self.settings(
                profile,
                "population.settings",
                b,
                &[
                    "satisfaction_days",
                    "adaptation_days",
                    "demobilization_days",
                    "recovery_days",
                    "transport_load_per_worker",
                ],
            )?;
            if let Some((k, _)) = x
                .adults
                .iter()
                .find(|(k, n)| b.regions.get(*k).is_some_and(|r| r.ages[1] != **n))
            {
                let sources = &profile.trace.as_ref().unwrap().definitions;
                return Err(format!(
                    "conflicting adults for {k}: {} and {}",
                    sources[&format!("population.adults/{k}")],
                    sources[&format!("population.regions/{k}")]
                ));
            }
        }
        if let Some(b) = &mut x.economy {
            map!("economy.load", b.load, Scalar, false);
            map!("economy.sites", b.sites, Record, false);
            map!("economy.budgets", b.budgets, Record, false);
            list!("economy.recipes", b.recipes, "id");
            list!("economy.lines", b.lines, "id");
            list!("economy.payments", b.payments, "id");
        }
        if let Some(b) = &mut x.engineering {
            list!("engineering.projects", b.projects, "id");
            map!("engineering.budgets", b.budgets, Record, false);
            map!("engineering.builders", b.builders, Scalar, false);
            map!("engineering.recipe_groups", b.recipe_groups, Scalar, false);
            map!("engineering.damage", b.damage, Scalar, false);
            self.settings(
                profile,
                "engineering.settings",
                b,
                &[
                    "refit_days",
                    "retained_bp",
                    "dismantle_days",
                    "install_days",
                    "proficiency_start",
                    "proficiency_gain",
                    "maintenance",
                ],
            )?;
        }
        if let Some(b) = &mut x.freight {
            map!("freight.ports", b.ports, Record, false);
            map!("freight.fleets", b.fleets, Scalar, true);
            map!("freight.terms", b.terms, Record, false);
            list!("freight.edges", b.edges, "id");
        }
        if let Some(c) = opening {
            if let Some(b) = &mut c.army {
                map!("army.templates", b.templates, Record, true);
                map!("army.commands", b.commands, Record, true);
                map!("army.postings", b.postings, Record, false);
                map!("army.open_crossings", b.open_crossings, Scalar, false);
                list!("army.roads", b.roads, "from", "to");
                b.roads
                    .sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
            }
            if let Some(b) = &mut c.battle {
                map!("battle.profiles", b.profiles, Record, false);
                map!("battle.depots", b.depots, Scalar, false);
                map!("battle.ground", b.ground, Record, false);
                self.settings(
                    profile,
                    "battle.settings",
                    b,
                    &[
                        "sides",
                        "start_tick",
                        "end_tick",
                        "delivery_limit",
                        "occupation_output_bp",
                    ],
                )?;
            }
            if let Some(b) = &mut c.technology {
                list!("technology.projects", b.projects, "id");
                list!("technology.institutes", b.institutes, "region");
                list!("technology.agreements", b.agreements, "id");
                map!("technology.presets", b.presets, Record, true);
                map!("technology.starting_plans", b.starting_plans, Scalar, false);
                map!("technology.models", b.models, Record, true);
                map!("technology.issue", b.issue, Scalar, false);
                self.settings(
                    profile,
                    "technology.settings",
                    b,
                    &[
                        "ahead_bp_per_day",
                        "pilot_days",
                        "conversion_days",
                        "tooling_cost",
                        "tooling_spares",
                        "delivery_kmh",
                        "delivery_capacity",
                    ],
                )?;
            }
            if let Some(b) = &mut c.joint {
                map!("joint.sectors", b.sectors, Record, false);
                map!("joint.bases", b.bases, Record, false);
                map!("joint.beaches", b.beaches, Scalar, false);
                map!("joint.platforms", b.platforms, Record, false);
                map!("joint.forces", b.forces, Record, true);
                map!("joint.shipping", b.shipping, Scalar, false);
                self.settings(
                    profile,
                    "joint.settings",
                    b,
                    &[
                        "preparation",
                        "repair_points",
                        "repair_cost",
                        "repair_spares",
                    ],
                )?;
            }
            let mut policies = BTreeMap::new();
            if let Some(b) = c.diplomacy.take() {
                policies.insert("opening".into(), b);
            }
            map!("diplomacy.settings", policies, Record, false);
            c.diplomacy = policies.remove("opening");
            if let Some((k, _)) = policies.first_key_value() {
                return Err(self.diagnose(format!("invalid diplomacy settings {k}, use opening")));
            }
        }
        let trace = profile.trace.as_ref().unwrap();
        for (path, changes) in &trace.changes {
            self.touched
                .insert(path.clone(), changes.last().unwrap().source.clone());
        }
        if let Some((table, ops)) = self.edits.first_key_value() {
            let (m, op) = &ops[0];
            let file = match op {
                Edit::Add(_) => &m.definitions,
                Edit::Patch(_) => &m.patches,
            };
            return Err(format!(
                "{}/{}: unknown table or missing system provider for {table}",
                m.id,
                file.as_ref().unwrap()
            ));
        }
        Ok(())
    }
}
