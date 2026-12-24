//! Versioned, bounded declarative rules. No executable code is loaded.
use super::{Extensions, Result, Scenario};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleBook {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<RuleLibrary>,
    pub events: Vec<Rule>,
    pub variables: BTreeMap<String, i64>,
    pub narrative_limit: u32,
    pub narrative_gap_days: u32,
}
pub type RegionState = BTreeMap<String, BTreeMap<String, i64>>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleLibrary {
    pub conditions: BTreeMap<String, Condition>,
    pub effects: BTreeMap<String, Vec<RuleEffect>>,
    pub region_state: RegionState,
}

#[derive(Default)]
pub struct ResolvedEffects {
    pub effects: Vec<RuleEffect>,
    pub paths: Vec<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleHook {
    DayStart,
    Delivery,
    DayEnd,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    Automatic,
    Notice,
    Alert,
    Agenda,
    Crisis,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub root: String,
    pub title: String,
    pub region: String,
    pub hook: RuleHook,
    pub kind: RuleKind,
    pub days: [u32; 2],
    pub every_days: u32,
    pub cooldown_days: u32,
    pub max_fires: u32,
    pub priority: u16,
    pub lifetime_days: u32,
    pub when: Condition,
    #[serde(default)]
    pub valid_while: Condition,
    #[serde(default)]
    pub effects: Vec<RuleEffect>,
    #[serde(default)]
    pub options: Vec<RuleOption>,
    #[serde(default)]
    pub scheduled_only: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleOption {
    pub id: String,
    pub title: String,
    pub when: Condition,
    pub effects: Vec<RuleEffect>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    #[default]
    Always,
    Named {
        key: String,
    },
    All {
        terms: Vec<Condition>,
    },
    Any {
        terms: Vec<Condition>,
    },
    Not {
        term: Box<Condition>,
    },
    Compare {
        query: RuleQuery,
        op: Comparison,
        value: i64,
    },
    Controller {
        region: String,
        country: String,
    },
    Chance {
        basis_points: u16,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RuleQuery {
    Day,
    Tick,
    RegionState { key: String, region: String },
    Produced { region: String, resource: String },
    ProductionBp { region: String, resource: String },
    LawLevel { group: super::LawGroup },
    Stock { region: String, resource: String },
    Cash { region: String },
    Population { region: String, age: u8 },
    Workers { region: String, sector: u8 },
    Satisfaction { region: String, resource: String },
    ProjectProgress { project: String },
    ProjectDone { project: String },
    Delivered { contract: String },
    Outstanding { contract: String },
    Variable { key: String },
    Fired { event: String },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportSource {
    Person,
    Policy,
    ScarcityOrCrisis,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RuleEffect {
    Invoke {
        key: String,
    },
    AddState {
        key: String,
        region: String,
        delta: i64,
    },
    SetState {
        key: String,
        region: String,
        value: i64,
    },
    Variable {
        key: String,
        delta: i64,
    },
    Resource {
        region: String,
        resource: String,
        delta: i64,
    },
    Cash {
        region: String,
        delta: i64,
    },
    Production {
        region: String,
        resource: String,
        basis_points: i64,
        days: u32,
        cap: Option<u64>,
    },
    RepairRatio {
        region: String,
        basis_points: u16,
    },
    Project {
        project: String,
        action: ProjectAction,
    },
    Schedule {
        event: String,
        hours: u32,
    },
    SupportTransfer {
        region: String,
        from: Option<String>,
        to: Option<String>,
        amount: u32,
        source: SupportSource,
    },
    Law {
        group: super::LawGroup,
        level: u8,
        duration_days: u32,
    },
    RenewLaw {
        group: super::LawGroup,
        duration_days: u32,
    },
    Appoint {
        role: super::CabinetRole,
        person: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectAction {
    Start,
    Pause,
    Resume,
    Cancel,
}

fn namespace(key: &str) -> &str {
    key.split_once(':').map_or("", |(prefix, _)| prefix)
}
impl RuleBook {
    /// Expand before reserving costs so a named group has exactly the same
    /// ordering, support batch and atomicity as the corresponding inline list.
    pub fn resolve(&self, id: &str, effects: &[RuleEffect]) -> Result<ResolvedEffects> {
        let mut result = ResolvedEffects::default();
        self.expand(id, effects, &mut Vec::new(), &mut result, &mut 0)?;
        Ok(result)
    }

    fn expand(
        &self,
        id: &str,
        effects: &[RuleEffect],
        path: &mut Vec<String>,
        result: &mut ResolvedEffects,
        nodes: &mut usize,
    ) -> Result<()> {
        for effect in effects {
            *nodes += 1;
            if *nodes > 128 {
                return Err(format!("{id}: effect expansion exceeds 128 nodes"));
            }
            if let RuleEffect::Invoke { key } = effect {
                let group = self
                    .library
                    .as_ref()
                    .and_then(|lib| lib.effects.get(key))
                    .filter(|_| namespace(key) == namespace(id))
                    .ok_or_else(|| format!("{id}: unknown or foreign effect group {key}"))?;
                if path.len() >= 16 || path.contains(key) {
                    return Err(format!("{id}: recursive or too deep effect group {key}"));
                }
                path.push(key.clone());
                self.expand(id, group, path, result, nodes)?;
                path.pop();
            } else {
                if result.effects.len() >= 64 {
                    return Err(format!("{id}: more than 64 expanded effects"));
                }
                result.effects.push(effect.clone());
                if self.library.is_some() {
                    result.paths.push(path.clone());
                }
            }
        }
        Ok(())
    }

    fn has_state(&self, id: &str, key: &str, region: &str) -> bool {
        namespace(id) == namespace(key)
            && self
                .library
                .as_ref()
                .and_then(|lib| lib.region_state.get(key))
                .is_some_and(|m| m.contains_key(region))
    }

    pub(crate) fn normalize(&mut self) {
        self.events.sort_by(|a, b| a.id.cmp(&b.id));
        for event in &mut self.events {
            event.options.sort_by(|a, b| a.id.cmp(&b.id));
        }
    }
    pub(crate) fn check(&self, s: &Scenario, x: &Extensions) -> Result<()> {
        if self.events.len() > 10000
            || self.narrative_limit > 10000
            || self.narrative_gap_days > 36500
            || self.variables.keys().any(|k| !super::packs::valid_key(k))
        {
            return Err("invalid declarative rule limits or variables".into());
        }
        if let Some(lib) = &self.library {
            if lib.conditions.len() + lib.effects.len() + lib.region_state.len() > 10000
                || lib.region_state.values().map(BTreeMap::len).sum::<usize>() > 100000
            {
                return Err("rule library exceeds definition or state limit".into());
            }
            for key in lib
                .conditions
                .keys()
                .chain(lib.effects.keys())
                .chain(lib.region_state.keys())
            {
                if !super::packs::valid_key(key) {
                    return Err(format!("invalid rule library key {key}"));
                }
            }
            for (key, regions) in &lib.region_state {
                if regions.is_empty()
                    || regions
                        .keys()
                        .any(|k| !s.regions.iter().any(|r| &r.id == k))
                {
                    return Err(format!("{key}: empty or unknown state region"));
                }
            }
            for (key, condition) in &lib.conditions {
                self.check_condition(condition, key, s, x, 0, &mut 0)
                    .map_err(|e| format!("{key} library.conditions: {e}"))?;
            }
            for (key, effects) in &lib.effects {
                if effects.is_empty() {
                    return Err(format!("{key}: empty effect group"));
                }
                self.check_effects(effects, key, None, s, x)
                    .map_err(|e| format!("{key} library.effects: {e}"))?;
            }
        }
        let mut ids = BTreeSet::new();
        for rule in &self.events {
            let fail = |why: &str| format!("{} rules.events: {why}", rule.id);
            if !super::packs::valid_key(&rule.id) || !ids.insert(&rule.id) {
                return Err(fail("invalid or duplicate id"));
            }
            if !super::packs::valid_key(&rule.root) || namespace(&rule.root) != namespace(&rule.id)
            {
                return Err(fail("root must be a stable key in this pack"));
            }
            if rule.title.is_empty() || rule.title.len() > 512 {
                return Err(fail("title must be 1..512 UTF-8 bytes"));
            }
            if !s.regions.iter().any(|r| r.id == rule.region) {
                return Err(fail(&format!(
                    "region={} unknown, use a scenario region key",
                    rule.region
                )));
            }
            if rule.days[0] == 0 || rule.days[0] > rule.days[1] || rule.days[1] > s.days {
                return Err(fail(&format!(
                    "days={:?}, expected 1 <= start <= end <= {}",
                    rule.days, s.days
                )));
            }
            if rule.every_days == 0 {
                return Err(fail("every_days must be positive"));
            }
            if !(1..=10000).contains(&rule.max_fires) {
                return Err(fail("max_fires must be 1..10000"));
            }
            if !(1..=36500).contains(&rule.lifetime_days) {
                return Err(fail("lifetime_days must be 1..36500"));
            }
            if rule.effects.len() > 64 || rule.options.len() > 8 {
                return Err(fail("at most 64 effects and 8 options"));
            }
            let choice = matches!(rule.kind, RuleKind::Agenda | RuleKind::Crisis);
            if choice && (rule.options.len() < 2 || !rule.effects.is_empty())
                || !choice && !rule.options.is_empty()
                || rule.kind != RuleKind::Automatic && !rule.effects.is_empty()
            {
                return Err(fail(
                    "kind: agenda/crisis require 2..8 options, only automatic accepts event effects",
                ));
            }
            for (field, condition) in [("when", &rule.when), ("valid_while", &rule.valid_while)] {
                self.check_condition(condition, &rule.id, s, x, 0, &mut 0)
                    .map_err(|e| fail(&format!("{field}: {e}")))?;
            }
            let mut options = BTreeSet::new();
            for option in &rule.options {
                let issue = |why: &str| fail(&format!("options[{}].{why}", option.id));
                if !super::packs::valid_key(&option.id)
                    || namespace(&option.id) != namespace(&rule.id)
                    || !options.insert(&option.id)
                {
                    return Err(issue("id must be unique and belong to this pack"));
                }
                if option.title.is_empty() || option.title.len() > 512 {
                    return Err(issue("title must be 1..512 UTF-8 bytes"));
                }
                if option.effects.len() > 64 {
                    return Err(issue("effects exceeds 64 entries"));
                }
                self.check_condition(&option.when, &rule.id, s, x, 0, &mut 0)
                    .map_err(|e| issue(&format!("when: {e}")))?;
                self.check_effects(&option.effects, &rule.id, Some(&rule.region), s, x)
                    .map_err(|e| issue(&format!("effects: {e}")))?;
            }
            self.check_effects(&rule.effects, &rule.id, Some(&rule.region), s, x)
                .map_err(|e| fail(&format!("effects: {e}")))?;
        }
        Ok(())
    }
    fn check_condition(
        &self,
        condition: &Condition,
        id: &str,
        s: &Scenario,
        x: &Extensions,
        depth: u32,
        nodes: &mut u32,
    ) -> Result<()> {
        *nodes += 1;
        if depth > 16 || *nodes > 128 {
            return Err(format!("{id}: condition exceeds 16 levels or 128 nodes"));
        }
        match condition {
            Condition::Named { key } => {
                let term = self
                    .library
                    .as_ref()
                    .and_then(|lib| lib.conditions.get(key))
                    .filter(|_| namespace(id) == namespace(key))
                    .ok_or_else(|| format!("{id}: unknown or foreign condition {key}"))?;
                self.check_condition(term, id, s, x, depth + 1, nodes)?;
            }
            Condition::All { terms } | Condition::Any { terms } => {
                if terms.is_empty() {
                    return Err("empty boolean condition".into());
                }
                for (i, term) in terms.iter().enumerate() {
                    self.check_condition(term, id, s, x, depth + 1, nodes)
                        .map_err(|e| format!("terms[{i}]: {e}"))?;
                }
            }
            Condition::Not { term } => self.check_condition(term, id, s, x, depth + 1, nodes)?,
            Condition::Controller { region, country } => {
                if !s.regions.iter().any(|r| &r.id == region) || !s.countries.contains(country) {
                    return Err("unknown condition controller".into());
                }
            }
            Condition::Chance { basis_points } => {
                if *basis_points > 10000 {
                    return Err("chance exceeds 10000".into());
                }
            }
            Condition::Compare { query, .. } => self.check_query(query, id, s, x)?,
            Condition::Always => {}
        }
        Ok(())
    }
    fn check_query(&self, query: &RuleQuery, id: &str, s: &Scenario, x: &Extensions) -> Result<()> {
        let known = |key: &str| s.regions.iter().any(|r| r.id == key);
        let project = |key: &str| {
            x.engineering
                .as_ref()
                .is_some_and(|w| w.projects.iter().any(|p| p.id == key))
        };
        let contract = |key: &str| {
            x.freight
                .as_ref()
                .is_some_and(|f| f.terms.contains_key(key))
        };
        let valid = match query {
            RuleQuery::Day | RuleQuery::Tick => true,
            RuleQuery::RegionState { key, region } => self.has_state(id, key, region),
            RuleQuery::ProductionBp { region, resource } => {
                known(region) && s.resources.contains(resource)
            }
            RuleQuery::Produced { region, resource } => {
                known(region)
                    && x.economy
                        .as_ref()
                        .is_some_and(|e| e.load.contains_key(resource))
            }
            RuleQuery::LawLevel { group } => x
                .politics
                .as_ref()
                .is_some_and(|p| p.laws.iter().any(|l| l.group == *group)),
            RuleQuery::Stock { region, resource } => {
                known(region) && s.resources.contains(resource)
            }
            RuleQuery::Cash { region } => known(region),
            RuleQuery::Population { region, age } => {
                known(region) && *age < 3 && x.population.is_some()
            }
            RuleQuery::Workers { region, sector } => {
                known(region) && *sector < 4 && x.population.is_some()
            }
            RuleQuery::Satisfaction { region, resource } => {
                known(region)
                    && x.population
                        .as_ref()
                        .is_some_and(|p| p.needs.contains_key(resource))
            }
            RuleQuery::ProjectProgress { project: key }
            | RuleQuery::ProjectDone { project: key } => project(key),
            RuleQuery::Delivered { contract: key } | RuleQuery::Outstanding { contract: key } => {
                contract(key)
            }
            RuleQuery::Variable { key } => {
                namespace(key) == namespace(id) && self.variables.contains_key(key)
            }
            RuleQuery::Fired { event } => self.events.iter().any(|r| &r.id == event),
        };
        if valid {
            Ok(())
        } else {
            Err(format!(
                "unknown or unavailable query in {id}: {query:?}, check the scenario keys and required systems"
            ))
        }
    }
    fn check_effects(
        &self,
        effects: &[RuleEffect],
        id: &str,
        target: Option<&str>,
        s: &Scenario,
        x: &Extensions,
    ) -> Result<()> {
        let known = |key: &str| s.regions.iter().any(|r| r.id == key);
        for (i, effect) in self.resolve(id, effects)?.effects.iter().enumerate() {
            let valid = match effect {
                RuleEffect::Invoke { .. } => unreachable!(),
                RuleEffect::AddState { key, region, delta } => {
                    *delta != 0 && self.has_state(id, key, region)
                }
                RuleEffect::SetState { key, region, .. } => self.has_state(id, key, region),
                RuleEffect::Variable { key, .. } => {
                    namespace(key) == namespace(id) && self.variables.contains_key(key)
                }
                RuleEffect::Resource {
                    region,
                    resource,
                    delta,
                } => known(region) && s.resources.contains(resource) && *delta != 0,
                RuleEffect::Cash { region, delta } => {
                    known(region) && *delta != 0 && x.economy.is_some()
                }
                RuleEffect::Production {
                    region,
                    resource,
                    basis_points,
                    days,
                    ..
                } => {
                    known(region)
                        && s.resources.contains(resource)
                        && (-10000..=1000000).contains(basis_points)
                        && *days > 0
                        && *days <= 36500
                }
                RuleEffect::RepairRatio {
                    region,
                    basis_points,
                } => known(region) && *basis_points <= 10000,
                RuleEffect::Project { project, .. } => x
                    .engineering
                    .as_ref()
                    .is_some_and(|w| w.projects.iter().any(|p| &p.id == project)),
                RuleEffect::SupportTransfer {
                    region,
                    from,
                    to,
                    amount,
                    ..
                } => {
                    let owner = s.regions.iter().find(|r| &r.id == region).map(|r| &r.owner);
                    let party_ok = |id: &Option<String>| {
                        id.as_ref().is_none_or(|id| {
                            x.politics.as_ref().is_some_and(|p| {
                                p.parties
                                    .iter()
                                    .any(|party| &party.id == id && Some(&party.country) == owner)
                            })
                        })
                    };
                    x.politics.is_some()
                        && known(region)
                        && *amount > 0
                        && *amount <= 1_000_000
                        && from != to
                        && party_ok(from)
                        && party_ok(to)
                }
                RuleEffect::Appoint { role, person } => x.politics.as_ref().is_some_and(|p| {
                    let owner = s
                        .regions
                        .iter()
                        .find(|r| Some(r.id.as_str()) == target)
                        .map(|r| &r.owner);
                    p.persons.iter().any(|candidate| {
                        candidate.id == *person
                            && candidate.roles.contains(role)
                            && owner.is_none_or(|o| &candidate.country == o)
                    })
                }),
                RuleEffect::RenewLaw {
                    group,
                    duration_days,
                } => x.politics.as_ref().is_some_and(|p| {
                    *duration_days > 0
                        && *duration_days <= 36500
                        && p.laws
                            .iter()
                            .any(|law| law.group == *group && law.renewal_window_days > 0)
                }),
                RuleEffect::Law {
                    group,
                    level,
                    duration_days,
                } => x.politics.as_ref().is_some_and(|p| {
                    *level < 3
                        && *duration_days <= 36500
                        && p.laws.iter().any(|law| law.group == *group)
                }),
                RuleEffect::Schedule { event, hours } => {
                    *hours > 0
                        && *hours <= 876000
                        && self
                            .events
                            .iter()
                            .any(|r| &r.id == event && namespace(&r.id) == namespace(id))
                }
            };
            if !valid {
                return Err(format!(
                    "invalid effect in {id} at expanded index {i}: {effect:?}, check references, bounds and required systems"
                ));
            }
        }
        Ok(())
    }
}
