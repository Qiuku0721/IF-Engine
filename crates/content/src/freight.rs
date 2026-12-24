use super::{Extensions, Result, Scenario};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Freight {
    pub fuel: String,
    pub ports: BTreeMap<String, Port>,
    pub fleets: BTreeMap<String, u64>,
    pub edges: Vec<Edge>,
    pub terms: BTreeMap<String, Terms>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub loading: u64,
    pub unloading: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub hours: u32,
    pub capacity: u64,
    pub fleet: String,
    pub fuel_per_load: u64,
    #[serde(default)]
    pub permits: Vec<String>,
    #[serde(default)]
    pub closed: Vec<[u64; 2]>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    pub unit_price: u64,
    #[serde(default)]
    pub allow_late: bool,
}

impl Freight {
    pub(crate) fn normalize(&mut self) {
        self.edges.sort_by(|a, b| a.id.cmp(&b.id));
        for e in &mut self.edges {
            e.permits.sort();
            e.permits.dedup();
            e.closed.sort();
        }
    }
    pub(crate) fn check(&self, s: &Scenario, x: &Extensions) -> Result<()> {
        let economy = x
            .economy
            .as_ref()
            .ok_or("freight requires industrial load definitions")?;
        let known = |id: &String| s.regions.iter().any(|r| &r.id == id);
        if !economy.load.contains_key(&self.fuel)
            || self.terms.is_empty()
            || self.ports.keys().any(|key| !known(key))
            || self
                .fleets
                .iter()
                .any(|(key, n)| !super::packs::valid_key(key) || *n == 0)
        {
            return Err("invalid freight fuel, port, fleet or empty contract list".into());
        }
        let mut seen = BTreeSet::new();
        for e in &self.edges {
            if !super::packs::valid_key(&e.id)
                || !seen.insert(&e.id)
                || !known(&e.from)
                || !known(&e.to)
                || e.from == e.to
                || e.hours == 0
                || e.capacity == 0
                || !self.fleets.contains_key(&e.fleet)
                || e.permits.iter().any(|p| !s.countries.contains(p))
                || e.closed.iter().any(|[a, b]| a >= b)
            {
                return Err(format!("invalid freight edge {}", e.id));
            }
        }
        for (key, terms) in &self.terms {
            let contract = s
                .contracts
                .iter()
                .find(|c| &c.id == key)
                .ok_or_else(|| format!("unknown freight contract {key}"))?;
            if x.obligations.iter().any(|o| &o.contract == key)
                || terms.unit_price.checked_mul(contract.quantity).is_none()
            {
                return Err(format!(
                    "conflicting initial holdings or price overflow in {key}"
                ));
            }
            let weight = *economy
                .load
                .get(&contract.resource)
                .ok_or("unknown cargo resource")?;
            if weight.checked_mul(contract.quantity).is_none() {
                return Err(format!("total load overflow for {key}"));
            }
            let mut reached = BTreeSet::from([&contract.from]);
            loop {
                let before = reached.len();
                for edge in &self.edges {
                    if reached.contains(&edge.from)
                        && edge.capacity >= weight
                        && self.fleets[&edge.fleet] >= weight
                        && edge.fuel_per_load.checked_mul(weight).is_some()
                        && (edge.permits.is_empty() || edge.permits.contains(&contract.supplier))
                        && self
                            .ports
                            .get(&edge.from)
                            .is_none_or(|p| p.loading >= weight)
                        && self
                            .ports
                            .get(&edge.to)
                            .is_none_or(|p| p.unloading >= weight)
                    {
                        reached.insert(&edge.to);
                    }
                }
                if reached.len() == before {
                    break;
                }
            }
            if !reached.contains(&contract.to) {
                return Err(format!("no viable path for {key}"));
            }
        }
        Ok(())
    }
}
