//! Opt-in ECO-01 through ECO-03 content. Counts use whole persons.
use super::{Extensions, Result, Scenario};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Population {
    pub regions: BTreeMap<String, PopulationRegion>,
    /// Daily resource units per thousand residents, rounded upward.
    pub needs: BTreeMap<String, u64>,
    pub satisfaction_days: u32,
    pub adaptation_days: u32,
    pub demobilization_days: u32,
    pub recovery_days: u32,
    pub transport_load_per_worker: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationRegion {
    /// Minors, legal working age, elderly. Serving personnel are included.
    pub ages: [u64; 3],
    /// Legal workforce participation. Age boundaries are defined by the pack.
    pub participation_bp: u16,
    pub unavailable: u64,
    /// Agriculture/extraction, industry, transport, administration.
    pub jobs: [u64; 4],
    pub priority: [u8; 4],
}
impl Population {
    /// Service obligations stay with the home cohort even after rebasing or occupation.
    pub fn mobilized(c: &super::Validated) -> Result<Vec<u64>> {
        let regions = &c.scenario().regions;
        let mut totals = vec![0u64; regions.len()];
        let mut include = |home: &str, n: u64| -> Result<()> {
            let i = regions
                .binary_search_by(|r| r.id.as_str().cmp(home))
                .map_err(|_| "unknown home region")?;
            totals[i] = totals[i].checked_add(n).ok_or("mobilization overflow")?;
            Ok(())
        };
        for u in &c.extensions().units {
            include(&u.region, u.personnel)?;
        }
        if let Some(b) = c.joint() {
            for f in b.forces.values() {
                let model = b.platforms.get(&f.model).ok_or("unknown crew model")?;
                include(&f.base, u64::from(f.count) * u64::from(model.crew))?;
            }
        }
        Ok(totals)
    }
    pub(crate) fn check_service(&self, c: &super::Validated) -> Result<()> {
        if let Some(t) = c.technology()
            && self.needs.keys().any(|key| t.models.contains_key(key))
        {
            return Err("equipment models cannot be civilian consumption goods".into());
        }
        for (r, n) in c.scenario().regions.iter().zip(Self::mobilized(c)?) {
            let home = &self.regions[&r.id];
            let eligible = u128::from(home.ages[1]) * u128::from(home.participation_bp) / 10000;
            if u128::from(n) + u128::from(home.unavailable) > eligible {
                return Err(format!(
                    "insufficient workforce for army and crews in {}",
                    r.id
                ));
            }
        }
        Ok(())
    }
    pub(crate) fn check(&self, s: &Scenario, x: &Extensions) -> Result<()> {
        let e = x.economy.as_ref().ok_or("population requires an economy")?;
        if self.regions.len() != s.regions.len()
            || self.satisfaction_days == 0
            || self.satisfaction_days > 365
            || [
                self.adaptation_days,
                self.demobilization_days,
                self.recovery_days,
            ]
            .contains(&0)
            || self.transport_load_per_worker == 0
            || self.needs.is_empty()
            || self
                .needs
                .iter()
                .any(|(k, n)| *n == 0 || !e.load.contains_key(k))
        {
            return Err("invalid population regions, needs or delays".into());
        }
        let mut total = 0u64;
        for def in &s.regions {
            let r = self
                .regions
                .get(&def.id)
                .ok_or("missing population region")?;
            total = r
                .ages
                .iter()
                .try_fold(total, |n, v| n.checked_add(*v).ok_or("population overflow"))?;
            let serving = x
                .units
                .iter()
                .filter(|u| u.region == def.id)
                .try_fold(0u64, |n, u| {
                    n.checked_add(u.personnel).ok_or("personnel overflow")
                })?;
            let eligible = (u128::from(r.ages[1]) * u128::from(r.participation_bp) / 10000) as u64;
            if r.participation_bp > 10000
                || serving
                    .checked_add(r.unavailable)
                    .is_none_or(|n| n > eligible)
                || r.priority.iter().copied().collect::<BTreeSet<_>>()
                    != BTreeSet::from([0, 1, 2, 3])
                || r.jobs[0]
                    .checked_add(r.jobs[1])
                    .is_none_or(|n| n > e.sites.get(&def.id).map_or(0, |s| s.jobs))
            {
                return Err(format!("invalid workforce in {}", def.id));
            }
        }
        Ok(())
    }
}
