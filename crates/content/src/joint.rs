//! Authoritative sea sectors, airspace, facilities and non-land equipment.
use super::{
    Contract, Engineering, Freight, Result, Validated,
    battle::BattlePack,
    json_file,
    map::{Compiled, Kind},
    packs::valid_key,
    technology::TechnologyPack,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    Capital,
    Cruiser,
    Destroyer,
    Submarine,
    Transport,
    Fighter,
    Support,
    Bomber,
    Recon,
}
impl Class {
    pub fn air(self) -> bool {
        matches!(
            self,
            Self::Fighter | Self::Support | Self::Bomber | Self::Recon
        )
    }
}
record!(Platform {
    class: Class,
    crew: u32,
    durability: u32,
    rescue_bp: u16,
    fire: u32,
    defense: u32,
    detection: u32,
    concealment: u32,
    range: u32,
    fuel: u32,
    lift: u32,
    strike: u32
});
record!(Formation {
    base: String,
    model: String,
    count: u32,
    experience_bp: u16
});
record!(Base {
    sea: String,
    berths: u32,
    stands: u32,
    runway: u32,
    ground_crew: u32,
    dockyard: bool
});
record!(Weather {
    start: u64,
    end: u64,
    coverage_bp: u16
});
record!(Sector{airspace:String,weather:Vec<Weather>});
record!(JointBook{
    sectors:BTreeMap<String,Sector>,bases:BTreeMap<String,Base>,beaches:BTreeMap<String,String>,
    platforms:BTreeMap<String,Platform>,forces:BTreeMap<String,Formation>,shipping:BTreeMap<String,String>,
    preparation:u32,repair_points:u32,repair_cost:u64,repair_spares:u64
});
record!(JointPack{battle:BattlePack,industry:TechnologyPack,engineering:Engineering,
    freight:Freight,contracts:Vec<Contract>,rules:JointBook});
