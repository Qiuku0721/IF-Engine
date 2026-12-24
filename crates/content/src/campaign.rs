use crate::{Result, Scenario, Validated};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corridor: Option<Corridor>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pledges: Vec<Pledge>,
    pub goals: Vec<Objective>,
    #[serde(default)]
    pub opponents: BTreeMap<String, Strategy>,
    #[serde(default)]
    pub messages: Frequency,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strategy {
    pub stock_target: u64,
    pub repair_max_bp: u16,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sites: BTreeMap<String, SitePolicy>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitePolicy {
    pub stock_target: u64,
    pub repair_max_bp: u16,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pledge {
    pub id: String,
    pub supplier: String,
    pub recipient: String,
    pub from: String,
    pub to: String,
    pub quantity: u64,
    pub reserve: u64,
    pub due_day: u32,
    pub public: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<String>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    #[default]
    Recommended,
    Focus,
    Weekly,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Objective {
    pub id: String,
    pub title: String,
    pub country: Option<String>,
    pub region: String,
    pub metric: Metric,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub component: bool,
    pub required_days: u32,
    pub deadline: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Metric {
    Stock(u64),
    RepairPoints(u64),
    Control(String),
    Delivered(String),
    All(Vec<String>),
    Any(Vec<String>),
}

impl Validated {
    pub fn computer(&self, key: &str) -> bool {
        self.extensions()
            .campaign
            .as_ref()
            .is_some_and(|c| c.opponents.contains_key(key))
    }
    pub fn playable(&self) -> impl Iterator<Item = &String> {
        self.scenario()
            .countries
            .iter()
            .filter(|key| !self.computer(key))
    }
}
impl Pledge {
    pub fn visible(&self, country: Option<&str>) -> bool {
        self.public || country.is_some_and(|k| k == self.supplier || k == self.recipient)
    }
    pub fn dispatch_day(&self, s: &Scenario) -> u32 {
        self.due_day
            - s.lanes
                .iter()
                .find(|l| l.from == self.from && l.to == self.to)
                .expect("validated pledge lane")
                .travel_days
    }
}
impl Campaign {
    pub fn extended(&self) -> bool {
        !self.pledges.is_empty()
            || self.opponents.values().any(|p| !p.sites.is_empty())
            || self
                .goals
                .iter()
                .any(|g| matches!(g.metric, Metric::All(_) | Metric::Any(_)))
    }
    pub fn target(&self, g: &Objective) -> u64 {
        match &g.metric {
            Metric::Stock(n) | Metric::RepairPoints(n) => *n,
            Metric::Delivered(id) => {
                self.pledges
                    .iter()
                    .find(|p| p.id == *id)
                    .expect("validated pledge")
                    .quantity
            }
            Metric::All(ids) => ids.len() as u64,
            Metric::Any(_) | Metric::Control(_) => 1,
        }
    }
    fn valid_condition(&self, g: &Objective) -> bool {
        if g.component
            && !self.goals.iter().any(|parent| {
                matches!(&parent.metric,
            Metric::All(ids)|Metric::Any(ids) if ids.contains(&g.id))
            })
        {
            return false;
        }
        match &g.metric {
            Metric::Delivered(id) => self.pledges.iter().any(|p| {
                &p.id == id
                    && p.to == g.region
                    && p.visible(g.country.as_deref())
                    && p.due_day == g.deadline
                    && g.required_days == 1
            }),
            Metric::All(refs) | Metric::Any(refs) => {
                !g.component
                    && (2..=16).contains(&refs.len())
                    && refs.iter().collect::<BTreeSet<_>>().len() == refs.len()
                    && refs.iter().all(|id| {
                        self.goals.iter().any(|dep| {
                            &dep.id == id
                                && !matches!(dep.metric, Metric::All(_) | Metric::Any(_))
                                && (dep.country.is_none() || dep.country == g.country)
                                && dep.deadline <= g.deadline
                        })
                    })
            }
            _ => true,
        }
    }
    pub(crate) fn check(&self, s: &Scenario) -> Result<()> {
        if self.goals.is_empty()
            || self.goals.len() > 256
            || s.days > 3660
            || self.opponents.len() >= s.countries.len()
        {
            return Err("invalid campaign dimensions or no playable seats".into());
        }
        for (country, p) in &self.opponents {
            if !s.countries.contains(country)
                || p.repair_max_bp > 10000
                || p.sites.iter().any(|(k, v)| {
                    v.repair_max_bp > p.repair_max_bp
                        || !s
                            .regions
                            .iter()
                            .any(|r| &r.id == k && &r.controller == country)
                })
            {
                return Err(format!("invalid opponent {country}"));
            }
        }
        let mut ids = BTreeSet::new();
        if self.pledges.len() > 64
            || (!self.pledges.is_empty()
                && (s.resources.len() != 1 || !s.contracts.is_empty() || self.corridor.is_some()))
        {
            return Err("pledges require a dedicated single-resource scenario".into());
        }
        let mut slots = BTreeSet::new();
        for p in &self.pledges {
            let lane = s.lanes.iter().find(|l| l.from == p.from && l.to == p.to);
            if !crate::packs::valid_key(&p.id)
                || !ids.insert(&p.id)
                || p.supplier == p.recipient
                || p.quantity == 0
                || p.due_day > s.days
                || !s
                    .regions
                    .iter()
                    .any(|r| r.id == p.from && r.controller == p.supplier)
                || !s
                    .regions
                    .iter()
                    .any(|r| r.id == p.to && r.controller == p.recipient)
                || lane.is_none_or(|l| l.capacity < p.quantity || l.travel_days >= p.due_day)
                || !slots.insert((&p.from, &p.to, p.due_day))
                || p.requires.as_ref().is_some_and(|id| {
                    !self.pledges.iter().any(|prev| {
                        &prev.id == id
                            && prev.due_day < p.dispatch_day(s)
                            && (prev.public
                                || (!p.public
                                    && prev.visible(Some(&p.supplier))
                                    && prev.visible(Some(&p.recipient))))
                    })
                })
            {
                return Err(format!("invalid campaign pledge {}", p.id));
            }
        }
        for g in &self.goals {
            if !crate::packs::valid_key(&g.id)
                || !ids.insert(&g.id)
                || g.title.trim().is_empty()
                || g.title.chars().count() > 64
                || g.title.chars().any(char::is_control)
                || g.country.as_ref().is_some_and(|k| !s.countries.contains(k))
                || !s.regions.iter().any(|r| r.id == g.region)
                || matches!(&g.metric,Metric::Control(k) if !s.countries.contains(k))
                || !self.valid_condition(g)
                || g.required_days == 0
                || g.required_days > g.deadline
                || g.deadline > s.days
            {
                return Err(format!("invalid campaign objective {}", g.id));
            }
        }
        Ok(())
    }
}

/// A short, single-resource relief link. Construction uses the regional repair
/// allocation; each end and the foreign workshop are fixed by the scenario.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corridor {
    pub source: String,
    pub destination: String,
    pub workshop: String,
    pub work: u64,
    pub daily_capacity: u64,
    pub demand: u64,
    pub reserve: u64,
}
impl Validated {
    pub fn corridor(&self) -> Option<&Corridor> {
        self.extensions().campaign.as_ref()?.corridor.as_ref()
    }
    pub(crate) fn check_corridor(&self) -> Result<()> {
        let Some(r) = self.corridor() else {
            return Ok(());
        };
        let s = self.scenario();
        let land = self.geography().ok_or("corridor requires geography")?;
        let index = |k: &String| {
            land.land
                .binary_search(k)
                .map_err(|_| format!("unknown corridor region {k}"))
        };
        let a = index(&r.source)?;
        let b = index(&r.destination)?;
        let z = index(&r.workshop)?;
        if self.diplomacy().is_none()
            || self.extensions().economy.is_some()
            || !land
                .adjacent(a as u32)
                .ok_or("invalid corridor adjacency")?
                .contains(&(b as u32))
            || !land
                .adjacent(z as u32)
                .ok_or("invalid corridor adjacency")?
                .contains(&(b as u32))
            || s.regions[a].controller != s.regions[b].controller
            || s.regions[a].controller == s.regions[z].controller
            || r.work == 0
            || r.daily_capacity == 0
            || r.demand == 0
            || [&r.source, &r.workshop]
                .iter()
                .any(|k| !s.cells.iter().any(|x| x.region == **k && x.base_output > 0))
        {
            return Err("invalid relief corridor topology, production, diplomacy or limits".into());
        }
        Ok(())
    }
}
