//! Project work, physical machine assets and hundredth-unit cost accounting.
use super::economy::{FiscalDay, Pool};
use super::{Decision, Engine, GovernmentId, Receipt, RegionId, SeatId, State, add};
use game_content::{DamageCause, EngineeringBudget, ProjectEffect, Result, Validated};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineeringOrder {
    Start(ProjectId),
    Pause {
        project: ProjectId,
        paused: bool,
    },
    Priority {
        project: ProjectId,
        priority: u16,
    },
    Cancel(ProjectId),
    Stock {
        project: ProjectId,
        resource: u32,
        quantity: u64,
    },
    Budget(EngineeringBudget),
    Disable {
        region: RegionId,
        disabled: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetEngineering {
    pub request: u64,
    pub government: GovernmentId,
    pub order: EngineeringOrder,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectStage {
    Queued,
    Work,
    Dismantle,
    Transit,
    Install,
    Done,
    Cancelled,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacilityView {
    pub machines: u64,
    pub available: u64,
    pub damage: BTreeMap<DamageCause, u64>,
    pub disabled: bool,
    pub missed_maintenance: u32,
    pub jobs: u64,
    pub power: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectView {
    pub id: ProjectId,
    pub key: String,
    pub region: RegionId,
    pub stage: ProjectStage,
    pub progress: u64,
    pub required: u64,
    pub paused: bool,
    pub priority: u16,
    pub materials_centi: BTreeMap<String, u64>,
    pub spent_centi: u64,
    pub remaining_cash_centi: u64,
    pub blocked: Option<String>,
    pub detached_equipment: u64,
    pub refit: Option<RefitPreview>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefitPreview {
    pub from: String,
    pub to: String,
    pub days: u32,
    pub proficiency_before: u16,
    pub proficiency_after: u16,
    pub inputs_before: BTreeMap<String, u64>,
    pub inputs_after: BTreeMap<String, u64>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionLineView {
    pub key: String,
    pub region: RegionId,
    pub recipe: String,
    pub proficiency_bp: u16,
    pub stopped: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineeringView {
    pub policy: EngineeringBudget,
    pub credit_centi: u64,
    pub projects: Vec<ProjectView>,
    pub lines: Vec<ProductionLineView>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineeringAudit {
    pub installed_machines: u128,
    pub reserved_resources_centi: BTreeMap<String, u128>,
    pub cash_credit_centi: u128,
    pub spent_centi: u128,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Facility {
    pub machines: u64,
    pub jobs: u64,
    pub power: u64,
    damage: BTreeMap<DamageCause, u64>,
    disabled: bool,
    missed: u32,
    maintenance_damage: u64,
    maintenance_spent: u128,
    maintenance_materials: BTreeMap<String, u128>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProductionLine {
    pub region: usize,
    pub recipe: String,
    pub proficiency: u16,
    capacity_credit: u64,
    offline: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Task {
    owner: GovernmentId,
    stage: ProjectStage,
    progress: u64,
    required: u64,
    total_work: u64,
    paused: bool,
    priority: u16,
    stock_region: usize,
    materials: BTreeMap<String, u64>,
    spent: u64,
    staged: u64,
    detached: bool,
    refit_start: Option<(String, u16)>,
    blocked: Option<String>,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Money {
    credit: u64,
    funded: u128,
    spent: u128,
    policy: Option<EngineeringBudget>,
    today: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Works {
    pub sites: Vec<Facility>,
    pub lines: Vec<ProductionLine>,
    tasks: Vec<Task>,
    loose: Vec<BTreeMap<String, u64>>,
    money: Vec<Money>,
    input_centi: BTreeMap<String, u128>,
    output_centi: BTreeMap<String, u128>,
    used_centi: BTreeMap<String, u128>,
    pub history: Vec<BTreeMap<u64, (SetEngineering, Receipt)>>,
    damage_facts: BTreeMap<u64, (RegionId, DamageCause, u64)>,
}
fn mul(a: u64, b: u64) -> Result<u64> {
    a.checked_mul(b)
        .ok_or("engineering quantity overflow".into())
}
fn locate(c: &Validated, key: &str) -> usize {
    c.scenario()
        .regions
        .binary_search_by(|r| r.id.as_str().cmp(key))
        .unwrap()
}
fn line(c: &Validated, key: &str) -> usize {
    c.extensions()
        .economy
        .as_ref()
        .unwrap()
        .lines
        .binary_search_by(|l| l.id.as_str().cmp(key))
        .unwrap()
}
fn tally(m: &mut BTreeMap<String, u128>, key: &str, n: u64) {
    *m.entry(key.into()).or_default() += u128::from(n);
}
fn finished(stage: ProjectStage) -> bool {
    matches!(stage, ProjectStage::Done | ProjectStage::Cancelled)
}
fn contract<'a>(c: &'a Validated, effect: &ProjectEffect) -> Option<&'a game_content::Contract> {
    let key = match effect {
        ProjectEffect::Relocate { contract, .. } | ProjectEffect::Procure { contract, .. } => {
            contract
        }
        _ => return None,
    };
    Some(
        &c.scenario().contracts[c
            .scenario()
            .contracts
            .binary_search_by(|v| v.id.cmp(key))
            .unwrap()],
    )
}
fn refit_preview(c: &Validated, from: &str, to: &str, proficiency: u16) -> RefitPreview {
    let cfg = c.extensions().engineering.as_ref().unwrap();
    let e = c.extensions().economy.as_ref().unwrap();
    let group = usize::from(cfg.recipe_groups[from] != cfg.recipe_groups[to]);
    let inputs = |key: &str| {
        e.recipes
            .iter()
            .find(|r| r.id == key)
            .unwrap()
            .inputs
            .clone()
    };
    RefitPreview {
        from: from.into(),
        to: to.into(),
        days: cfg.refit_days[group],
        proficiency_before: proficiency,
        proficiency_after: ((u64::from(proficiency) * u64::from(cfg.retained_bp[group]) / 10000)
            as u16)
            .max(1),
        inputs_before: inputs(from),
        inputs_after: inputs(to),
    }
}
impl Works {
    pub(super) fn new(c: &Validated, regions: &[super::Region]) -> Result<Self> {
        let e = c.extensions().economy.as_ref().unwrap();
        let config = c.extensions().engineering.as_ref().unwrap();
        let sites = c
            .scenario()
            .regions
            .iter()
            .map(|r| Facility {
                machines: e.sites.get(&r.id).map_or(0, |s| s.machines),
                jobs: e.sites.get(&r.id).map_or(0, |s| s.jobs),
                power: e.sites.get(&r.id).map_or(0, |s| s.power),
                damage: config.damage.get(&r.id).cloned().unwrap_or_default(),
                disabled: false,
                missed: 0,
                maintenance_damage: 0,
                maintenance_spent: 0,
                maintenance_materials: BTreeMap::new(),
            })
            .collect();
        let lines = e
            .lines
            .iter()
            .map(|l| ProductionLine {
                region: locate(c, &l.region),
                recipe: l.recipe.clone(),
                proficiency: config.proficiency_start,
                capacity_credit: 0,
                offline: false,
            })
            .collect();
        let tasks = config
            .projects
            .iter()
            .map(|p| {
                let i = locate(c, &p.region);
                Task {
                    owner: regions[i].controller,
                    stage: ProjectStage::Queued,
                    progress: 0,
                    required: p.work,
                    total_work: 0,
                    paused: false,
                    priority: p.priority,
                    stock_region: i,
                    materials: BTreeMap::new(),
                    spent: 0,
                    staged: 0,
                    detached: false,
                    refit_start: None,
                    blocked: None,
                }
            })
            .collect();
        let money = c
            .scenario()
            .countries
            .iter()
            .map(|key| Money {
                policy: Some(config.budgets[key]),
                ..Default::default()
            })
            .collect();
        let mut result = Self {
            sites,
            lines,
            tasks,
            loose: vec![BTreeMap::new(); regions.len()],
            money,
            input_centi: BTreeMap::new(),
            output_centi: BTreeMap::new(),
            used_centi: BTreeMap::new(),
            history: vec![BTreeMap::new(); c.scenario().countries.len()],
            damage_facts: BTreeMap::new(),
        };
        for (i, p) in config.projects.iter().enumerate() {
            if p.active {
                result.start(c, i)?;
            }
        }
        Ok(result)
    }
    pub(super) fn capacity(&self, c: &Validated, i: usize) -> Result<[u64; 3]> {
        let site = &self.sites[i];
        let mut offline = 0;
        for (task, p) in self
            .tasks
            .iter()
            .zip(&c.extensions().engineering.as_ref().unwrap().projects)
        {
            if task.stage == ProjectStage::Dismantle && locate(c, &p.region) == i {
                offline = add(offline, contract(c, &p.effect).unwrap().quantity)?;
            }
        }
        let damage = site.damage.values().try_fold(0u64, |a, b| add(a, *b))?;
        let available = site
            .machines
            .checked_sub(add(damage, offline)?)
            .ok_or("reserved machines exceed facility assets")?;
        Ok([
            site.jobs,
            if site.disabled { 0 } else { available },
            if site.disabled { 0 } else { site.power },
        ])
    }
    fn start(&mut self, c: &Validated, i: usize) -> Result<()> {
        if self.tasks[i].stage != ProjectStage::Queued {
            return Err("project has already started".into());
        }
        let cfg = c.extensions().engineering.as_ref().unwrap();
        let p = &cfg.projects[i];
        let active_line = match &p.effect {
            ProjectEffect::Refit { line, .. } | ProjectEffect::Relocate { line, .. } => Some(line),
            _ => None,
        };
        if let Some(key) = active_line {
            if self.lines[line(c, key)].region != locate(c, &p.region) {
                return Err("production line is at another site".into());
            }
            if cfg.projects.iter().zip(&self.tasks).any(|(other, t)| {
                !finished(t.stage)
                    && t.stage != ProjectStage::Queued
                    && match &other.effect {
                        ProjectEffect::Refit { line, .. }
                        | ProjectEffect::Relocate { line, .. } => line == key,
                        _ => false,
                    }
            }) {
                return Err("production line already has a project".into());
            }
        }
        let (stage, required) = match &p.effect {
            ProjectEffect::Refit { line: key, recipe } => {
                let old = &self.lines[line(c, key)].recipe;
                (
                    ProjectStage::Work,
                    u64::from(
                        cfg.refit_days
                            [usize::from(cfg.recipe_groups[old] != cfg.recipe_groups[recipe])],
                    ),
                )
            }
            ProjectEffect::Relocate { .. } => {
                if active_line.is_some_and(|key| self.lines[line(c, key)].offline) {
                    return Err("production line is already dismantled".into());
                }
                let quantity = contract(c, &p.effect).unwrap().quantity;
                if self.capacity(c, locate(c, &p.region))?[1] < quantity {
                    return Err("insufficient movable machinery".into());
                }
                (ProjectStage::Dismantle, u64::from(cfg.dismantle_days))
            }
            _ => (ProjectStage::Work, p.work),
        };
        self.tasks[i].stage = stage;
        self.tasks[i].required = required;
        if let ProjectEffect::Refit { line: key, .. } = &p.effect {
            let row = &self.lines[line(c, key)];
            self.tasks[i].refit_start = Some((row.recipe.clone(), row.proficiency));
        }
        Ok(())
    }
    pub(super) fn stopped(&self, c: &Validated, i: usize) -> bool {
        if self.lines[i].offline {
            return true;
        }
        let key = &c.extensions().economy.as_ref().unwrap().lines[i].id;
        self.tasks
            .iter()
            .zip(&c.extensions().engineering.as_ref().unwrap().projects)
            .any(|(t, p)| {
                !finished(t.stage)
                    && t.stage != ProjectStage::Queued
                    && match &p.effect {
                        ProjectEffect::Refit { line, .. }
                        | ProjectEffect::Relocate { line, .. } => line == key,
                        _ => false,
                    }
            })
    }
    pub(super) fn line_quota(&mut self, c: &Validated, i: usize) -> Result<u32> {
        let requested = c.extensions().economy.as_ref().unwrap().lines[i].batches;
        let l = &mut self.lines[i];
        let units = add(
            mul(u64::from(requested), u64::from(l.proficiency))?,
            l.capacity_credit,
        )?;
        l.capacity_credit = units % 10000;
        Ok((units / 10000) as u32)
    }
    pub(super) fn view(
        &self,
        c: &Validated,
        regions: &[super::Region],
        g: GovernmentId,
    ) -> EngineeringView {
        let cfg = c.extensions().engineering.as_ref().unwrap();
        let policy = self.policy(c, g);
        let projects = self
            .tasks
            .iter()
            .zip(&cfg.projects)
            .enumerate()
            .filter(|(_, (t, _))| t.owner == g)
            .map(|(i, (t, p))| ProjectView {
                id: ProjectId(i as u32),
                key: p.id.clone(),
                region: RegionId(t.stock_region as u32),
                stage: t.stage,
                progress: t.progress,
                required: t.required,
                paused: t.paused,
                priority: t.priority,
                materials_centi: t.materials.clone(),
                spent_centi: t.spent,
                remaining_cash_centi: if finished(t.stage) {
                    0
                } else {
                    let extra = if matches!(p.effect, ProjectEffect::Relocate { .. })
                        && t.stage == ProjectStage::Dismantle
                    {
                        u64::from(cfg.install_days)
                    } else {
                        0
                    };
                    p.cash_centi_per_work
                        .saturating_mul(t.required.saturating_sub(t.progress).saturating_add(extra))
                },
                blocked: t.blocked.clone(),
                detached_equipment: t.staged,
                refit: match &p.effect {
                    ProjectEffect::Refit { line: key, recipe } => {
                        let current = &self.lines[line(c, key)];
                        let (old, bp) = t.refit_start.as_ref().map_or(
                            (current.recipe.as_str(), current.proficiency),
                            |(old, bp)| (old.as_str(), *bp),
                        );
                        Some(refit_preview(c, old, recipe, bp))
                    }
                    _ => None,
                },
            })
            .collect();
        let lines = self
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| regions[l.region].controller == g)
            .map(|(i, l)| ProductionLineView {
                key: c.extensions().economy.as_ref().unwrap().lines[i].id.clone(),
                region: RegionId(l.region as u32),
                recipe: l.recipe.clone(),
                proficiency_bp: l.proficiency,
                stopped: self.stopped(c, i),
            })
            .collect();
        EngineeringView {
            policy,
            credit_centi: self.money[g.slot as usize].credit,
            projects,
            lines,
        }
    }
    pub(super) fn facility(&self, c: &Validated, i: usize) -> Result<FacilityView> {
        let f = &self.sites[i];
        Ok(FacilityView {
            machines: f.machines,
            available: self.capacity(c, i)?[1],
            damage: f.damage.clone(),
            disabled: f.disabled,
            missed_maintenance: f.missed,
            jobs: f.jobs,
            power: f.power,
        })
    }
    pub(super) fn policy(&self, _c: &Validated, g: GovernmentId) -> EngineeringBudget {
        self.money[g.slot as usize]
            .policy
            .expect("initialized engineering policy")
    }
    pub(super) fn merge(&mut self, other: Self, state: &State, g: GovernmentId) -> Result<()> {
        for i in 0..self.sites.len() {
            if state.regions[i].controller == g {
                self.sites[i] = other.sites[i].clone();
                self.loose[i] = other.loose[i].clone();
            }
        }
        for i in 0..self.lines.len() {
            if state.regions[self.lines[i].region].controller == g {
                self.lines[i] = other.lines[i].clone();
            }
        }
        for i in 0..self.tasks.len() {
            if self.tasks[i].owner == g {
                self.tasks[i] = other.tasks[i].clone();
            }
        }
        self.money[g.slot as usize] = other.money[g.slot as usize].clone();
        // Each government's solver returns deltas in these global counters.
        for (target, delta) in [
            (&mut self.input_centi, other.input_centi),
            (&mut self.output_centi, other.output_centi),
            (&mut self.used_centi, other.used_centi),
        ] {
            for (key, n) in delta {
                *target.entry(key).or_default() += n;
            }
        }
        Ok(())
    }
    pub(super) fn plan(&self, g: GovernmentId) -> Self {
        let mut value = self.clone();
        value.money[g.slot as usize].today = 0;
        value.input_centi.clear();
        value.output_centi.clear();
        value.used_centi.clear();
        value
    }
    pub(super) fn transitions(
        &mut self,
        c: &Validated,
        regions: &[super::Region],
        governments: &[super::Government],
    ) {
        self.money.resize(governments.len(), Money::default());
        for (account, g) in self.money.iter_mut().zip(governments) {
            if account.policy.is_none() {
                account.policy = Some(
                    c.extensions().engineering.as_ref().unwrap().budgets
                        [&c.scenario().countries[g.country.0 as usize]],
                );
            }
        }
        for (t, p) in self
            .tasks
            .iter_mut()
            .zip(&c.extensions().engineering.as_ref().unwrap().projects)
        {
            if matches!(
                p.effect,
                ProjectEffect::Relocate { .. } | ProjectEffect::Procure { .. }
            ) {
                t.owner.generation = governments[t.owner.slot as usize].generation;
            } else {
                t.owner = regions[locate(c, &p.region)].controller;
            }
        }
    }
    pub(super) fn held(&self, c: &Validated) -> Result<BTreeMap<String, u128>> {
        let mut held = BTreeMap::new();
        for t in &self.tasks {
            for (key, n) in &t.materials {
                *held.entry(key.clone()).or_default() += u128::from(*n);
            }
            *held
                .entry(c.extensions().economy.as_ref().unwrap().equipment.clone())
                .or_default() += u128::from(t.staged) * 100;
        }
        for region in &self.loose {
            for (key, n) in region {
                *held.entry(key.clone()).or_default() += u128::from(*n);
            }
        }
        Ok(held)
    }
}

impl Works {
    fn quote(&self, slot: usize, day: &FiscalDay, cost: u64) -> Result<Option<u64>> {
        let money = &self.money[slot];
        let policy = money.policy.unwrap();
        let charge = cost.saturating_sub(money.credit).div_ceil(100);
        Ok((day.unpaid == 0
            && charge <= day.closing
            && charge <= policy.limit.saturating_sub(money.today))
        .then_some(charge))
    }
    fn debit(&mut self, day: &mut FiscalDay, cost: u64, charge: u64) -> Result<()> {
        let m = &mut self.money[day.government.slot as usize];
        m.credit = add(m.credit, mul(charge, 100)?)?
            .checked_sub(cost)
            .ok_or("fractional engineering cash imbalance")?;
        m.funded += u128::from(charge) * 100;
        m.spent += u128::from(cost);
        m.today = add(m.today, charge)?;
        day.engineering = add(day.engineering, charge)?;
        day.closing -= charge;
        Ok(())
    }
    fn enough(
        &self,
        pool: &Pool,
        held: &BTreeMap<String, u64>,
        need: &BTreeMap<String, u64>,
    ) -> Result<bool> {
        for (key, n) in need {
            let reserve = add(
                held.get(key).copied().unwrap_or(0),
                self.loose[pool.index].get(key).copied().unwrap_or(0),
            )?;
            if n.saturating_sub(reserve).div_ceil(100) > pool.ledger.flows[key].closing {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn reserve(
        &mut self,
        pool: &mut Pool,
        held: &mut BTreeMap<String, u64>,
        need: &BTreeMap<String, u64>,
    ) -> Result<()> {
        for (key, n) in need {
            let h = held.entry(key.clone()).or_default();
            let loose = self.loose[pool.index].entry(key.clone()).or_default();
            let take = n.saturating_sub(*h).min(*loose);
            *loose -= take;
            *h = add(*h, take)?;
            let units = n.saturating_sub(*h).div_ceil(100);
            if units > 0 {
                let f = pool.ledger.flows.get_mut(key).unwrap();
                f.closing -= units;
                f.projects = add(f.projects, units)?;
                let centi = mul(units, 100)?;
                *h = add(*h, centi)?;
                tally(&mut self.input_centi, key, centi);
            }
        }
        Ok(())
    }
    fn use_materials(
        &mut self,
        held: &mut BTreeMap<String, u64>,
        need: &BTreeMap<String, u64>,
    ) -> Result<()> {
        for (key, n) in need {
            let have = held.get_mut(key).ok_or("missing engineering material")?;
            *have = have
                .checked_sub(*n)
                .ok_or("insufficient engineering materials")?;
            tally(&mut self.used_centi, key, *n);
        }
        Ok(())
    }
    fn refund_pool(&mut self, pool: &mut Pool, held: &mut BTreeMap<String, u64>) -> Result<()> {
        for (key, n) in std::mem::take(held) {
            let value = add(self.loose[pool.index].get(&key).copied().unwrap_or(0), n)?;
            let whole = value / 100;
            self.loose[pool.index].insert(key.clone(), value % 100);
            if whole > 0 {
                let f = pool.ledger.flows.get_mut(&key).unwrap();
                f.closing = add(f.closing, whole)?;
                f.project_returns = add(f.project_returns, whole)?;
                tally(&mut self.output_centi, &key, mul(whole, 100)?);
            }
        }
        Ok(())
    }
    pub(super) fn maintain(
        &mut self,
        c: &Validated,
        pools: &mut [Pool],
        day: &mut FiscalDay,
    ) -> Result<()> {
        let cfg = &c.extensions().engineering.as_ref().unwrap().maintenance;
        for pool in pools {
            let machines = pool.machines;
            if machines == 0 {
                continue;
            }
            let needs: BTreeMap<_, _> = cfg
                .materials_centi
                .iter()
                .map(|(key, n)| Ok((key.clone(), mul(*n, machines)?)))
                .collect::<Result<_>>()?;
            let cost = mul(cfg.cash_centi, machines)?;
            let charge = self.quote(day.government.slot as usize, day, cost)?;
            if let Some(charge) = charge
                && self.enough(pool, &BTreeMap::new(), &needs)?
            {
                let mut held = BTreeMap::new();
                self.reserve(pool, &mut held, &needs)?;
                self.use_materials(&mut held, &needs)?;
                self.refund_pool(pool, &mut held)?;
                self.debit(day, cost, charge)?;
                self.sites[pool.index].maintenance_spent += u128::from(cost);
                for (key, n) in &needs {
                    *self.sites[pool.index]
                        .maintenance_materials
                        .entry(key.clone())
                        .or_default() += u128::from(*n);
                }
                self.sites[pool.index].missed = 0;
            } else {
                let site = &mut self.sites[pool.index];
                site.missed = site
                    .missed
                    .checked_add(1)
                    .ok_or("maintenance delay overflow")?;
                if site.missed >= cfg.grace_days {
                    site.missed = 0;
                    let d = site.damage.entry(DamageCause::Maintenance).or_default();
                    *d = add(*d, 1)?;
                    site.maintenance_damage = add(site.maintenance_damage, 1)?;
                    pool.machines -= 1;
                }
            }
        }
        Ok(())
    }
    fn crew(pools: &mut [Pool]) -> bool {
        for pool in pools {
            if pool.jobs > 0 && pool.sectors.is_none_or(|v| v[1] > 0) {
                pool.jobs -= 1;
                if let Some(v) = &mut pool.sectors {
                    v[1] -= 1;
                }
                pool.ledger.engineering_jobs += 1;
                return true;
            }
        }
        false
    }
    pub(super) fn projects(
        &mut self,
        c: &Validated,
        regions: &[super::Region],
        pools: &mut [Pool],
        day: &mut FiscalDay,
        mut capacity: u64,
    ) -> Result<()> {
        let cfg = c.extensions().engineering.as_ref().unwrap();
        let mut order: Vec<_> = self
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.owner == day.government && !finished(t.stage) && t.stage != ProjectStage::Queued
            })
            .map(|(i, _)| i)
            .collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(self.tasks[i].priority), i));
        for i in order {
            let p = &cfg.projects[i];
            let mut task = self.tasks[i].clone();
            task.blocked = None;
            if task.paused {
                task.blocked = Some("paused".into());
                self.tasks[i] = task;
                continue;
            }
            let src = locate(c, &p.region);
            let controlled = regions[src].controller == task.owner
                && regions[task.stock_region].controller == task.owner
                && contract(c, &p.effect)
                    .is_none_or(|v| regions[locate(c, &v.to)].controller == task.owner);
            if !controlled {
                task.blocked = Some("control".into());
                self.tasks[i] = task;
                continue;
            }
            if task.stage == ProjectStage::Transit {
                let quantity = contract(c, &p.effect).unwrap().quantity;
                let gear = &c.extensions().economy.as_ref().unwrap().equipment;
                if task.materials.get(gear).copied().unwrap_or(0) < mul(quantity, 100)? {
                    task.blocked = Some("delivery".into());
                    self.tasks[i] = task;
                    continue;
                }
                task.stage = ProjectStage::Install;
                task.progress = 0;
                task.required = u64::from(cfg.install_days);
            }
            let max_today = if matches!(
                p.effect,
                ProjectEffect::Refit { .. } | ProjectEffect::Relocate { .. }
            ) {
                1
            } else {
                u64::MAX
            };
            let mut done = 0;
            while task.progress < task.required && done < max_today {
                if capacity == 0 {
                    task.blocked = Some("construction capacity".into());
                    break;
                }
                let pool_index = pools
                    .iter()
                    .position(|v| v.index == task.stock_region)
                    .ok_or("project site is not controlled")?;
                let final_work = task.progress + 1 == task.required;
                let mut needs = p.materials_centi_per_work.clone();
                let installed = if final_work {
                    match &p.effect {
                        ProjectEffect::Build { machines, .. }
                        | ProjectEffect::Procure { machines, .. } => *machines,
                        ProjectEffect::Relocate { .. } if task.stage == ProjectStage::Install => {
                            contract(c, &p.effect).unwrap().quantity
                        }
                        _ => 0,
                    }
                } else {
                    0
                };
                if let ProjectEffect::Procure { machines, .. } = &p.effect
                    && task
                        .materials
                        .get(&c.extensions().economy.as_ref().unwrap().equipment)
                        .copied()
                        .unwrap_or(0)
                        < mul(*machines, 100)?
                {
                    task.blocked = Some("delivery".into());
                    break;
                }
                let equipment = &c.extensions().economy.as_ref().unwrap().equipment;
                if installed > 0 {
                    let value = needs.entry(equipment.clone()).or_default();
                    *value = add(*value, mul(installed, 100)?)?;
                }
                if let ProjectEffect::Repair { machines, cause } = &p.effect
                    && self.sites[src].damage.get(cause).copied().unwrap_or(0) < *machines
                {
                    task.blocked = Some("damage".into());
                    break;
                }
                if !self.enough(&pools[pool_index], &task.materials, &needs)? {
                    task.blocked = Some("materials".into());
                    break;
                }
                let Some(charge) =
                    self.quote(day.government.slot as usize, day, p.cash_centi_per_work)?
                else {
                    task.blocked = Some("budget".into());
                    break;
                };
                if !Self::crew(pools) {
                    task.blocked = Some("construction workers".into());
                    break;
                }
                self.reserve(&mut pools[pool_index], &mut task.materials, &needs)?;
                self.use_materials(&mut task.materials, &needs)?;
                self.debit(day, p.cash_centi_per_work, charge)?;
                task.progress += 1;
                task.total_work = add(task.total_work, 1)?;
                task.spent = add(task.spent, p.cash_centi_per_work)?;
                capacity -= 1;
                done += 1;
                if final_work {
                    match &p.effect {
                        ProjectEffect::Build {
                            machines,
                            jobs,
                            power,
                        } => {
                            let s = &mut self.sites[src];
                            s.machines = add(s.machines, *machines)?;
                            s.jobs = add(s.jobs, *jobs)?;
                            s.power = add(s.power, *power)?;
                            task.stage = ProjectStage::Done;
                        }
                        ProjectEffect::Repair { machines, cause } => {
                            *self.sites[src].damage.get_mut(cause).unwrap() -= machines;
                            task.stage = ProjectStage::Done;
                        }
                        ProjectEffect::Procure { machines, .. } => {
                            self.sites[src].machines = add(self.sites[src].machines, *machines)?;
                            task.stage = ProjectStage::Done;
                        }
                        ProjectEffect::Refit { line: key, recipe } => {
                            let row = &mut self.lines[line(c, key)];
                            let preview = refit_preview(c, &row.recipe, recipe, row.proficiency);
                            row.recipe = recipe.clone();
                            row.proficiency = preview.proficiency_after;
                            row.capacity_credit = 0;
                            task.stage = ProjectStage::Done;
                        }
                        ProjectEffect::Relocate { line: key, .. } => {
                            let shipping = contract(c, &p.effect).unwrap();
                            if task.stage == ProjectStage::Dismantle {
                                self.sites[src].machines -= shipping.quantity;
                                task.staged = shipping.quantity;
                                task.detached = true;
                                self.lines[line(c, key)].offline = true;
                                tally(
                                    &mut self.input_centi,
                                    equipment,
                                    mul(shipping.quantity, 100)?,
                                );
                                self.refund_pool(&mut pools[pool_index], &mut task.materials)?;
                                task.stock_region = locate(c, &shipping.to);
                                task.stage = ProjectStage::Transit;
                                task.progress = 0;
                                task.required = u64::from(cfg.install_days);
                            } else {
                                self.sites[task.stock_region].machines =
                                    add(self.sites[task.stock_region].machines, shipping.quantity)?;
                                self.lines[line(c, key)].region = task.stock_region;
                                self.lines[line(c, key)].offline = false;
                                task.stage = ProjectStage::Done;
                            }
                        }
                    }
                    if task.stage == ProjectStage::Done {
                        self.refund_pool(&mut pools[pool_index], &mut task.materials)?;
                    }
                    break;
                }
            }
            self.tasks[i] = task;
        }
        Ok(())
    }
    pub(super) fn improve(&mut self, c: &Validated, pools: &[Pool]) {
        let cfg = c.extensions().engineering.as_ref().unwrap();
        let e = c.extensions().economy.as_ref().unwrap();
        for pool in pools {
            for record in &pool.ledger.lines {
                if record.batches > 0
                    && let Ok(i) = e.lines.binary_search_by(|l| l.id.cmp(&record.id))
                {
                    self.lines[i].proficiency = self.lines[i]
                        .proficiency
                        .saturating_add(cfg.proficiency_gain)
                        .min(10000);
                }
            }
        }
    }
}
impl State {
    pub(super) fn builder_capacity(&self, c: &Validated, g: GovernmentId) -> Result<u64> {
        let country = self.governments[g.slot as usize].country;
        let limit = c.extensions().engineering.as_ref().unwrap().builders
            [&c.scenario().countries[country.0 as usize]];
        let mut weights = vec![0u64; self.governments.len()];
        for (i, r) in self.regions.iter().enumerate() {
            if self.governments[r.controller.slot as usize].country == country {
                let jobs = self
                    .people
                    .as_ref()
                    .map_or(self.works.as_ref().unwrap().sites[i].jobs, |p| p.jobs(i, 1));
                weights[r.controller.slot as usize] =
                    add(weights[r.controller.slot as usize], jobs)?;
            }
        }
        Ok(crate::allocate(limit, &weights)?[g.slot as usize])
    }
    pub(super) fn engineering_conflict(&self, seat: SeatId, id: u64) -> bool {
        self.works
            .as_ref()
            .is_some_and(|w| w.history[seat.0 as usize].contains_key(&id))
    }
    pub(super) fn engineering_view(
        &self,
        c: &Validated,
        g: GovernmentId,
    ) -> Option<EngineeringView> {
        self.works.as_ref().map(|w| w.view(c, &self.regions, g))
    }
    pub(super) fn engineering_gate(&self, c: &Validated, i: usize) -> bool {
        let Some(w) = &self.works else {
            return true;
        };
        w.tasks
            .iter()
            .zip(&c.extensions().engineering.as_ref().unwrap().projects)
            .find(|(_, p)| {
                contract(c, &p.effect).is_some_and(|v| v.id == c.scenario().contracts[i].id)
            })
            .is_none_or(|(t, _)| !t.paused && !finished(t.stage) && t.stage != ProjectStage::Queued)
    }
    pub(super) fn engineering_source(&self, c: &Validated, i: usize) -> Option<u64> {
        self.works.as_ref().and_then(|w| {
            w.tasks
                .iter()
                .zip(&c.extensions().engineering.as_ref().unwrap().projects)
                .find(|(_, p)| {
                    matches!(p.effect, ProjectEffect::Relocate { .. })
                        && contract(c, &p.effect).unwrap().id == c.scenario().contracts[i].id
                })
                .map(|(t, _)| {
                    if t.stage == ProjectStage::Transit && !t.paused {
                        t.staged
                    } else {
                        0
                    }
                })
        })
    }
    pub(super) fn engineering_ship(&mut self, c: &Validated, i: usize) -> Result<bool> {
        let Some(w) = &mut self.works else {
            return Ok(false);
        };
        let Some((task, _)) = w
            .tasks
            .iter_mut()
            .zip(&c.extensions().engineering.as_ref().unwrap().projects)
            .find(|(_, p)| {
                matches!(p.effect, ProjectEffect::Relocate { .. })
                    && contract(c, &p.effect).unwrap().id == c.scenario().contracts[i].id
            })
        else {
            return Ok(false);
        };
        task.staged = task
            .staged
            .checked_sub(1)
            .ok_or("no dismantled equipment to ship")?;
        tally(
            &mut w.output_centi,
            &c.extensions().economy.as_ref().unwrap().equipment,
            100,
        );
        Ok(true)
    }
    pub(super) fn engineering_receive(
        &mut self,
        c: &Validated,
        i: usize,
        node: usize,
        q: u64,
    ) -> Result<bool> {
        let Some(mut works) = self.works.take() else {
            return Ok(false);
        };
        let found = works
            .tasks
            .iter()
            .zip(&c.extensions().engineering.as_ref().unwrap().projects)
            .position(|(_, p)| {
                contract(c, &p.effect).is_some_and(|v| v.id == c.scenario().contracts[i].id)
            });
        let Some(index) = found else {
            self.works = Some(works);
            return Ok(false);
        };
        let task = &mut works.tasks[index];
        let key = &c.extensions().economy.as_ref().unwrap().equipment;
        let centi = mul(q, 100)?;
        tally(&mut works.input_centi, key, centi);
        if task.stage == ProjectStage::Cancelled || task.stock_region != node {
            let value = stock(self, c, node, key);
            *value = add(*value, q)?;
            tally(&mut works.output_centi, key, centi);
        } else {
            let value = task.materials.entry(key.clone()).or_default();
            *value = add(*value, centi)?;
        }
        self.works = Some(works);
        Ok(true)
    }
    pub(super) fn apply_engineering(
        &mut self,
        c: &Validated,
        seat: SeatId,
        cmd: SetEngineering,
    ) -> Result<Receipt> {
        let reply = |decision| Receipt {
            request: cmd.request,
            tick: self.next_tick,
            decision,
        };
        let Some(actor) = self.seats.get(seat.0 as usize) else {
            return Ok(reply(Decision::Unauthorized));
        };
        if cmd.request == 0 {
            return Ok(reply(Decision::InvalidRequest));
        }
        if self.control_conflict(seat, cmd.request)
            || self.diplomatic_conflict(seat, cmd.request)
            || self.joint_conflict(seat, cmd.request)
            || self.tech_conflict(seat, cmd.request)
            || self.army_conflict(seat, cmd.request)
            || self.rules_conflict(seat, cmd.request)
        {
            return Ok(reply(Decision::Conflict));
        }
        if actor.history.contains_key(&cmd.request)
            || self.people_conflict(seat, cmd.request)
            || self
                .accounts
                .as_ref()
                .is_some_and(|a| a.policies[seat.0 as usize].contains_key(&cmd.request))
            || self
                .admin
                .queued
                .values()
                .flatten()
                .any(|(s, v)| *s == seat && v.request == cmd.request)
        {
            return Ok(reply(Decision::Conflict));
        }
        let w = self.works.as_ref().ok_or("no engineering module")?;
        if let Some((old, r)) = w.history[seat.0 as usize].get(&cmd.request) {
            return Ok(if *old == cmd {
                *r
            } else {
                reply(Decision::Conflict)
            });
        }
        let mut decision = if !self.live(cmd.government) {
            Decision::StaleGovernment
        } else if actor.government != cmd.government {
            Decision::Unauthorized
        } else {
            Decision::Applied
        };
        let mut candidate = self.clone();
        if decision == Decision::Applied {
            decision = match candidate.engineering_order(c, cmd.government, cmd.order) {
                Ok(()) => Decision::Applied,
                Err(reason) if reason == "unauthorized" => Decision::Unauthorized,
                Err(_) => Decision::InvalidRequest,
            };
        }
        let receipt = reply(decision);
        if decision == Decision::Applied {
            *self = candidate;
        }
        self.works.as_mut().unwrap().history[seat.0 as usize].insert(cmd.request, (cmd, receipt));
        Ok(receipt)
    }
    pub(super) fn engineering_order(
        &mut self,
        c: &Validated,
        g: GovernmentId,
        order: EngineeringOrder,
    ) -> Result<()> {
        let mut w = self.works.take().unwrap();
        let target = match order {
            EngineeringOrder::Start(id) | EngineeringOrder::Cancel(id) => Some(id),
            EngineeringOrder::Pause { project, .. }
            | EngineeringOrder::Priority { project, .. }
            | EngineeringOrder::Stock { project, .. } => Some(project),
            _ => None,
        };
        if let Some(id) = target {
            let t = w.tasks.get(id.0 as usize).ok_or("unknown project")?;
            if t.owner != g || self.regions[t.stock_region].controller != g {
                return Err("unauthorized".into());
            }
        }
        match order {
            EngineeringOrder::Budget(policy) => w.money[g.slot as usize].policy = Some(policy),
            EngineeringOrder::Disable { region, disabled } => {
                let i = region.0 as usize;
                if self.regions.get(i).is_none_or(|r| r.controller != g) {
                    return Err("unauthorized".into());
                }
                w.sites[i].disabled = disabled;
            }
            EngineeringOrder::Start(id) => w.start(c, id.0 as usize)?,
            EngineeringOrder::Pause { project, paused } => {
                let t = &mut w.tasks[project.0 as usize];
                if finished(t.stage) {
                    return Err("closed project".into());
                }
                t.paused = paused;
            }
            EngineeringOrder::Priority { project, priority } => {
                w.tasks[project.0 as usize].priority = priority
            }
            EngineeringOrder::Stock {
                project,
                resource,
                quantity,
            } => {
                if quantity == 0 {
                    return Err("empty material transfer".into());
                }
                let i = project.0 as usize;
                let t = &mut w.tasks[i];
                let p = &c.extensions().engineering.as_ref().unwrap().projects[i];
                if finished(t.stage) {
                    return Err("closed project".into());
                }
                let key = c
                    .scenario()
                    .resources
                    .get(resource as usize)
                    .ok_or("unknown project material")?;
                let equipment = &c.extensions().economy.as_ref().unwrap().equipment;
                if (!p.materials_centi_per_work.contains_key(key) && key != equipment)
                    || (key == equipment && contract(c, &p.effect).is_some())
                {
                    return Err("material is reserved for delivery".into());
                }
                let value = stock(self, c, t.stock_region, key);
                *value = value
                    .checked_sub(quantity)
                    .ok_or("insufficient on-site stock")?;
                let centi = mul(quantity, 100)?;
                let held = t.materials.entry(key.clone()).or_default();
                *held = add(*held, centi)?;
                tally(&mut w.input_centi, key, centi);
            }
            EngineeringOrder::Cancel(id) => {
                let i = id.0 as usize;
                let p = &c.extensions().engineering.as_ref().unwrap().projects[i];
                let mut t = w.tasks[i].clone();
                if finished(t.stage) {
                    return Err("closed project".into());
                }
                w.refund_state(self, c, t.stock_region, &mut t.materials)?;
                if t.staged > 0 {
                    let source = locate(c, &p.region);
                    if self.regions[source].controller != g {
                        return Err("unauthorized".into());
                    }
                    let key = &c.extensions().economy.as_ref().unwrap().equipment;
                    let value = stock(self, c, source, key);
                    *value = add(*value, t.staged)?;
                    tally(&mut w.output_centi, key, mul(t.staged, 100)?);
                    t.staged = 0;
                }
                t.stage = ProjectStage::Cancelled;
                t.blocked = None;
                w.tasks[i] = t;
            }
        }
        self.works = Some(w);
        Ok(())
    }
}
fn stock<'a>(state: &'a mut State, c: &Validated, i: usize, key: &str) -> &'a mut u64 {
    let inventory = &mut state.regions[i].industry;
    if key == c.extensions().economy.as_ref().unwrap().primary {
        &mut inventory.stock
    } else {
        inventory.other_stocks.entry(key.into()).or_default()
    }
}
impl Works {
    fn refund_state(
        &mut self,
        state: &mut State,
        c: &Validated,
        i: usize,
        held: &mut BTreeMap<String, u64>,
    ) -> Result<()> {
        for (key, n) in std::mem::take(held) {
            let value = add(self.loose[i].get(&key).copied().unwrap_or(0), n)?;
            self.loose[i].insert(key.clone(), value % 100);
            let whole = value / 100;
            let inventory = stock(state, c, i, &key);
            *inventory = add(*inventory, whole)?;
            tally(&mut self.output_centi, &key, mul(whole, 100)?);
        }
        Ok(())
    }
}
impl Engine {
    pub fn engineering_audit(&self) -> Option<EngineeringAudit> {
        self.state.works.as_ref().map(|w| EngineeringAudit {
            installed_machines: w.sites.iter().map(|f| u128::from(f.machines)).sum(),
            reserved_resources_centi: w
                .held(&self.content)
                .expect("validated engineering materials"),
            cash_credit_centi: w.money.iter().map(|m| u128::from(m.credit)).sum(),
            spent_centi: w.money.iter().map(|m| m.spent).sum(),
        })
    }
    pub fn rule_facility_damage(
        &mut self,
        request: u64,
        region: RegionId,
        cause: DamageCause,
        count: u64,
    ) -> Result<()> {
        if request == 0 || count == 0 {
            return Err("invalid facility damage fact".into());
        }
        let mut next = self.state.clone();
        let w = next.works.as_mut().ok_or("no engineering module")?;
        if let Some(previous) = w.damage_facts.get(&request) {
            return if *previous == (region, cause, count) {
                Ok(())
            } else {
                Err("facility damage conflict".into())
            };
        }
        let f = w
            .sites
            .get_mut(region.0 as usize)
            .ok_or("unknown facility")?;
        let value = f.damage.entry(cause).or_default();
        *value = add(*value, count)?;
        w.damage_facts.insert(request, (region, cause, count));
        next.validate(&self.content)?;
        self.state = next;
        Ok(())
    }
}

impl State {
    pub(super) fn validate_engineering(&self, c: &Validated) -> Result<()> {
        let (w, cfg) = match (&self.works, &c.extensions().engineering) {
            (None, None) => return Ok(()),
            (Some(w), Some(cfg)) => (w, cfg),
            _ => return Err("engineering state mismatch".into()),
        };
        let e = c.extensions().economy.as_ref().unwrap();
        if w.sites.len() != self.regions.len()
            || w.loose.len() != self.regions.len()
            || w.lines.len() != e.lines.len()
            || w.tasks.len() != cfg.projects.len()
            || w.money.len() != self.governments.len()
            || w.history.len() != self.seats.len()
        {
            return Err("invalid engineering dimensions".into());
        }
        let mut machines: Vec<i128> = c
            .scenario()
            .regions
            .iter()
            .map(|r| i128::from(e.sites.get(&r.id).map_or(0, |s| s.machines)))
            .collect();
        let mut jobs: Vec<u64> = c
            .scenario()
            .regions
            .iter()
            .map(|r| e.sites.get(&r.id).map_or(0, |s| s.jobs))
            .collect();
        let mut power: Vec<u64> = c
            .scenario()
            .regions
            .iter()
            .map(|r| e.sites.get(&r.id).map_or(0, |s| s.power))
            .collect();
        let mut damage: Vec<BTreeMap<DamageCause, i128>> = c
            .scenario()
            .regions
            .iter()
            .map(|r| {
                cfg.damage.get(&r.id).map_or_else(BTreeMap::new, |v| {
                    v.iter().map(|(k, n)| (*k, i128::from(*n))).collect()
                })
            })
            .collect();
        let mut expected_used = BTreeMap::<String, u128>::new();
        let mut expected_spent = 0u128;
        for (id, (region, cause, n)) in &w.damage_facts {
            if *id == 0 || *n == 0 || region.0 as usize >= self.regions.len() {
                return Err("invalid facility damage history".into());
            }
            *damage[region.0 as usize].entry(*cause).or_default() += i128::from(*n);
        }
        for (i, (t, p)) in w.tasks.iter().zip(&cfg.projects).enumerate() {
            if !self.live(t.owner)
                || t.stock_region >= self.regions.len()
                || t.required == 0
                || t.progress > t.required
                || t.spent != mul(t.total_work, p.cash_centi_per_work)?
                || t.materials.keys().any(|k| !e.load.contains_key(k))
                || (finished(t.stage) && t.materials.values().any(|n| *n != 0))
            {
                return Err(format!("invalid project state {}", p.id));
            }
            let source = locate(c, &p.region);
            match (&p.effect, &t.refit_start) {
                (ProjectEffect::Refit { recipe, .. }, Some((old, bp))) => {
                    if !e.recipes.iter().any(|r| &r.id == old)
                        || *bp == 0
                        || *bp > 10000
                        || t.stage == ProjectStage::Queued
                        || t.required != u64::from(refit_preview(c, old, recipe, *bp).days)
                    {
                        return Err("invalid refit preview history".into());
                    }
                }
                (ProjectEffect::Refit { .. }, None)
                    if t.stage == ProjectStage::Queued
                        || t.stage == ProjectStage::Cancelled && t.total_work == 0 => {}
                (ProjectEffect::Refit { .. }, None) => return Err("missing refit history".into()),
                (_, Some(_)) => return Err("unexpected refit history".into()),
                _ => {}
            }
            expected_spent += u128::from(t.spent);
            for (key, n) in &p.materials_centi_per_work {
                *expected_used.entry(key.clone()).or_default() +=
                    u128::from(mul(*n, t.total_work)?);
            }
            if let ProjectEffect::Relocate { .. } = &p.effect {
                let shipping = contract(c, &p.effect).unwrap();
                let target = locate(c, &shipping.to);
                let maximum = u64::from(cfg.dismantle_days) + u64::from(cfg.install_days);
                let correct = match t.stage {
                    ProjectStage::Queued => !t.detached && t.total_work == 0 && t.progress == 0,
                    ProjectStage::Dismantle => {
                        !t.detached
                            && t.total_work == t.progress
                            && t.required == u64::from(cfg.dismantle_days)
                    }
                    ProjectStage::Transit => {
                        t.detached
                            && t.total_work == u64::from(cfg.dismantle_days)
                            && t.progress == 0
                    }
                    ProjectStage::Install => {
                        t.detached
                            && t.total_work == u64::from(cfg.dismantle_days) + t.progress
                            && t.required == u64::from(cfg.install_days)
                    }
                    ProjectStage::Done => {
                        t.detached && t.total_work == maximum && t.progress == t.required
                    }
                    ProjectStage::Cancelled => t.total_work <= maximum,
                    ProjectStage::Work => false,
                };
                if !correct
                    || t.staged > shipping.quantity
                    || (t.staged > 0 && !t.detached)
                    || (t.stage == ProjectStage::Done && t.staged != 0)
                    || t.stock_region != if t.detached { target } else { source }
                {
                    return Err("invalid relocation stages or equipment".into());
                }
                if t.detached {
                    machines[source] -= i128::from(shipping.quantity);
                }
                if t.stage == ProjectStage::Done {
                    machines[target] += i128::from(shipping.quantity);
                    *expected_used.entry(e.equipment.clone()).or_default() +=
                        u128::from(shipping.quantity) * 100;
                }
            } else {
                if t.detached
                    || t.staged != 0
                    || t.stock_region != source
                    || t.total_work != t.progress
                {
                    return Err("invalid project work ledger".into());
                }
                if t.stage == ProjectStage::Done && t.progress != t.required {
                    return Err("unfinished project marked complete".into());
                }
                if t.stage == ProjectStage::Done {
                    match &p.effect {
                        ProjectEffect::Build {
                            machines: n,
                            jobs: j,
                            power: p,
                        } => {
                            machines[source] += i128::from(*n);
                            jobs[source] = add(jobs[source], *j)?;
                            power[source] = add(power[source], *p)?;
                            *expected_used.entry(e.equipment.clone()).or_default() +=
                                u128::from(*n) * 100;
                        }
                        ProjectEffect::Procure { machines: n, .. } => {
                            machines[source] += i128::from(*n);
                            *expected_used.entry(e.equipment.clone()).or_default() +=
                                u128::from(*n) * 100;
                        }
                        ProjectEffect::Repair { machines, cause } => {
                            *damage[source].entry(*cause).or_default() -= i128::from(*machines);
                        }
                        _ => {}
                    }
                }
                if !matches!(p.effect, ProjectEffect::Refit { .. }) && t.required != p.work {
                    return Err("project work target disagrees with content".into());
                }
                if matches!(p.effect, ProjectEffect::Refit { .. })
                    && t.stage != ProjectStage::Queued
                    && !cfg.refit_days.map(u64::from).contains(&t.required)
                {
                    return Err("invalid refit downtime".into());
                }
            }
            if !matches!(
                p.effect,
                ProjectEffect::Relocate { .. } | ProjectEffect::Procure { .. }
            ) && t.owner != self.regions[source].controller
            {
                return Err("territorial project has a foreign controller".into());
            }
            let _ = i;
        }
        for (i, f) in w.sites.iter().enumerate() {
            if i128::from(f.machines) != machines[i]
                || f.jobs != jobs[i]
                || f.power != power[i]
                || f.missed >= cfg.maintenance.grace_days
            {
                return Err("facility assets disagree with completed projects".into());
            }
            *damage[i].entry(DamageCause::Maintenance).or_default() +=
                i128::from(f.maintenance_damage);
            for cause in [
                DamageCause::Maintenance,
                DamageCause::Combat,
                DamageCause::Accident,
            ] {
                if damage[i].get(&cause).copied().unwrap_or(0)
                    != i128::from(f.damage.get(&cause).copied().unwrap_or(0))
                {
                    return Err("facility damage history imbalance".into());
                }
            }
            w.capacity(c, i)?;
            expected_spent = expected_spent
                .checked_add(f.maintenance_spent)
                .ok_or("engineering spending overflow")?;
            for (k, n) in &f.maintenance_materials {
                if !e.load.contains_key(k) {
                    return Err("unknown maintenance material".into());
                }
                let value = expected_used.entry(k.clone()).or_default();
                *value = value
                    .checked_add(*n)
                    .ok_or("engineering material overflow")?;
            }
            if w.loose[i]
                .iter()
                .any(|(k, n)| !e.load.contains_key(k) || *n >= 100)
            {
                return Err("invalid fractional on-site material balance".into());
            }
        }
        for (i, l) in w.lines.iter().enumerate() {
            if l.region >= self.regions.len()
                || !e.recipes.iter().any(|r| r.id == l.recipe)
                || l.proficiency == 0
                || l.proficiency > 10000
                || l.capacity_credit >= 10000
            {
                return Err("invalid production line state".into());
            }
            let original = &e.lines[i];
            let detached = cfg.projects.iter().zip(&w.tasks).any(|(p, t)| {
                t.detached
                    && t.stage != ProjectStage::Done
                    && matches!(&p.effect,ProjectEffect::Relocate{line,..} if line==&original.id)
            });
            if l.offline != detached {
                return Err("production line dismantling state mismatch".into());
            }
            if l.recipe!=original.recipe&&!cfg.projects.iter().zip(&w.tasks).any(|(p,t)|t.stage==ProjectStage::Done&&matches!(&p.effect,ProjectEffect::Refit{line,recipe} if line==&original.id&&recipe==&l.recipe)) {return Err("production recipe was not refitted".into());}
            if l.region!=locate(c,&original.region)&&!cfg.projects.iter().zip(&w.tasks).any(|(p,t)|t.stage==ProjectStage::Done&&matches!(&p.effect,ProjectEffect::Relocate{line,..} if line==&original.id)&&contract(c,&p.effect).is_some_and(|v|locate(c,&v.to)==l.region)) {return Err("production line was not relocated".into());}
        }
        if w.money.iter().any(|m| {
            m.credit >= 100
                || m.policy.is_none()
                || Some(m.funded) != m.spent.checked_add(u128::from(m.credit))
        }) || w
            .money
            .iter()
            .try_fold(0u128, |n, m| n.checked_add(m.spent))
            .is_none_or(|n| n != expected_spent)
        {
            return Err("engineering cash or credit imbalance".into());
        }
        let held = w.held(c)?;
        for counter in [&w.input_centi, &w.output_centi, &w.used_centi] {
            if counter.keys().any(|k| !e.load.contains_key(k)) {
                return Err("unknown project resource".into());
            }
        }
        for k in e.load.keys() {
            let accounted = held
                .get(k)
                .copied()
                .unwrap_or(0)
                .checked_add(w.output_centi.get(k).copied().unwrap_or(0))
                .and_then(|n| n.checked_add(w.used_centi.get(k).copied().unwrap_or(0)));
            if accounted != Some(w.input_centi.get(k).copied().unwrap_or(0))
                || w.used_centi.get(k).copied().unwrap_or(0)
                    != expected_used.get(k).copied().unwrap_or(0)
            {
                return Err("engineering material imbalance".into());
            }
        }
        for (seat, h) in w.history.iter().enumerate() {
            for (id, (cmd, r)) in h {
                if *id == 0
                    || cmd.request != *id
                    || r.request != *id
                    || r.tick >= self.next_tick
                    || self.seats[seat].history.contains_key(id)
                    || self.accounts.as_ref().unwrap().policies[seat].contains_key(id)
                    || self
                        .people
                        .as_ref()
                        .is_some_and(|p| p.history[seat].contains_key(id))
                    || self
                        .admin
                        .queued
                        .values()
                        .flatten()
                        .any(|(s, v)| s.0 as usize == seat && v.request == *id)
                {
                    return Err("invalid engineering command history".into());
                }
            }
        }
        Ok(())
    }
}

impl Works {
    /// Air raids share the facility ledger with construction and repairs.
    pub(super) fn strike(&mut self, c: &Validated, region: usize, n: u64, t: u64) -> Result<u64> {
        let n = n.min(self.capacity(c, region)?[1]);
        if n == 0 {
            return Ok(0);
        }
        let mut id = (1u64 << 63) | (t << 32) | region as u64;
        while self.damage_facts.contains_key(&id) {
            id = add(id, 1)?;
        }
        self.damage_facts
            .insert(id, (RegionId(region as u32), DamageCause::Combat, n));
        *self.sites[region]
            .damage
            .entry(DamageCause::Combat)
            .or_default() += n;
        Ok(n)
    }
}
