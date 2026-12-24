//! Research, industrial adoption, and equipment variants are optional scenario data.
use super::{
    Cell, Economy, Payment, Result, Site, Validated, json_file, map::Compiled, packs::valid_key,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Industry,
    Logistics,
    Land,
    Naval,
    Aviation,
    Civil,
}
pub const FIELDS: [Field; 6] = [
    Field::Industry,
    Field::Logistics,
    Field::Land,
    Field::Naval,
    Field::Aviation,
    Field::Civil,
];
impl Field {
    pub fn index(self) -> usize {
        self as usize
    }
}

record!(ResearchPlan{
    shares:[u16;6], budget:u32, ahead_days:u32, fallback:Option<Field>
});
record!(Institute {
    region: String,
    staff: u32,
    capacity: u32
});
record!(Project{
    id:String,name:String,field:Field,requires:Vec<String>,cost:u32,available_day:u32,
    min_machines:u32,explanation:String,output:Option<String>,bonus_bp:u16
});
record!(Model{
    name:String,role:String,technology:Option<String>,recipe:String,templates:Vec<String>,
    fire_bp:u16,defense_bp:u16,reliability_bp:u16,training_hours:u32
});
record!(Agreement {
    id: String,
    provider: String,
    recipient: String,
    project: String,
    first_day: u32,
    until_day: u32,
    fee: u64,
    joint: bool,
    continue_production: bool
});
record!(TechnologyBook{
    projects:Vec<Project>,institutes:Vec<Institute>,presets:BTreeMap<String,ResearchPlan>,
    starting_plans:BTreeMap<String,String>,ahead_bp_per_day:u32,
    models:BTreeMap<String,Model>,issue:BTreeMap<String,String>,
    agreements:Vec<Agreement>,pilot_days:u32,conversion_days:u32,
    tooling_cost:u64,tooling_spares:u64,delivery_kmh:u32,delivery_capacity:u32
});
record!(TechnologyPack{
    economy:Economy, default_site:Site, funds:BTreeMap<String,u64>,
    cells:Vec<Cell>,book:TechnologyBook
});
impl TechnologyPack {
    pub fn load(path: &Path) -> Result<Self> {
        json_file(path)
    }
}
impl Compiled {
    pub fn with_technology(mut self, mut pack: TechnologyPack) -> Result<Self> {
        let c = &mut self.opening;
        if c.technology.is_some()
            || c.extensions.economy.is_some()
            || c.scenario.resources != [pack.economy.primary.clone()]
        {
            return Err("expected a base map with the declared primary resource".into());
        }
        for r in &c.scenario.regions {
            pack.economy
                .sites
                .entry(r.id.clone())
                .or_insert_with(|| pack.default_site.clone());
        }
        for a in &pack.book.agreements {
            if a.fee != 0 {
                pack.economy.payments.push(Payment {
                    id: a.id.clone(),
                    day: a.first_day,
                    payer: a.recipient.clone(),
                    recipient: a.provider.clone(),
                    amount: a.fee,
                });
            }
        }
        c.scenario.resources = pack.economy.load.keys().cloned().collect();
        c.scenario.cells.extend(pack.cells);
        c.extensions.funds = pack.funds;
        c.extensions.economy = Some(pack.economy);
        c.technology = Some(pack.book);
        self.opening = self.opening.revalidate()?;
        self.atlas.signature.scenario = self.opening.digest();
        self.report.signature = self.atlas.signature.clone();
        Ok(self)
    }
}
impl ResearchPlan {
    pub fn valid(&self) -> bool {
        self.shares.iter().map(|v| u32::from(*v)).sum::<u32>() == 10000
            && self.budget <= 1_000_000
            && self.ahead_days <= 1_000_000
    }
}
impl Model {
    pub fn effective(&self, base: u32, modifier: u16) -> u32 {
        let bp = 10000i64 + (i64::from(modifier) - 10000) * i64::from(self.reliability_bp) / 10000;
        (i64::from(base) * bp / 10000) as u32
    }
}
impl TechnologyBook {
    pub fn project(&self, key: &str) -> Option<&Project> {
        self.projects.iter().find(|p| p.id == key)
    }
    pub fn cost(&self, p: &Project, day: u32) -> u64 {
        let early = p.available_day.saturating_sub(day);
        (u64::from(p.cost) * (10000 + u64::from(early) * u64::from(self.ahead_bp_per_day)))
            .div_ceil(10000)
    }
    pub(super) fn check(&self, c: &Validated) -> Result<()> {
        let s = c.scenario();
        let e = c
            .extensions()
            .economy
            .as_ref()
            .ok_or("research requires industry")?;
        let land = c.geography().ok_or("research requires map")?;
        if self.projects.is_empty()
            || land.land.iter().any(|k| !e.sites.contains_key(k))
            || self.projects.len() > 10000
            || self.institutes.is_empty()
            || self.ahead_bp_per_day > 10000
            || self.pilot_days == 0
            || self.conversion_days == 0
            || self.delivery_kmh == 0
            || self.delivery_kmh > 500
            || self.delivery_capacity == 0
            || self.presets.values().any(|v| !v.valid())
            || self
                .starting_plans
                .iter()
                .any(|(k, v)| !s.countries.contains(k) || !self.presets.contains_key(v))
            || e.budgets.values().any(|b| b.research_days != 0)
        {
            return Err("invalid technology settings, plans or duplicate research budget".into());
        }
        let mut labs = BTreeSet::new();
        for l in &self.institutes {
            if !land.land.contains(&l.region)
                || !labs.insert(&l.region)
                || l.staff == 0
                || l.capacity == 0
                || l.staff > 1_000_000
                || !e.sites.contains_key(&l.region)
            {
                return Err(format!("invalid institute {}", l.region));
            }
        }
        let mut deps = BTreeMap::new();
        let mut successors: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for p in &self.projects {
            if !valid_key(&p.id)
                || p.name.trim().is_empty()
                || p.explanation.trim().is_empty()
                || p.cost == 0
                || p.cost > 100_000_000
                || !(1..=1_000_000).contains(&p.available_day)
                || p.bonus_bp > 10000
                || p.output.is_some() != (p.bonus_bp != 0)
                || p.output.as_ref().is_some_and(|k| !e.load.contains_key(k))
                || p.requires.iter().collect::<BTreeSet<_>>().len() != p.requires.len()
                || deps.insert(p.id.as_str(), p.requires.len()).is_some()
            {
                return Err(format!("invalid project {}", p.id));
            }
            for pre in &p.requires {
                successors.entry(pre).or_default().push(&p.id);
            }
        }
        for p in &self.projects {
            if let Some(pre) = p.requires.iter().find(|k| !deps.contains_key(k.as_str())) {
                return Err(format!(
                    "unknown prerequisite {pre} in technology.projects/{}/requires",
                    p.id
                ));
            }
        }
        let mut ready = deps
            .iter()
            .filter_map(|(&k, &n)| (n == 0).then_some(k))
            .collect::<Vec<_>>();
        while let Some(k) = ready.pop() {
            for &v in successors.get(k).into_iter().flatten() {
                let n = deps.get_mut(v).unwrap();
                *n -= 1;
                if *n == 0 {
                    ready.push(v);
                }
            }
        }
        if let Some((k, _)) = deps.iter().find(|(_, n)| **n != 0) {
            return Err(format!(
                "research cycle blocks technology.projects/{k}/requires"
            ));
        }
        let mut agreements = BTreeSet::new();
        for a in &self.agreements {
            if c.profile().trace.is_some() && a.fee == 0 && e.payments.iter().any(|p| p.id == a.id)
            {
                return Err(format!(
                    "unexpected payment for free research agreement {}",
                    a.id
                ));
            }
            if !valid_key(&a.id)
                || !agreements.insert(&a.id)
                || a.provider == a.recipient
                || !s.countries.contains(&a.provider)
                || !s.countries.contains(&a.recipient)
                || self.project(&a.project).is_none()
                || a.first_day == 0
                || a.first_day >= a.until_day
                || a.first_day > s.days
                || (a.fee > 0
                    && !e.payments.iter().any(|p| {
                        p.id == a.id
                            && p.day == a.first_day
                            && p.amount == a.fee
                            && p.payer == a.recipient
                            && p.recipient == a.provider
                    }))
            {
                return Err(format!("invalid research agreement {}", a.id));
            }
        }
        if self.models.contains_key(&e.primary)
            || self.models.contains_key(&e.equipment)
            || s.cells.iter().any(|x| {
                self.models.contains_key(&x.resource) && (x.daily_need != 0 || x.base_output != 0)
            })
            || e.recipes.iter().any(|r| {
                r.inputs.keys().any(|k| self.models.contains_key(k))
                    || self.models.get(&r.output).is_some_and(|m| m.recipe != r.id)
            })
        {
            return Err("equipment variants require exclusive production recipes".into());
        }
        for (k, m) in &self.models {
            if !valid_key(k)
                || m.name.trim().is_empty()
                || m.role.trim().is_empty()
                || m.templates.is_empty() != c.joint().is_some_and(|b| b.platforms.contains_key(k))
                || m.templates
                    .iter()
                    .any(|t| c.army().is_none_or(|b| !b.templates.contains_key(t)))
                || m.technology
                    .as_ref()
                    .is_some_and(|p| self.project(p).is_none())
                || m.fire_bp > 20000
                || m.defense_bp > 20000
                || m.reliability_bp > 10000
                || m.training_hours == 0
                || m.training_hours > 8760
                || !e.recipes.iter().any(|r| r.id == m.recipe && r.output == *k)
            {
                return Err(format!(
                    "invalid equipment model {k}: recipe {}, technology {:?}, templates {:?}",
                    m.recipe, m.technology, m.templates
                ));
            }
        }
        if self.issue.len() != c.extensions().units.len() {
            return Err("incomplete issued model catalog".into());
        }
        for u in &c.extensions().units {
            let template = &c.army().ok_or("equipment requires army")?.postings[&u.id].template;
            if self
                .issue
                .get(&u.id)
                .and_then(|k| self.models.get(k))
                .is_none_or(|m| !m.templates.contains(template))
            {
                return Err(format!(
                    "invalid issued model {:?} for {} ({template})",
                    self.issue.get(&u.id),
                    u.id
                ));
            }
        }
        for l in &e.lines {
            if let Some(m) = self.models.values().find(|m| m.recipe == l.recipe)
                && m.technology.is_some()
            {
                return Err(format!("initial line {} requires research", l.id));
            }
        }
        Ok(())
    }
}