impl JointPack {
    pub fn load(path: &Path) -> Result<Self> {
        json_file(path)
    }
}
impl Compiled {
    pub fn with_joint(self, p: JointPack) -> Result<Self> {
        self.with_joint_population(p, None)
    }
    pub fn with_joint_population(
        self,
        p: JointPack,
        population: Option<super::Population>,
    ) -> Result<Self> {
        let mut m = self.with_battle(p.battle)?;
        m.opening.extensions.population = population;
        m.opening.joint = Some(p.rules);
        m.opening.extensions.engineering = Some(p.engineering);
        m.opening.extensions.freight = Some(p.freight);
        m.opening.scenario.contracts.extend(p.contracts);
        m.with_technology(p.industry)
    }
}
impl JointBook {
    pub fn sector(&self, air: &str) -> Option<&str> {
        self.sectors
            .iter()
            .find(|(_, s)| s.airspace == air)
            .map(|(k, _)| k.as_str())
    }
    pub fn coast(&self, land: &str) -> Option<&str> {
        self.bases
            .get(land)
            .map(|b| b.sea.as_str())
            .or_else(|| self.beaches.get(land).map(String::as_str))
    }
    pub fn coverage(&self, sea: &str, tick: u64) -> u16 {
        self.sectors[sea]
            .weather
            .iter()
            .find(|w| w.start <= tick && tick < w.end)
            .map_or(10000, |w| w.coverage_bp)
    }
    /// Sea and air movement share the sector graph. Each hop takes one hour.
    pub fn route(&self, c: &Validated, from: &str, to: &str) -> Option<Vec<String>> {
        if !self.sectors.contains_key(from) || !self.sectors.contains_key(to) {
            return None;
        }
        let map = c.geography()?;
        let mut q = VecDeque::from([vec![from.to_string()]]);
        let mut seen = BTreeSet::from([from.to_string()]);
        while let Some(path) = q.pop_front() {
            let at = path.last()?;
            if at == to {
                return Some(path);
            }
            for [a, b] in &map.water_edges {
                let next = if a == at {
                    b
                } else if b == at {
                    a
                } else {
                    continue;
                };
                if self.sectors.contains_key(next) && seen.insert(next.clone()) {
                    let mut branch = path.clone();
                    branch.push(next.clone());
                    q.push_back(branch);
                }
            }
        }
        None
    }
    pub(super) fn check(&self, c: &Validated) -> Result<()> {
        let g = c.geography().ok_or("joint operations require geography")?;
        let tech = c.technology().ok_or("joint operations require equipment")?;
        let battle = c.battle().ok_or("joint operations require hostile sides")?;
        let e = c.extensions().economy.as_ref().ok_or("missing industry")?;
        let f = c
            .extensions()
            .freight
            .as_ref()
            .ok_or("missing sea freight")?;
        if c.extensions().engineering.is_none()
            || self.sectors.is_empty()
            || self.bases.is_empty()
            || self.forces.is_empty()
            || self.forces.len() > 4096
            || self.preparation == 0
            || self.repair_points == 0
            || self.repair_spares == 0
            || self.repair_cost == 0
            || tech.models.contains_key(&f.fuel)
            || f.fuel == e.primary
            || f.fuel == e.equipment
        {
            return Err("invalid joint services or maintenance policy".into());
        }
        let mut names = BTreeSet::new();
        for (id, s) in &self.sectors {
            if g.water.get(id) != Some(&Kind::Sea)
                || !valid_key(&s.airspace)
                || !names.insert(&s.airspace)
                || g.water.contains_key(&s.airspace)
                || g.land.contains(&s.airspace)
                || s.weather
                    .iter()
                    .any(|w| w.start >= w.end || w.coverage_bp > 10000)
                || s.weather.windows(2).any(|p| p[0].end > p[1].start)
            {
                return Err(format!("invalid sea, airspace or weather {id}"));
            }
        }
        for (id, sea) in self
            .bases
            .iter()
            .map(|(k, b)| (k, &b.sea))
            .chain(&self.beaches)
        {
            if !self.sectors.contains_key(sea) || !g.coasts.contains(&[id.clone(), sea.clone()]) {
                return Err(format!("invalid coastal base or beach {id}"));
            }
        }
        for (id, b) in &self.bases {
            if self.beaches.contains_key(id)
                || b.runway > b.stands
                || b.berths.max(b.stands) == 0
                || !e.sites.contains_key(id)
                || b.dockyard && b.berths == 0
            {
                return Err(format!("invalid base {id}"));
            }
        }
        for (id, p) in &self.platforms {
            if !tech.models.contains_key(id)
                || p.rescue_bp > 10000
                || p.concealment == 0
                || p.range == 0
                || p.range > 4096
                || p.fuel == 0
                || p.durability == 0
                || p.crew == 0
                || [
                    p.durability,
                    p.crew,
                    p.fire,
                    p.defense,
                    p.detection,
                    p.lift,
                    p.strike,
                    p.fuel,
                ]
                .into_iter()
                .any(|n| n > 1_000_000)
                || (p.class == Class::Transport) != (p.lift > 0)
            {
                return Err(format!("invalid platform {id}"));
            }
        }
        let mut parked = BTreeMap::new();
        for (id, u) in &self.forces {
            let b = self
                .bases
                .get(&u.base)
                .ok_or_else(|| format!("unknown base {id}"))?;
            let m = self
                .platforms
                .get(&u.model)
                .ok_or_else(|| format!("unknown platform {id}"))?;
            let region = g.land.binary_search(&u.base).unwrap();
            if !valid_key(id)
                || c.extensions().units.iter().any(|x| x.id == *id)
                || !(1..=10000).contains(&u.count)
                || u.experience_bp > 10000
                || !battle
                    .sides
                    .contains(&c.scenario().regions[region].controller)
            {
                return Err(format!("invalid formation {id}"));
            }
            let n = parked.entry((&u.base, m.class.air())).or_insert(0u64);
            *n += u64::from(u.count);
            if *n > u64::from(if m.class.air() { b.stands } else { b.berths }) {
                return Err(format!("base over capacity {}", u.base));
            }
        }
        for (edge, sea) in &self.shipping {
            let link = f
                .edges
                .iter()
                .find(|v| &v.id == edge)
                .ok_or("unknown sea freight edge")?;
            let Some(src) = self.bases.get(&link.from) else {
                return Err("missing loading port".into());
            };
            let Some(dst) = self.bases.get(&link.to) else {
                return Err("missing unloading port".into());
            };
            if src.berths == 0
                || dst.berths == 0
                || !f.ports.contains_key(&link.from)
                || !f.ports.contains_key(&link.to)
                || self.route(c, &src.sea, sea).is_none()
                || self.route(c, sea, &dst.sea).is_none()
            {
                return Err(format!("invalid shipping corridor {edge}"));
            }
        }
        if c.scenario().contracts.iter().any(|v| {
            tech.models.contains_key(&v.resource)
                && (c.extensions().population.is_none() || !f.terms.contains_key(&v.id))
        }) {
            return Err("equipment freight requires integrated accounts and explicit terms".into());
        }
        Ok(())
    }
}
