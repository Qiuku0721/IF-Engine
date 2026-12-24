//! Land orders are an optional scenario layer. Only authored land edges or
//! explicitly opened crossings can be used, independently of freight lanes.
use super::{Result, Unit, Validated, date_at, json_file, map::Compiled, packs::valid_key};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Formation {
    Division,
    Brigade,
    Column,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Branch {
    Infantry,
    Motorized,
    Armor,
    Garrison,
}
record!(Component {
    role: String,
    personnel: u32,
    equipment: u32
});
record!(Template {
    name:String, formation:Formation, branch:Branch, components:Vec<Component>,
    speed_kmh:u32, countries:Vec<String>,from:String,until:String
});
record!(Headquarters {name:String,parent:Option<String>});
record!(Posting {name:String,template:String,hq:Option<String>,reserve:bool,organization_bp:u16,experience_bp:u16});
record!(Road {
    from: String,
    to: String,
    km: u32,
    speed_bp: u16
});
record!(ArmyBook {
    templates:BTreeMap<String,Template>, commands:BTreeMap<String,Headquarters>,
    postings:BTreeMap<String,Posting>, default_km:u32, roads:Vec<Road>,
    open_crossings:BTreeMap<String,u32>
});
record!(ArmyPack { units:Vec<Unit>, army:ArmyBook });

impl Template {
    pub fn strength(&self) -> (u64, u64) {
        self.components.iter().fold((0, 0), |(p, e), v| {
            (p + u64::from(v.personnel), e + u64::from(v.equipment))
        })
    }
    pub fn available(&self, country: &str, date: &str) -> bool {
        self.from.as_str() <= date
            && date < self.until.as_str()
            && (self.countries.is_empty() || self.countries.iter().any(|c| c == country))
    }
}
impl ArmyPack {
    pub fn load(path: &Path) -> Result<Self> {
        json_file(path)
    }
}
impl Compiled {
    pub fn with_army(mut self, mut pack: ArmyPack) -> Result<Self> {
        if self.opening.army.is_some() {
            return Err("army already configured".into());
        }
        pack.army
            .roads
            .sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
        self.opening.extensions.units = pack.units;
        self.opening.army = Some(pack.army);
        self.opening = self.opening.revalidate()?;
        self.atlas.signature.scenario = self.opening.digest();
        self.report.signature = self.atlas.signature.clone();
        Ok(self)
    }
}
impl ArmyBook {
    pub fn reports_to<'a>(&'a self, mut hq: Option<&'a str>, target: &str) -> bool {
        for _ in 0..self.commands.len() {
            let Some(id) = hq else { return false };
            if id == target {
                return true;
            }
            hq = self.commands.get(id).and_then(|h| h.parent.as_deref());
        }
        false
    }
    pub(super) fn check(&self, c: &Validated) -> Result<()> {
        let s = c.scenario();
        let g = c.geography().ok_or("army requires geography")?;
        if self.postings.len() != c.extensions().units.len()
            || self.postings.is_empty()
            || !(1..=100000).contains(&self.default_km)
        {
            return Err("invalid roster or default distance".into());
        }
        for (id, t) in &self.templates {
            let (p, e) = t.strength();
            if !valid_key(id)
                || t.name.trim().is_empty()
                || !(1..=1_000_000).contains(&p)
                || e > 1_000_000
                || t.components
                    .iter()
                    .any(|v| v.role.trim().is_empty() || v.personnel == 0 && v.equipment == 0)
                || !(1..=500).contains(&t.speed_kmh)
                || date_at(&t.from, 0)? != t.from
                || date_at(&t.until, 0)? != t.until
                || t.from >= t.until
                || t.countries.iter().any(|k| !s.countries.contains(k))
            {
                return Err(format!("invalid army template {id}"));
            }
        }
        for (id, h) in &self.commands {
            if !valid_key(id)
                || h.name.trim().is_empty()
                || h.parent
                    .as_ref()
                    .is_some_and(|p| !self.commands.contains_key(p) || self.reports_to(Some(p), id))
            {
                return Err(format!("invalid or cyclic HQ {id}"));
            }
        }
        for u in &c.extensions().units {
            let p = self
                .postings
                .get(&u.id)
                .ok_or_else(|| format!("missing posting {}", u.id))?;
            let t = self
                .templates
                .get(&p.template)
                .ok_or_else(|| format!("unknown template {}", p.template))?;
            let i = g
                .land
                .binary_search(&u.region)
                .map_err(|_| "unknown army region")?;
            let (n, e) = t.strength();
            if !t.available(&s.regions[i].controller, &s.start)
                || p.name.trim().is_empty()
                || p.organization_bp > 10000
                || p.experience_bp > 10000
                || p.hq
                    .as_ref()
                    .is_some_and(|k| !self.commands.contains_key(k))
                || u.personnel > n
                || u.equipment > e
            {
                return Err(format!("invalid posting or overstrength unit {}", u.id));
            }
        }
        let mut edges = BTreeSet::new();
        for r in &self.roads {
            let a = g
                .land
                .binary_search(&r.from)
                .map_err(|_| "unknown road start")?;
            let b = g
                .land
                .binary_search(&r.to)
                .map_err(|_| "unknown road end")?;
            if !g.adjacent(a as u32).unwrap().contains(&(b as u32))
                || !(1..=100000).contains(&r.km)
                || r.speed_bp > 20000
                || !edges.insert((&r.from, &r.to))
            {
                return Err(format!("invalid directed road {} -> {}", r.from, r.to));
            }
        }
        for (id, n) in &self.open_crossings {
            if !g
                .crossings
                .iter()
                .any(|x| &x.id == id && x.condition == "scenario")
                || !(1..=100000).contains(n)
            {
                return Err(format!("invalid crossing {id}"));
            }
        }
        Ok(())
    }
}
