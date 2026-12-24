//! I04-I05 project templates. Material and cash costs use hundredths.
use super::{Extensions, Result, Scenario};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Engineering {
    pub projects: Vec<Project>,
    pub budgets: BTreeMap<String, EngineeringBudget>,
    pub builders: BTreeMap<String, u64>,
    pub recipe_groups: BTreeMap<String, String>,
    pub refit_days: [u32; 2],
    pub retained_bp: [u16; 2],
    pub dismantle_days: u32,
    pub install_days: u32,
    pub proficiency_start: u16,
    pub proficiency_gain: u16,
    pub maintenance: FacilityMaintenance,
    #[serde(default)]
    pub damage: BTreeMap<String, BTreeMap<DamageCause, u64>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageCause {
    Maintenance,
    Combat,
    Accident,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineeringBudget {
    pub limit: u64,
    pub first: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacilityMaintenance {
    pub cash_centi: u64,
    pub materials_centi: BTreeMap<String, u64>,
    pub grace_days: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: String,
    pub region: String,
    pub work: u64,
    pub cash_centi_per_work: u64,
    pub materials_centi_per_work: BTreeMap<String, u64>,
    pub priority: u16,
    #[serde(default)]
    pub active: bool,
    pub effect: ProjectEffect,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProjectEffect {
    Build {
        machines: u64,
        jobs: u64,
        power: u64,
    },
    Repair {
        machines: u64,
        cause: DamageCause,
    },
    Refit {
        line: String,
        recipe: String,
    },
    Relocate {
        line: String,
        contract: String,
    },
    Procure {
        contract: String,
        machines: u64,
    },
}
impl Engineering {
    pub(crate) fn normalize(&mut self) {
        self.projects.sort_by(|a, b| a.id.cmp(&b.id));
    }
    pub(crate) fn check(&self, s: &Scenario, x: &Extensions) -> Result<()> {
        let e = x
            .economy
            .as_ref()
            .ok_or("engineering requires an economy")?;
        if self.budgets.len() != s.countries.len()
            || s.countries
                .iter()
                .any(|c| !self.budgets.contains_key(c) || !self.builders.contains_key(c))
            || self.builders.keys().any(|c| !s.countries.contains(c))
            || self.refit_days.contains(&0)
            || self.dismantle_days == 0
            || self.install_days == 0
            || self.proficiency_start == 0
            || self.proficiency_start > 10000
            || self.proficiency_gain > 10000
            || self.retained_bp.iter().any(|n| *n > 10000)
            || self.maintenance.grace_days == 0
            || self.recipe_groups.len() != e.recipes.len()
            || e.recipes
                .iter()
                .any(|r| self.recipe_groups.get(&r.id).is_none_or(String::is_empty))
        {
            return Err("invalid engineering policy, delays or recipe groups".into());
        }
        let materials =
            |m: &BTreeMap<String, u64>| m.iter().all(|(k, n)| e.load.contains_key(k) && *n > 0);
        if !materials(&self.maintenance.materials_centi) {
            return Err("invalid maintenance resources".into());
        }
        for (key, damage) in &self.damage {
            let count = damage
                .values()
                .try_fold(0u64, |a, b| a.checked_add(*b).ok_or("damage overflow"))?;
            if e.sites.get(key).is_none_or(|s| count > s.machines) {
                return Err("invalid initial facility damage".into());
            }
        }
        let mut ids = BTreeSet::new();
        let mut contracts = BTreeSet::new();
        for p in &self.projects {
            if !super::packs::valid_key(&p.id)
                || !ids.insert(&p.id)
                || !s.regions.iter().any(|r| r.id == p.region)
                || p.work == 0
                || !materials(&p.materials_centi_per_work)
                || p.work.checked_mul(p.cash_centi_per_work).is_none()
                || p.materials_centi_per_work
                    .values()
                    .any(|n| p.work.checked_mul(*n).is_none())
            {
                return Err(format!("invalid project {}", p.id));
            }
            let line = |key: &str| e.lines.iter().find(|l| l.id == key);
            let contract = |key: &String| s.contracts.iter().find(|c| &c.id == key);
            let max_work = p
                .work
                .max(u64::from(*self.refit_days.iter().max().unwrap()))
                .max(u64::from(self.dismantle_days) + u64::from(self.install_days));
            if max_work.checked_mul(p.cash_centi_per_work).is_none()
                || p.materials_centi_per_work
                    .values()
                    .any(|n| max_work.checked_mul(*n).is_none())
                || matches!(
                    p.effect,
                    ProjectEffect::Relocate { .. } | ProjectEffect::Procure { .. }
                ) && p.materials_centi_per_work.contains_key(&e.equipment)
            {
                return Err("invalid project precision or delivery material use".into());
            }
            let valid = match &p.effect {
                ProjectEffect::Build {
                    machines,
                    jobs,
                    power,
                } => {
                    *machines > 0
                        && machines
                            .checked_add(*jobs)
                            .and_then(|v| v.checked_add(*power))
                            .is_some()
                }
                ProjectEffect::Repair { machines, .. } => {
                    *machines > 0 && e.sites.contains_key(&p.region)
                }
                ProjectEffect::Refit { line: key, recipe } => {
                    line(key).is_some() && e.recipes.iter().any(|r| &r.id == recipe)
                }
                ProjectEffect::Relocate {
                    line: key,
                    contract: key2,
                } => {
                    line(key).is_some()
                        && contract(key2).is_some_and(|c| {
                            c.from == p.region
                                && c.resource == e.equipment
                                && c.supplier == c.recipient
                                && x.freight.as_ref().is_some_and(|n| {
                                    n.terms.get(key2).is_some_and(|t| t.unit_price == 0)
                                })
                        })
                }
                ProjectEffect::Procure {
                    contract: key,
                    machines,
                } => {
                    *machines > 0
                        && contract(key).is_some_and(|c| {
                            c.to == p.region
                                && c.resource == e.equipment
                                && c.quantity == *machines
                                && x.freight
                                    .as_ref()
                                    .is_some_and(|n| n.terms.contains_key(key))
                        })
                }
            };
            if !valid {
                return Err(format!("invalid project effect {}", p.id));
            }
            if let ProjectEffect::Relocate { contract, .. }
            | ProjectEffect::Procure { contract, .. } = &p.effect
                && !contracts.insert(contract)
            {
                return Err("a delivery contract can serve only one project".into());
            }
        }
        Ok(())
    }
}
