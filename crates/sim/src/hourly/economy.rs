//! I01-I03. A government owns one budget, each region owns one frozen
//! input pool. Independent government plans are merged in stable slot order.
use super::{Decision, Engine, GovernmentId, Industry, Receipt, SeatId, State, add};
use crate::{Execution, allocate, production};
use game_content::{Economy, Recipe, Result, Validated};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn zero(n: &u64) -> bool {
    *n == 0
}
/// Inputs to the last industrial settlement, before the occupation adjustment.
/// Sources are (event instance, expanded effect index) in settlement order.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RuleOutput {
    pub sources: Vec<(u64, usize)>,
    pub raw: u64,
    pub manufactured: u64,
    pub repair_bp: u16,
    pub other_bp: i128,
    pub event_bp: i128,
    pub event_cap: Option<u64>,
    pub uncapped: u64,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StockFlow {
    pub opening: u64,
    pub produced: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_output: Option<RuleOutput>,
    pub inputs: u64,
    pub maintenance: u64,
    pub consumed: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub shipped: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub transport_fuel: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub projects: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub project_returns: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub rule_added: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub rule_removed: u64,
    pub unmet: u64,
    pub closing: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LineDay {
    pub id: String,
    pub requested: u32,
    pub batches: u32,
    pub spent: u64,
    pub constraint: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SiteDay {
    pub day: u32,
    pub government: GovernmentId,
    pub jobs_used: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub research_jobs: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub engineering_jobs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<[u64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workforce: Option<[u64; 2]>,
    pub machine_days: u64,
    pub power_used: u64,
    pub flows: BTreeMap<String, StockFlow>,
    pub lines: Vec<LineDay>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FiscalDay {
    pub day: u32,
    pub government: GovernmentId,
    pub opening: u64,
    pub income: u64,
    pub received: u64,
    pub paid: u64,
    pub unpaid: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub locked: u64,
    pub service: u64,
    pub upkeep: u64,
    pub arrears: [u64; 2],
    pub reserved: u64,
    pub production: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub engineering: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub rule_added: u64,
    #[serde(default, skip_serializing_if = "zero")]
    pub rule_removed: u64,
    pub released: u64,
    pub research: u64,
    pub closing: u64,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Treasury {
    override_policy: Option<Policy>,
    pub(super) last: Option<FiscalDay>,
    fractions: [u64; 2],
    arrears: [u64; 2],
    research_days: u32,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Workshop {
    pub(super) last: Option<SiteDay>,
    wear: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Accounts {
    pub(super) country_cash: Vec<u128>,
    pub(super) fiscal: Vec<Treasury>,
    pub(super) sites: Vec<Workshop>,
    pub(super) outstanding: Vec<u64>,
    pub(super) policies: Vec<BTreeMap<u64, (SetBudget, Receipt)>>,
}

impl Accounts {
    pub(super) fn new(c: &Validated, e: &Economy) -> Self {
        let s = c.scenario();
        Self {
            country_cash: s
                .countries
                .iter()
                .map(|id| u128::from(c.extensions().funds.get(id).copied().unwrap_or(0)))
                .collect(),
            fiscal: s
                .countries
                .iter()
                .map(|id| Treasury {
                    research_days: e.budgets[id].research_days,
                    ..Default::default()
                })
                .collect(),
            sites: vec![Workshop::default(); s.regions.len()],
            policies: vec![BTreeMap::new(); s.countries.len()],
            outstanding: e.payments.iter().map(|p| p.amount).collect(),
        }
    }
}

impl RuleOutput {
    pub(super) fn check(
        &self,
        (sources, bp, cap): (Vec<(u64, usize)>, i128, u64),
        produced: u64,
    ) -> Result<()> {
        if self.sources != sources
            || self.event_bp != bp
            || self.event_cap != (cap != u64::MAX).then_some(cap)
            || self.repair_bp > 10000
        {
            return Err("invalid production effect sources".into());
        }
        let modifier = self.other_bp.checked_add(bp).ok_or("modifier overflow")?;
        if self.uncapped
            != add(
                production(self.raw, self.repair_bp, modifier)?,
                production(self.manufactured, 0, modifier)?,
            )?
            || produced > self.uncapped.min(cap)
        {
            return Err("inconsistent production trace".into());
        }
        Ok(())
    }
}

impl StockFlow {
    fn check(&self) -> Result<()> {
        if u128::from(self.opening)
            + u128::from(self.produced)
            + u128::from(self.project_returns)
            + u128::from(self.rule_added)
            != [
                self.inputs,
                self.maintenance,
                self.consumed,
                self.shipped,
                self.transport_fuel,
                self.projects,
                self.rule_removed,
                self.closing,
            ]
            .into_iter()
            .map(u128::from)
            .sum::<u128>()
        {
            return Err("industrial stock imbalance".into());
        }
        Ok(())
    }
}

impl FiscalDay {
    fn check(&self) -> Result<()> {
        if self.reserved != add(self.production, self.released)?
            || [self.opening, self.income, self.received, self.rule_added]
                .into_iter()
                .map(u128::from)
                .sum::<u128>()
                != [
                    self.paid,
                    self.locked,
                    self.service,
                    self.upkeep,
                    self.research,
                    self.production,
                    self.engineering,
                    self.rule_removed,
                    self.closing,
                ]
                .into_iter()
                .map(u128::from)
                .sum::<u128>()
        {
            return Err("daily treasury imbalance".into());
        }
        Ok(())
    }
}

impl State {
    pub(super) fn validate_accounts(&self, c: &Validated) -> Result<()> {
        let (a, e) = match (&self.accounts, &c.extensions().economy) {
            (None, None)
                if self
                    .regions
                    .iter()
                    .all(|r| r.industry.other_stocks.is_empty()) =>
            {
                return Ok(());
            }
            (Some(a), Some(e)) => (a, e),
            _ => return Err("unexpected industrial state".into()),
        };
        if a.fiscal.len() != self.governments.len()
            || a.policies.len() != self.seats.len()
            || a.country_cash.len() != c.scenario().countries.len()
            || a.sites.len() != self.regions.len()
            || a.outstanding.len() != e.payments.len()
            || a.outstanding.iter().zip(&e.payments).any(|(left, p)| {
                *left > p.amount || (u64::from(p.day) > self.next_tick / 24 && *left != p.amount)
            })
        {
            return Err("incorrect industrial account dimensions or payments".into());
        }
        for (i, policies) in a.policies.iter().enumerate() {
            if policies.iter().any(|(id, (cmd, r))| {
                *id == 0
                    || cmd.request != *id
                    || r.request != *id
                    || r.tick >= self.next_tick
                    || self.seats[i].history.contains_key(id)
            }) {
                return Err("invalid budget command history".into());
            }
        }
        let day = (self.next_tick / 24) as u32;
        for (i, t) in a.fiscal.iter().enumerate() {
            if t.fractions.iter().any(|x| *x >= 1000) {
                return Err("invalid service cost remainder".into());
            }
            if let Some(d) = &t.last {
                if d.day != day || d.government.slot as usize != i || d.arrears != t.arrears {
                    return Err("invalid fiscal period".into());
                }
                d.check()?;
            }
        }
        let mut spent = vec![0u64; a.fiscal.len()];
        for (index, (r, site)) in self.regions.iter().zip(&a.sites).enumerate() {
            if site.wear >= 100
                || r.industry
                    .other_stocks
                    .keys()
                    .any(|k| k == &e.primary || !e.load.contains_key(k))
            {
                return Err("invalid industrial stock or machine wear".into());
            }
            if let Some(d) = &site.last {
                if d.day != day
                    || d.flows.keys().ne(e.load.keys())
                    || d.government.slot as usize >= self.governments.len()
                {
                    return Err("invalid production ledger".into());
                }
                let key = &c.scenario().regions[index].id;
                let batches = d
                    .lines
                    .iter()
                    .try_fold(0u64, |total, l| add(total, u64::from(l.batches)))?;
                let capacity = e.sites.get(key);
                let limits = d
                    .capabilities
                    .unwrap_or_else(|| capacity.map_or([0; 3], |s| [s.jobs, s.machines, s.power]));
                if d.capabilities.is_some() != self.works.is_some() {
                    return Err("missing dynamic facility capacity".into());
                }
                if d.machine_days != batches
                    || d.jobs_used != mul(batches, 10)?
                    || d.power_used != mul(batches, 5)?
                    || d.machine_days > limits[1]
                    || add(add(d.jobs_used, d.engineering_jobs)?, d.research_jobs)? > limits[0]
                    || d.power_used > limits[2]
                {
                    return Err("invalid industrial capacity ledger".into());
                }
                match (d.workforce, &self.people) {
                    (None, None) => {}
                    (Some(workforce), Some(_)) => {
                        let mut used = [0u64; 2];
                        for l in &d.lines {
                            let i = usize::from(!l.id.starts_with("raw/"));
                            used[i] = add(used[i], mul(u64::from(l.batches), 10)?)?;
                        }
                        used[1] = add(add(used[1], d.engineering_jobs)?, d.research_jobs)?;
                        if used.iter().zip(workforce).any(|(a, b)| *a > b) {
                            return Err("sector labor exceeds assigned workers".into());
                        }
                    }
                    _ => return Err("missing sector workforce".into()),
                }
                let gi = d.government.slot as usize;
                for line in &d.lines {
                    if line.batches > line.requested
                        || (line.batches < line.requested) != line.constraint.is_some()
                    {
                        return Err("invalid batch record".into());
                    }
                    spent[gi] = add(spent[gi], line.spent)?;
                }
                for (k, f) in &d.flows {
                    f.check()?;
                    if self.next_tick.is_multiple_of(24) && r.industry.quantity(e, k) != f.closing {
                        return Err("stock disagrees with closed ledger".into());
                    }
                }
            } else if day != 0 {
                return Err("missing production ledger".into());
            }
        }
        for (t, spent) in a.fiscal.iter().zip(spent) {
            if t.last.as_ref().map_or(0, |d| d.production) != spent {
                return Err("production charges disagree with treasury".into());
            }
        }
        Ok(())
    }
}

impl Industry {
    pub(super) fn quantity(&self, e: &Economy, key: &str) -> u64 {
        if key == e.primary {
            self.stock
        } else {
            self.other_stocks.get(key).copied().unwrap_or(0)
        }
    }
}

fn mul(n: u64, rate: u64) -> Result<u64> {
    n.checked_mul(rate).ok_or("industrial cost overflow".into())
}

pub(super) struct Pool {
    pub(super) index: usize,
    pub(super) ledger: SiteDay,
    pub(super) jobs: u64,
    pub(super) sectors: Option<[u64; 2]>,
    pub(super) power: u64,
    pub(super) machines: u64,
    wear: u64,
    repair: u16,
    raw: BTreeMap<String, u64>,
    bonus: i128,
    cap: u64,
}

impl Pool {
    pub(super) fn tool(&mut self, e: &Economy, spares: u64, line: &str) -> Result<Option<String>> {
        if let Some(reason) = self.blocked(None, e, 0, 1) {
            return Ok(Some(reason));
        }
        let needed = add(spares, u64::from(self.wear == 99))?;
        if self.ledger.flows[&e.equipment].closing < needed {
            return Ok(Some("tooling spares".into()));
        }
        self.take(None, e, 1);
        let flow = self.flow(&e.equipment);
        flow.closing -= spares;
        flow.projects = add(flow.projects, spares)?;
        self.ledger.lines.push(LineDay {
            id: format!("tooling/{line}"),
            requested: 1,
            batches: 1,
            spent: 0,
            constraint: None,
        });
        Ok(None)
    }
    fn new(index: usize, ctx: &Context, day: &FiscalDay) -> Result<Self> {
        let s = ctx.engine.content.scenario();
        let e = ctx.e;
        let r = &ctx.state.regions[index];
        let site = e.sites.get(&s.regions[index].id);
        let limits = ctx
            .state
            .works
            .as_ref()
            .map(|w| w.capacity(&ctx.engine.content, index))
            .transpose()?
            .unwrap_or_else(|| site.map_or([0; 3], |s| [s.jobs, s.machines, s.power]));
        let flows = e
            .load
            .keys()
            .map(|k| {
                let q = r.industry.quantity(e, k);
                (
                    k.clone(),
                    StockFlow {
                        opening: q,
                        closing: q,
                        ..Default::default()
                    },
                )
            })
            .collect();
        let (bonus, cap) = ctx.state.admin.output(index, day.day)?;
        Ok(Self {
            index,
            ledger: SiteDay {
                day: day.day,
                government: day.government,
                flows,
                lines: vec![],
                jobs_used: 0,
                research_jobs: 0,
                engineering_jobs: 0,
                capabilities: ctx.state.works.as_ref().map(|_| limits),
                workforce: ctx
                    .state
                    .people
                    .as_ref()
                    .map(|p| [p.jobs(index, 0), p.jobs(index, 1)]),
                machine_days: 0,
                power_used: 0,
            },
            jobs: ctx.state.people.as_ref().map_or(limits[0], |p| {
                (p.jobs(index, 0) + p.jobs(index, 1)).min(limits[0])
            }),
            sectors: ctx
                .state
                .people
                .as_ref()
                .map(|p| [p.jobs(index, 0), p.jobs(index, 1)]),
            power: limits[2],
            machines: limits[1],
            wear: ctx.accounts.sites[index].wear,
            repair: r.industry.repair_bp,
            raw: BTreeMap::new(),
            bonus,
            cap,
        })
    }

    fn flow(&mut self, key: &str) -> &mut StockFlow {
        self.ledger.flows.get_mut(key).expect("validated resource")
    }

    // Check every constraint before changing any balance. Installed machines
    // are capacity, spare equipment in storage is consumed only on wear rollover.
    fn blocked(
        &self,
        recipe: Option<&Recipe>,
        e: &Economy,
        cash: u64,
        sector: usize,
    ) -> Option<String> {
        if self.jobs < 10 || self.sectors.is_some_and(|v| v[sector] < 10) {
            return Some("jobs".into());
        }
        if self.machines == 0 {
            return Some("machines".into());
        }
        if self.power < 5 {
            return Some("power".into());
        }
        if let Some(r) = recipe {
            if cash < r.cost {
                return Some("budget".into());
            }
            for (k, n) in &r.inputs {
                if self.ledger.flows[k].closing < *n {
                    return Some(k.clone());
                }
            }
        }
        let spares = recipe
            .and_then(|r| r.inputs.get(&e.equipment))
            .copied()
            .unwrap_or(0);
        if self.wear == 99 && self.ledger.flows[&e.equipment].closing <= spares {
            return Some("maintenance".into());
        }
        None
    }

    fn take(&mut self, recipe: Option<&Recipe>, e: &Economy, sector: usize) {
        self.jobs -= 10;
        if let Some(v) = &mut self.sectors {
            v[sector] -= 10;
        }
        self.machines -= 1;
        self.power -= 5;
        self.ledger.jobs_used += 10;
        self.ledger.machine_days += 1;
        self.ledger.power_used += 5;
        self.wear += 1;
        if self.wear == 100 {
            self.wear = 0;
            let flow = self.flow(&e.equipment);
            flow.closing -= 1;
            flow.maintenance += 1;
        }
        if let Some(r) = recipe {
            for (k, n) in &r.inputs {
                let flow = self.flow(k);
                flow.closing -= n;
                flow.inputs += n;
            }
            let flow = self.flow(&r.output);
            // Factory totals are bounded when the line is dispatched.
            flow.produced += r.quantity;
        }
    }

    fn finish(&mut self, ctx: &Context) -> Result<()> {
        let s = ctx.engine.content.scenario();
        let id = &s.regions[self.index].id;
        let day = self.ledger.day;
        let mut needs = BTreeMap::new();
        for cell in s.cells.iter().filter(|c| &c.region == id) {
            let demand = ctx
                .state
                .people
                .as_ref()
                .map(|p| p.demand(&ctx.engine.content, self.index, &cell.resource))
                .transpose()?
                .flatten()
                .unwrap_or(cell.daily_need);
            needs.insert(&cell.resource, demand);
        }
        if let Some(p) = &ctx.state.people {
            for k in ctx
                .engine
                .content
                .extensions()
                .population
                .as_ref()
                .unwrap()
                .needs
                .keys()
            {
                needs.insert(k, p.demand(&ctx.engine.content, self.index, k)?.unwrap());
            }
        }
        for event in s.events.iter().filter(|v| v.day == day && &v.region == id) {
            let due = needs.entry(&event.resource).or_default();
            *due = add(*due, event.extra_need)?;
        }
        for (k, f) in &mut self.ledger.flows {
            let base = *ctx.modifiers.get(k).unwrap_or(&0)
                + ctx.state.technology.as_ref().map_or(0, |t| {
                    t.governments[self.ledger.government.slot as usize].bonus(
                        ctx.engine.content.technology().unwrap(),
                        k,
                        day,
                    )
                });
            let local = if k == &ctx.e.primary { self.bonus } else { 0 };
            let (rule_bp, rule_cap) = ctx.state.rule_output(self.index, k)?;
            let modifier = base
                .checked_add(local)
                .and_then(|n| n.checked_add(rule_bp))
                .ok_or("modifier overflow")?;
            let raw = self.raw.get(k).copied().unwrap_or(0);
            let manufactured = f.produced;
            let extracted = production(raw, self.repair, modifier)?;
            f.produced = add(extracted, production(manufactured, 0, modifier)?)?;
            if let Some(rules) = &ctx.state.rules {
                let sources = rules.origins(self.index, k, ctx.state.next_tick);
                if !sources.is_empty() {
                    f.rule_output = Some(RuleOutput {
                        sources,
                        raw,
                        manufactured,
                        repair_bp: self.repair,
                        other_bp: base + local,
                        event_bp: rule_bp,
                        event_cap: (rule_cap != u64::MAX).then_some(rule_cap),
                        uncapped: f.produced,
                    });
                }
            }
            if k == &ctx.e.primary {
                f.produced = f.produced.min(self.cap);
            }
            f.produced = f.produced.min(rule_cap);
            if let Some(b) = ctx.engine.content.battle()
                && ctx.state.governments[self.ledger.government.slot as usize].country
                    != ctx.state.diplomacy.as_ref().map_or_else(
                        || super::country(&ctx.engine.content, &s.regions[self.index].controller),
                        |d| d.owners[self.index],
                    )
            {
                f.produced =
                    (u128::from(f.produced) * u128::from(b.occupation_output_bp) / 10000) as u64;
            }
            let available = add(f.closing, f.produced)?;
            let demand = needs.get(k).copied().unwrap_or(0);
            f.consumed = demand.min(available);
            f.unmet = demand - f.consumed;
            f.closing = available - f.consumed;
            f.check()?;
        }
        Ok(())
    }
}

struct Context<'a> {
    engine: &'a Engine,
    state: &'a State,
    accounts: &'a Accounts,
    e: &'a Economy,
    modifiers: BTreeMap<String, i128>,
}

struct Plan {
    repairs: Vec<String>,
    tech: Option<super::technology::Program>,
    pools: Vec<Pool>,
    treasury: Treasury,
    day: FiscalDay,
    works: Option<super::engineering::Works>,
}

struct Work<'a> {
    pool: usize,
    record: usize,
    recipe: &'a Recipe,
    priority: u8,
    requested: u32,
    done: u32,
    stopped: bool,
}

impl Context<'_> {
    fn plan(&self, mut day: FiscalDay) -> Result<Plan> {
        let g = day.government;
        let slot = g.slot as usize;
        let s = self.engine.content.scenario();
        let country = self.state.governments[slot].country.0 as usize;
        let budget = self
            .accounts
            .policy(slot, &self.e.budgets[&s.countries[country]]);
        let mut treasury = self.accounts.fiscal[slot].clone();
        let mut pools = Vec::new();
        let mut population = 0u64;
        for (i, _) in self
            .state
            .regions
            .iter()
            .enumerate()
            .filter(|(_, r)| r.controller == g)
        {
            let residents = self
                .state
                .people
                .as_ref()
                .map(|p| p.total(i))
                .transpose()?
                .unwrap_or_else(|| {
                    self.e
                        .sites
                        .get(&s.regions[i].id)
                        .map_or(0, |site| site.population)
                });
            population = add(population, residents)?;
            pools.push(Pool::new(i, self, &day)?);
        }
        let mut works = self.state.works.as_ref().map(|w| w.plan(g));
        let builders = if works.is_some() {
            self.state.builder_capacity(&self.engine.content, g)?
        } else {
            0
        };
        let mut personnel = self
            .state
            .joint
            .as_ref()
            .map_or(0, |j| j.serving(&self.engine.content, Some(g)));
        for (index, (owner, _unit)) in self
            .state
            .admin
            .owners
            .iter()
            .zip(&self.engine.content.extensions().units)
            .enumerate()
        {
            if *owner == Some(g) {
                personnel = add(
                    personnel,
                    self.state.unit_personnel(&self.engine.content, index),
                )?;
            }
        }
        let mut due = [0; 2];
        for (i, (count, rate)) in [(population, 2u128), (personnel, 5)]
            .into_iter()
            .enumerate()
        {
            let total = u128::from(count) * rate + u128::from(treasury.fractions[i]);
            treasury.fractions[i] = (total % 1000) as u64;
            due[i] = add((total / 1000) as u64, treasury.arrears[i])?;
        }
        let free = if day.unpaid > 0 { 0 } else { day.closing };
        let service = allocate(free, &due)?;
        day.service = service[0];
        day.upkeep = service[1];
        day.arrears = [due[0] - service[0], due[1] - service[1]];
        treasury.arrears = day.arrears;
        day.closing -= day.service + day.upkeep;
        if let Some(w) = &mut works {
            w.maintain(&self.engine.content, &mut pools, &mut day)?;
        }
        let repairs = if let Some(j) = &self.state.joint {
            j.repairs(&self.engine.content, g, &mut pools, &mut day)?
        } else {
            vec![]
        };
        let mut available = if day.unpaid > 0 { 0 } else { day.closing };
        let mut tech = self
            .state
            .technology
            .as_ref()
            .map(|t| t.governments[slot].clone());
        if let Some(p) = &mut tech {
            if budget.research_first {
                p.research(&self.engine.content, self.state, &mut pools, &mut day)?;
            }
            p.tooling(&self.engine.content, self.state, &mut pools, &mut day)?;
            available = if day.unpaid > 0 { 0 } else { day.closing };
        }
        if budget.research_first && treasury.research_days > 0 && available > 0 {
            available -= 1;
            day.research = 1;
            day.closing -= 1;
            treasury.research_days -= 1;
        }
        if let Some(w) = &mut works
            && w.policy(&self.engine.content, g).first
        {
            w.projects(
                &self.engine.content,
                &self.state.regions,
                &mut pools,
                &mut day,
                builders,
            )?;
            available = if day.unpaid > 0 { 0 } else { day.closing };
        }
        // Extraction precedes processing but puts all output into a separate
        // column. No line ever reads that column as a source of inputs.
        let mut work = Vec::new();
        let mut requested = 0u128;
        for (index, pool) in pools.iter_mut().enumerate() {
            let name = &s.regions[pool.index].id;
            for c in s
                .cells
                .iter()
                .filter(|c| &c.region == name && c.base_output > 0)
            {
                let constraint = pool.blocked(None, self.e, 0, 0);
                if constraint.is_none() {
                    pool.take(None, self.e, 0);
                    pool.raw.insert(c.resource.clone(), c.base_output);
                }
                pool.ledger.lines.push(LineDay {
                    id: format!("raw/{}", c.resource),
                    requested: 1,
                    batches: u32::from(constraint.is_none()),
                    spent: 0,
                    constraint,
                });
            }
            for (line_index, l) in self.e.lines.iter().enumerate() {
                let region = works.as_ref().map_or_else(
                    || &l.region == name,
                    |w| w.lines[line_index].region == pool.index,
                );
                if !region || l.batches == 0 {
                    continue;
                }
                let recipe_key = works
                    .as_ref()
                    .map_or(&l.recipe, |w| &w.lines[line_index].recipe);
                let selection = self.state.technology.as_ref().map(|t| {
                    t.governments[slot].line(&self.engine.content, self.state, slot, day.day, l)
                });
                let recipe_key = selection.as_ref().map_or(recipe_key, |s| &s.0);
                let recipe = &self.e.recipes[self
                    .e
                    .recipes
                    .binary_search_by(|r| r.id.cmp(recipe_key))
                    .unwrap()];
                let stopped = self
                    .state
                    .works
                    .as_ref()
                    .is_some_and(|w| w.stopped(&self.engine.content, line_index));
                let planned = selection.as_ref().map_or(l.batches, |s| s.1);
                let quota = if stopped {
                    0
                } else if let Some(w) = &mut works {
                    w.line_quota(&self.engine.content, line_index)?.min(planned)
                } else {
                    planned
                };
                let constraint = if let Some(reason) = selection.as_ref().and_then(|s| s.2.clone())
                {
                    Some(reason)
                } else if stopped {
                    Some("project".into())
                } else if quota < planned {
                    Some("proficiency".into())
                } else {
                    None
                };
                requested = requested
                    .checked_add(u128::from(quota) * u128::from(recipe.cost))
                    .ok_or("production budget overflow")?;
                work.push(Work {
                    pool: index,
                    record: pool.ledger.lines.len(),
                    recipe,
                    priority: l.priority,
                    requested: quota,
                    done: 0,
                    stopped: false,
                });
                pool.ledger.lines.push(LineDay {
                    id: l.id.clone(),
                    requested: if planned == 0 { l.batches } else { planned },
                    batches: 0,
                    spent: 0,
                    constraint,
                });
            }
        }
        day.reserved = available
            .min(budget.production_limit)
            .min(requested.min(u128::from(u64::MAX)) as u64);
        let mut remaining = day.reserved;
        work.sort_by_key(|w| std::cmp::Reverse(w.priority));
        for group in work.chunk_by_mut(|a, b| a.priority == b.priority) {
            let offset = (day.day as usize - 1) % group.len();
            group.rotate_left(offset);
            // Weighted round robin by the midpoint of the next batch. Ties
            // follow the daily rotated stable line order.
            while let Some(i) = group
                .iter()
                .enumerate()
                .filter(|(_, w)| !w.stopped && w.done < w.requested)
                .min_by(|(_, a), (_, b)| {
                    ((2 * u128::from(a.done) + 1) * u128::from(b.requested))
                        .cmp(&((2 * u128::from(b.done) + 1) * u128::from(a.requested)))
                })
                .map(|(i, _)| i)
            {
                let w = &mut group[i];
                let pool = &mut pools[w.pool];
                if let Some(reason) = pool.blocked(Some(w.recipe), self.e, remaining, 1) {
                    pool.ledger.lines[w.record].constraint = Some(reason);
                    w.stopped = true;
                    continue;
                }
                add(
                    pool.ledger.flows[&w.recipe.output].produced,
                    w.recipe.quantity,
                )?;
                pool.take(Some(w.recipe), self.e, 1);
                remaining -= w.recipe.cost;
                w.done += 1;
                let rec = &mut pool.ledger.lines[w.record];
                rec.batches = w.done;
                rec.spent = add(rec.spent, w.recipe.cost)?;
            }
        }
        day.released = remaining;
        day.production = day.reserved - remaining;
        available -= day.production;
        day.closing -= day.production;
        if let Some(w) = &mut works
            && !w.policy(&self.engine.content, g).first
        {
            w.projects(
                &self.engine.content,
                &self.state.regions,
                &mut pools,
                &mut day,
                builders,
            )?;
            available = if day.unpaid > 0 { 0 } else { day.closing };
        }
        if !budget.research_first && treasury.research_days > 0 && available > 0 {
            day.research = 1;
            day.closing -= 1;
            treasury.research_days -= 1;
        }

        if let Some(p) = &mut tech {
            if !budget.research_first {
                p.research(&self.engine.content, self.state, &mut pools, &mut day)?;
            }
            p.confirm_lines(&self.engine.content, self.state, &pools, &day);
        }
        day.check()?;
        treasury.last = Some(day.clone());
        for pool in &mut pools {
            pool.finish(self)?;
        }
        if let Some(w) = &mut works {
            w.improve(&self.engine.content, &pools);
        }
        Ok(Plan {
            repairs,
            tech,
            works,
            pools,
            treasury,
            day,
        })
    }
}

impl Engine {
    pub(super) fn settle(
        &self,
        w: &mut State,
        e: &Economy,
        day: u32,
        execution: Execution,
    ) -> Result<()> {
        let s = self.content.scenario();
        let accounts = w.accounts.as_mut().ok_or("missing industrial accounts")?;
        let mut ledgers: Vec<_> = w
            .governments
            .iter()
            .enumerate()
            .map(|(slot, g)| {
                let opening = w.admin.cash[slot];
                FiscalDay {
                    government: GovernmentId {
                        slot: slot as u32,
                        generation: g.generation,
                    },
                    day,
                    opening,
                    income: 0,
                    received: 0,
                    paid: 0,
                    unpaid: 0,
                    locked: 0,
                    service: 0,
                    upkeep: 0,
                    arrears: [0; 2],
                    reserved: 0,
                    production: 0,
                    engineering: 0,
                    rule_added: 0,
                    rule_removed: 0,
                    released: 0,
                    research: 0,
                    closing: opening,
                }
            })
            .collect();
        // Opt-in populations provide the allocated workers at this boundary.
        for (i, def) in s.regions.iter().enumerate() {
            let slot = w.regions[i].controller.slot as usize;
            let country = w.governments[slot].country.0 as usize;
            let rate = e.budgets[&s.countries[country]].income_per_thousand;
            let ledger = &mut ledgers[slot];
            let jobs = w
                .people
                .as_ref()
                .map_or(e.sites.get(&def.id).map_or(0, |s| s.jobs), |p| {
                    (0..4).map(|sector| p.jobs(i, sector)).sum()
                });
            let mut income = mul(jobs / 1000, rate)?;
            if let Some(p) = &w.people {
                let requested = self
                    .content
                    .extensions()
                    .population
                    .as_ref()
                    .unwrap()
                    .regions[&def.id]
                    .jobs[3];
                if requested > 0 {
                    income = (u128::from(income) * u128::from(p.jobs(i, 3)) / u128::from(requested))
                        as u64;
                }
            }
            ledger.income = add(ledger.income, income)?;
            ledger.closing = add(ledger.closing, income)?;
        }
        // Due amounts are attached to founding obligations, surviving a split.
        // A receipt never funds another transfer in the same payment pass.
        for (p, left) in e.payments.iter().zip(&mut accounts.outstanding) {
            if p.day > day || *left == 0 {
                continue;
            }
            let payer = super::country(&self.content, &p.payer).0 as usize;
            let recipient = super::country(&self.content, &p.recipient).0 as usize;
            if let Some(t) = &w.technology
                && let Some(a) = self
                    .content
                    .technology()
                    .unwrap()
                    .agreements
                    .iter()
                    .find(|a| a.id == p.id)
                && (!State::licensed(w.diplomacy.as_ref(), &self.content, &a.id)
                    || day >= a.until_day
                    || t.governments[payer].left.contains(&a.id)
                    || t.governments[recipient].left.contains(&a.id)
                    || !t.governments[recipient].known(&a.project, day)
                    || ledgers[payer].closing < *left)
            {
                // A technology license activates on full payment, with no partial fee.
                continue;
            }
            let sent = (*left).min(ledgers[payer].closing);
            ledgers[payer].closing -= sent;
            *left -= sent;
            ledgers[payer].paid = add(ledgers[payer].paid, sent)?;
            ledgers[payer].unpaid = add(ledgers[payer].unpaid, *left)?;
            ledgers[recipient].received = add(ledgers[recipient].received, sent)?;
        }
        for d in &mut ledgers {
            d.closing = add(d.closing, d.received)?;
        }
        let mut modifiers = BTreeMap::new();
        for m in self.modifiers(day) {
            let bp = modifiers.entry(m.target.resource.clone()).or_insert(0i128);
            *bp = bp
                .checked_add(i128::from(m.modifier.add_basis_points))
                .ok_or("modifier overflow")?;
        }
        let ctx = Context {
            engine: self,
            state: w,
            accounts: w.accounts.as_ref().unwrap(),
            e,
            modifiers,
        };
        let plans: Vec<Result<_>> = match execution {
            Execution::Serial => ledgers.into_iter().map(|d| ctx.plan(d)).collect(),
            Execution::Parallel => ledgers.into_par_iter().map(|d| ctx.plan(d)).collect(),
        };
        let mut transfers = [0u128; 2];
        for result in plans {
            let Plan {
                repairs,
                tech,
                pools,
                treasury,
                day: d,
                works,
            } = result?;
            if let Some(patch) = works {
                let mut installed = w.works.take().unwrap();
                installed.merge(patch, w, d.government)?;
                w.works = Some(installed);
            }
            let a = w.accounts.as_mut().unwrap();
            let slot = d.government.slot as usize;
            let nation = w.governments[slot].country.0 as usize;
            let balance = &mut a.country_cash[nation];
            *balance = balance
                .checked_sub(u128::from(d.opening))
                .and_then(|n| n.checked_add(u128::from(d.closing)))
                .ok_or("country account overflow")?;
            transfers[0] += u128::from(d.paid);
            transfers[1] += u128::from(d.received);
            if let Some(p) = tech {
                let t = w.technology.as_mut().unwrap();
                t.governments[slot] = p;
                t.record_production(&self.content, &pools)?;
            }
            if let Some(j) = &mut w.joint {
                j.repaired(&self.content, repairs, w.next_tick);
            }
            a.fiscal[slot] = treasury;
            w.admin.cash[slot] = d.closing;
            for pool in pools {
                let industry = &mut w.regions[pool.index].industry;
                for (key, flow) in &pool.ledger.flows {
                    if industry.quantity(e, key) != flow.opening {
                        return Err(format!(
                            "opening stock mismatch in {} for {key}",
                            s.regions[pool.index].id
                        ));
                    }
                    if key == &e.primary {
                        industry.stock = flow.closing;
                        industry.last_output = Some(flow.produced);
                    } else {
                        industry.other_stocks.insert(key.clone(), flow.closing);
                    }
                }
                if pool
                    .ledger
                    .lines
                    .iter()
                    .any(|l| l.id.starts_with("raw/") && l.batches > 0)
                {
                    industry.repair_points =
                        add(industry.repair_points, u64::from(industry.repair_bp))?;
                }
                a.sites[pool.index] = Workshop {
                    wear: pool.wear,
                    last: Some(pool.ledger),
                };
            }
        }
        if transfers[0] != transfers[1] {
            return Err("unbalanced transfers".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub production_limit: u64,
    pub research_first: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetBudget {
    pub request: u64,
    pub government: GovernmentId,
    pub policy: Policy,
}

impl Accounts {
    pub(super) fn policy(&self, slot: usize, base: &game_content::Budget) -> Policy {
        self.fiscal[slot].override_policy.unwrap_or(Policy {
            production_limit: base.production_limit,
            research_first: base.research_first,
        })
    }
}

impl State {
    pub(super) fn apply_budget(&mut self, seat: SeatId, cmd: SetBudget) -> Result<Receipt> {
        let reply = |decision| Receipt {
            decision,
            request: cmd.request,
            tick: self.next_tick,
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
            || self.people_conflict(seat, cmd.request)
            || self.engineering_conflict(seat, cmd.request)
        {
            return Ok(reply(Decision::Conflict));
        }
        if actor.history.contains_key(&cmd.request)
            || self
                .admin
                .queued
                .values()
                .flatten()
                .any(|(s, c)| *s == seat && c.request == cmd.request)
        {
            return Ok(reply(Decision::Conflict));
        }
        let decision = if !self.live(cmd.government) {
            Decision::StaleGovernment
        } else if cmd.government != actor.government {
            Decision::Unauthorized
        } else {
            Decision::Applied
        };
        let a = self
            .accounts
            .as_mut()
            .ok_or("no industrial budget in this scenario")?;
        let history = &mut a.policies[seat.0 as usize];
        if let Some((original, result)) = history.get(&cmd.request) {
            return Ok(if cmd == *original {
                *result
            } else {
                reply(Decision::Conflict)
            });
        }
        if decision == Decision::Applied {
            a.fiscal[cmd.government.slot as usize].override_policy = Some(cmd.policy);
        }
        let result = reply(decision);
        history.insert(cmd.request, (cmd, result));
        Ok(result)
    }
}
