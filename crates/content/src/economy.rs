//! Optional, pack-defined I01-I03 economy for the hourly rules.
use super::{Result, Scenario};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Economy {
    pub primary: String,
    pub equipment: String,
    pub load: BTreeMap<String, u64>,
    pub sites: BTreeMap<String, Site>,
    pub recipes: Vec<Recipe>,
    pub lines: Vec<Line>,
    pub budgets: BTreeMap<String, Budget>,
    #[serde(default)]
    pub payments: Vec<Payment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub population: u64,
    pub jobs: u64,
    pub machines: u64,
    pub power: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub id: String,
    pub inputs: BTreeMap<String, u64>,
    pub output: String,
    pub quantity: u64,
    pub cost: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub id: String,
    pub region: String,
    pub recipe: String,
    pub batches: u32,
    pub priority: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub income_per_thousand: u64,
    pub production_limit: u64,
    #[serde(default)]
    pub research_days: u32,
    #[serde(default)]
    pub research_first: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payment {
    pub id: String,
    pub day: u32,
    pub payer: String,
    pub recipient: String,
    pub amount: u64,
}

impl Economy {
    pub(crate) fn normalize(&mut self) {
        self.lines.sort_by(|a, b| a.id.cmp(&b.id));
        self.recipes.sort_by(|a, b| a.id.cmp(&b.id));
        self.payments
            .sort_by(|a, b| (a.day, &a.id).cmp(&(b.day, &b.id)));
    }
    pub(crate) fn check(&self, s: &Scenario) -> Result<()> {
        if self.load.len() != s.resources.len()
            || !self.load.contains_key(&self.primary)
            || !self.load.contains_key(&self.equipment)
            || self.primary == self.equipment
            || s.resources
                .iter()
                .any(|r| self.load.get(r).is_none_or(|n| *n == 0))
        {
            return Err("specify a primary resource, distinct spare equipment and positive loads for every resource".into());
        }
        if self.budgets.len() != s.countries.len()
            || s.countries.iter().any(|c| !self.budgets.contains_key(c))
        {
            return Err("each country requires one budget".into());
        }
        for (id, site) in &self.sites {
            if !s.regions.iter().any(|r| r.id == *id) || site.jobs > site.population {
                return Err(format!("invalid site or employment in {id}"));
            }
        }
        for c in &s.cells {
            if c.base_output != 0 && !self.sites.contains_key(&c.region) {
                return Err(format!("missing extraction site {}", c.region));
            }
        }
        let mut ids = BTreeSet::new();
        for id in self
            .recipes
            .iter()
            .map(|r| &r.id)
            .chain(self.lines.iter().map(|l| &l.id))
            .chain(self.payments.iter().map(|p| &p.id))
        {
            if !super::packs::valid_key(id) || !ids.insert(id) {
                return Err(format!("invalid or duplicate industrial id {id}"));
            }
        }
        for recipe in &self.recipes {
            if recipe.inputs.is_empty()
                || recipe
                    .inputs
                    .iter()
                    .any(|(id, n)| *n == 0 || !self.load.contains_key(id))
                || recipe.quantity == 0
                || !self.load.contains_key(&recipe.output)
            {
                return Err(format!(
                    "invalid industrial recipe {}: inputs {:?}, output {}",
                    recipe.id, recipe.inputs, recipe.output
                ));
            }
        }
        for l in &self.lines {
            if !self.sites.contains_key(&l.region) || !self.recipes.iter().any(|r| r.id == l.recipe)
            {
                return Err(format!(
                    "unknown site {} or recipe {} on {}",
                    l.region, l.recipe, l.id
                ));
            }
        }
        for p in &self.payments {
            if p.day == 0
                || p.day > s.days
                || p.amount == 0
                || !self.budgets.contains_key(&p.payer)
                || !self.budgets.contains_key(&p.recipient)
                || p.payer == p.recipient
            {
                return Err(format!("invalid scheduled payment {}", p.id));
            }
        }
        Ok(())
    }
}
