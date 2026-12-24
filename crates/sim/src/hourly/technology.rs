//! National research plans and explicit industrial adoption.
//! A frozen government plan is charged only for work actually performed.
use super::economy::Pool;
use super::*;
use game_content::technology::{FIELDS, Field, Project, ResearchPlan, TechnologyBook};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TechOrder {
    Preset(String),
    Plan(ResearchPlan),
    Queue(Option<Vec<String>>),
    Pause {
        project: String,
        paused: bool,
    },
    Leave(String),
    Pilot {
        line: String,
        model: String,
    },
    Produce {
        line: String,
        model: String,
        batches: u32,
    },
    Stop(String),
    Equip {
        unit: String,
        origin: String,
        model: String,
        quantity: u64,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetTechnology {
    pub request: u64,
    pub government: GovernmentId,
    pub order: TechOrder,
}

macro_rules! data{
    ($name:ident{$($k:ident:$t:ty),*$(,)?})=>{
        #[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
        #[serde(deny_unknown_fields)]
        pub struct $name{$(pub $k:$t),*}
    }
}
data!(Progress{started:u32,cost:u64,paid:u64,completed:Option<u32>,shared:Option<String>});
data!(LineChange{model:String,batches:u32,pilot:bool,remaining:u32,blocked:Option<String>,continuation:Option<String>});
data!(ResearchDay{day:u32,capacity:u64,spent:u64,allocated:BTreeMap<String,u64>,completed:Vec<String>,reason:Option<String>});
data!(Program{
    assigned:Option<Assignment>,fractions:[i32;6],weights:[u16;6],
    plan:Option<ResearchPlan>,queue:Option<Vec<String>>,paused:BTreeSet<String>,
    progress:BTreeMap<String,Progress>,lines:BTreeMap<String,LineChange>,
    pilots:BTreeMap<String,BTreeSet<String>>,left:BTreeSet<String>,week:Vec<ResearchDay>,
    invested:u64,
});
data!(Assignment{day:u32,plan:Option<ResearchPlan>,queue:Option<Vec<String>>,paused:BTreeSet<String>,institutes:BTreeSet<String>});
data!(Consignment{
    unit:UnitId,owner:GovernmentId,model:String,quantity:u64,path:Vec<RegionId>,
    sent:u64,arrival:u64,ready:u64
});
data!(Issued {
    unit: String,
    model: String,
    quantity: u64,
    fire_bp: u32,
    defense_bp: u32
});
data!(Candidate{project:String,field:Field,cost:u64,remaining:u64,estimate_days:Option<u64>,blocked:Option<String>});
data!(TechnologyView{
    government:GovernmentId,program:Program,candidates:Vec<Candidate>,licenses:BTreeSet<String>,
    shipments:Vec<Consignment>,issued:Vec<Issued>,stock:BTreeMap<String,BTreeMap<String,u64>>,
    drafts:Vec<String>, notices:Vec<String>
});
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Technology {
    pub(super) governments: Vec<Program>,
    pub(super) history: Vec<BTreeMap<u64, (SetTechnology, Receipt)>>,
    shipments: Vec<Consignment>,
    made: BTreeMap<String, u64>,
    lost: BTreeMap<String, u64>,
    notices: Vec<Vec<String>>,
}
fn day(tick: u64) -> u32 {
    (tick / 24 + 1) as u32
}
fn region(c: &Validated, k: &str) -> Option<usize> {
    c.geography()?
        .land
        .binary_search_by(|s| s.as_str().cmp(k))
        .ok()
}
fn queue_valid(book: &TechnologyBook, queue: &Option<Vec<String>>) -> bool {
    queue.as_ref().is_none_or(|q| {
        q.len() <= book.projects.len()
            && q.iter().collect::<BTreeSet<_>>().len() == q.len()
            && q.iter().all(|k| book.project(k).is_some())
    })
}
fn eligible<'a>(book: &'a TechnologyBook, key: &str) -> Option<&'a str> {
    book.models.get(key)?.technology.as_deref()
}
fn at_line(c: &Validated, w: &State, g: GovernmentId, id: &str) -> bool {
    c.extensions()
        .economy
        .as_ref()
        .unwrap()
        .lines
        .iter()
        .any(|l| l.id == id && w.regions[region(c, &l.region).unwrap()].controller == g)
}
#[derive(Default)]
struct Schedule<'a> {
    grants: Vec<(&'a Project, u64)>,
    weights: [u16; 6],
    fractions: [i32; 6],
}
impl Program {
    fn new(plan: Option<ResearchPlan>) -> Self {
        Self {
            assigned: None,
            fractions: [0; 6],
            weights: [0; 6],
            plan,
            queue: None,
            paused: BTreeSet::new(),
            progress: BTreeMap::new(),
            lines: BTreeMap::new(),
            pilots: BTreeMap::new(),
            left: BTreeSet::new(),
            week: vec![],
            invested: 0,
        }
    }
    pub(super) fn known(&self, k: &str, d: u32) -> bool {
        self.progress
            .get(k)
            .and_then(|p| p.completed)
            .is_some_and(|end| end < d)
    }
    pub(super) fn bonus(&self, b: &TechnologyBook, resource: &str, d: u32) -> i128 {
        b.projects
            .iter()
            .filter(|p| p.output.as_deref() == Some(resource) && self.known(&p.id, d))
            .map(|p| i128::from(p.bonus_bp))
            .sum()
    }
    fn block(&self, p: &Project, d: u32, industrial: u64) -> Option<&'static str> {
        if self
            .progress
            .get(&p.id)
            .is_some_and(|x| x.completed.is_some())
        {
            return Some("completed");
        }
        if self.paused.contains(&p.id) {
            return Some("paused");
        }
        if p.requires.iter().any(|pre| !self.known(pre, d)) {
            return Some("prerequisite");
        }
        if industrial < u64::from(p.min_machines) {
            return Some("industry");
        }
        if p.available_day.saturating_sub(d) > self.plan.as_ref().map_or(0, |v| v.ahead_days) {
            return Some("ahead limit");
        }
        None
    }
    fn schedule<'a>(
        &self,
        b: &'a TechnologyBook,
        d: u32,
        machines: u64,
        capacity: u64,
    ) -> Schedule<'a> {
        let Some(plan) = &self.plan else {
            return Schedule::default();
        };
        let mut choices = [None; 6];
        let order: Vec<_> = match &self.queue {
            Some(q) => q.iter().filter_map(|k| b.project(k)).collect(),
            None => b.projects.iter().collect(),
        };
        for p in order {
            if self.block(p, d, machines).is_none() {
                choices[p.field.index()].get_or_insert(p);
            }
        }
        let mut weights = plan.shares.map(u64::from);
        if let Some(f) = plan.fallback
            && choices[f.index()].is_some()
        {
            for i in 0..6 {
                if choices[i].is_none() {
                    weights[f.index()] += weights[i];
                    weights[i] = 0;
                }
            }
        }
        // Carry fractional point claims across equal schedules. A one-person
        // lab can eventually fund a minor field even if it never wins a tie.
        let weights = weights.map(|v| v as u16);
        let mut fractions = if weights == self.weights {
            self.fractions
        } else {
            [0; 6]
        };
        let mut shares = [0; 6];
        for i in 0..6 {
            let n = capacity * u64::from(weights[i]);
            shares[i] = n / 10000;
            fractions[i] += (n % 10000) as i32;
        }
        for _ in 0..capacity - shares.iter().sum::<u64>() {
            let i = (0..6)
                .filter(|&i| weights[i] > 0)
                .max_by_key(|&i| (fractions[i], std::cmp::Reverse(i)))
                .unwrap();
            shares[i] += 1;
            fractions[i] -= 10000;
        }
        let grants = FIELDS
            .iter()
            .filter_map(|f| {
                let i = f.index();
                let p = choices[i]?;
                let remaining = self
                    .progress
                    .get(&p.id)
                    .map_or_else(|| b.cost(p, d), |x| x.cost - x.paid);
                let n = remaining.min(shares[i]);
                (n > 0).then_some((p, n))
            })
            .collect();
        Schedule {
            weights,
            fractions,
            grants,
        }
    }
    pub(super) fn research(
        &mut self,
        c: &Validated,
        w: &State,
        pools: &mut [Pool],
        f: &mut FiscalDay,
    ) -> Result<()> {
        let b = c.technology().unwrap();
        let d = f.day;
        if self.week.last().is_some_and(|v| v.day >= d) {
            return Err("duplicate research day".into());
        }
        let frozen = self
            .assigned
            .take()
            .filter(|x| x.day == d)
            .ok_or("missing research day assignment")?;
        // Changes made after midnight are retained for the next assignment.
        let next_plan = std::mem::replace(&mut self.plan, frozen.plan);
        let next_queue = std::mem::replace(&mut self.queue, frozen.queue);
        let next_paused = std::mem::replace(&mut self.paused, frozen.paused);
        let mut labs = vec![];
        for l in &b.institutes {
            if !frozen.institutes.contains(&l.region) {
                continue;
            }
            if let Some((i, p)) = pools
                .iter()
                .enumerate()
                .find(|(_, p)| c.scenario().regions[p.index].id == l.region)
            {
                let available = p.sectors.map_or(p.jobs, |v| v[1].min(p.jobs));
                labs.push((i, available.min(u64::from(l.staff.min(l.capacity)))));
            }
        }
        let maximum = labs.iter().map(|v| v.1).sum::<u64>();
        let machines = pools
            .iter()
            .map(|p| {
                c.extensions().economy.as_ref().unwrap().sites[&c.scenario().regions[p.index].id]
                    .machines
            })
            .max()
            .unwrap_or(0);
        let cash = if f.unpaid > 0 { 0 } else { f.closing };
        let budget = self.plan.as_ref().map_or(0, |p| u64::from(p.budget));
        let capacity = maximum.min(cash).min(budget);
        let mut today = ResearchDay {
            day: d,
            capacity: maximum,
            spent: 0,
            allocated: BTreeMap::new(),
            completed: vec![],
            reason: None,
        };
        let schedule = self.schedule(b, d, machines, capacity);
        self.weights = schedule.weights;
        self.fractions = schedule.fractions;
        for (p, n) in schedule.grants {
            let x = self
                .progress
                .entry(p.id.clone())
                .or_insert_with(|| Progress {
                    started: d,
                    cost: b.cost(p, d),
                    paid: 0,
                    completed: None,
                    shared: None,
                });
            x.paid += n;
            today.spent += n;
            today.allocated.insert(p.id.clone(), n);
            if x.paid == x.cost {
                x.completed = Some(d);
                today.completed.push(p.id.clone());
            }
        }
        let slot = f.government.slot as usize;
        for agreement in rights(c, w, slot, d).filter(|a| a.joint) {
            let p = b.project(&agreement.project).unwrap();
            if p.requires.iter().all(|k| self.known(k, d))
                && self
                    .progress
                    .get(&p.id)
                    .is_none_or(|v| v.completed.is_none())
            {
                let x = self
                    .progress
                    .entry(p.id.clone())
                    .or_insert_with(|| Progress {
                        started: d,
                        cost: b.cost(p, d),
                        paid: 0,
                        completed: None,
                        shared: None,
                    });
                x.completed = Some(d);
                x.shared = Some(agreement.id.clone());
                today.completed.push(p.id.clone());
            }
        }
        if today.spent == 0 {
            today.reason = Some(
                if maximum == 0 {
                    "no active institute"
                } else if budget == 0 {
                    "budget paused"
                } else if cash == 0 {
                    "treasury"
                } else {
                    "no eligible project"
                }
                .to_string(),
            );
        }
        f.research = today.spent;
        f.closing -= today.spent;
        self.invested = add(self.invested, today.spent)?;
        let mut used = today.spent;
        for (i, n) in labs {
            let q = n.min(used);
            pools[i].jobs -= q;
            if let Some(v) = &mut pools[i].sectors {
                v[1] -= q;
            }
            pools[i].ledger.research_jobs = q;
            used -= q;
        }
        self.week.push(today);
        self.plan = next_plan;
        self.queue = next_queue;
        self.paused = next_paused;
        if self.week.len() > 7 {
            self.week.remove(0);
        }
        Ok(())
    }
    pub(super) fn line(
        &self,
        c: &Validated,
        w: &State,
        slot: usize,
        d: u32,
        l: &game_content::Line,
    ) -> (String, u32, Option<String>) {
        let Some(change) = self.lines.get(&l.id) else {
            return (l.recipe.clone(), l.batches, None);
        };
        if change.pilot || change.remaining > 0 || change.batches == 0 {
            return (
                l.recipe.clone(),
                0,
                Some(change.blocked.clone().unwrap_or_else(|| "tooling".into())),
            );
        }
        if !self.allowed(c, w, slot, d, &change.model) && change.continuation.is_none() {
            return (l.recipe.clone(), 0, Some("license expired".into()));
        }
        let m = &c.technology().unwrap().models[&change.model];
        (m.recipe.clone(), change.batches, None)
    }
    fn allowed(&self, c: &Validated, w: &State, slot: usize, d: u32, model: &str) -> bool {
        eligible(c.technology().unwrap(), model).is_none_or(|k| {
            self.known(k, d) || rights(c, w, slot, d).any(|a| !a.joint && a.project == k)
        })
    }
    pub(super) fn tooling(
        &mut self,
        c: &Validated,
        w: &State,
        pools: &mut [Pool],
        f: &mut FiscalDay,
    ) -> Result<()> {
        let b = c.technology().unwrap();
        let e = c.extensions().economy.as_ref().unwrap();
        let mut finished = vec![];
        for (id, change) in &self.lines {
            if change.remaining == 0 {
                continue;
            }
            let l = e.lines.iter().find(|l| l.id == *id).unwrap();
            let Some(pool) = pools
                .iter_mut()
                .find(|p| c.scenario().regions[p.index].id == l.region)
            else {
                continue;
            };
            let reason = if !self.allowed(c, w, f.government.slot as usize, f.day, &change.model) {
                Some("license expired".into())
            } else if f.unpaid > 0 || f.closing < b.tooling_cost {
                Some("tooling budget".into())
            } else {
                pool.tool(e, b.tooling_spares, id)?
            };
            if reason.is_none() {
                f.closing -= b.tooling_cost;
                f.engineering = add(f.engineering, b.tooling_cost)?;
            }
            finished.push((id.clone(), reason));
        }
        for (id, reason) in finished {
            let x = self.lines.get_mut(&id).unwrap();
            x.blocked = reason;
            if x.blocked.is_some() {
                continue;
            }
            x.remaining -= 1;
            if x.remaining == 0 && x.pilot {
                self.pilots
                    .entry(id.clone())
                    .or_default()
                    .insert(x.model.clone());
                self.lines.remove(&id);
            }
        }
        Ok(())
    }
}
fn rights<'a>(
    c: &'a Validated,
    w: &'a State,
    slot: usize,
    d: u32,
) -> impl Iterator<Item = &'a game_content::technology::Agreement> {
    let s = c.scenario();
    let t = w.technology.as_ref().unwrap();
    c.technology().unwrap().agreements.iter().filter(move |a| {
        let provider = country(c, &a.provider).0 as usize;
        let paid = a.fee == 0
            || c.extensions()
                .economy
                .as_ref()
                .unwrap()
                .payments
                .iter()
                .enumerate()
                .any(|(i, p)| p.id == a.id && w.accounts.as_ref().unwrap().outstanding[i] == 0);
        s.countries.get(slot) == Some(&a.recipient)
            && State::licensed(w.diplomacy.as_ref(), c, &a.id)
            && a.first_day <= d
            && d < a.until_day
            && paid
            && !t.governments[slot].left.contains(&a.id)
            && !t.governments[provider].left.contains(&a.id)
            && t.governments[provider].known(&a.project, d)
    })
}

impl Program {
    pub(super) fn confirm_lines(
        &mut self,
        c: &Validated,
        w: &State,
        pools: &[Pool],
        f: &FiscalDay,
    ) {
        for l in pools.iter().flat_map(|p| &p.ledger.lines) {
            if let Some(x) = self.lines.get_mut(&l.id)
                && x.remaining == 0
                && !x.pilot
            {
                x.blocked = l.constraint.clone();
                if l.batches > 0
                    && let Some(key) = eligible(c.technology().unwrap(), &x.model)
                    && let Some(a) = rights(c, w, f.government.slot as usize, f.day)
                        .find(|a| !a.joint && a.project == key && a.continue_production)
                {
                    x.continuation = Some(a.id.clone());
                }
            }
        }
    }
}
fn bump(t: &mut BTreeMap<String, u64>, k: &str, n: u64) -> Result<()> {
    if n != 0 {
        let x = t.entry(k.into()).or_default();
        *x = add(*x, n)?;
    }
    Ok(())
}
fn credit(w: &mut State, i: usize, k: &str, n: u64) -> Result<()> {
    bump(&mut w.regions[i].industry.other_stocks, k, n)
}
impl Technology {
    pub(super) fn new(c: &Validated) -> Option<Self> {
        let b = c.technology()?;
        let governments = c
            .scenario()
            .countries
            .iter()
            .map(|k| Program::new(b.starting_plans.get(k).map(|p| b.presets[p].clone())))
            .collect::<Vec<_>>();
        Some(Self {
            history: vec![BTreeMap::new(); governments.len()],
            notices: vec![vec![]; governments.len()],
            governments,
            shipments: vec![],
            made: BTreeMap::new(),
            lost: BTreeMap::new(),
        })
    }
    pub(super) fn record_production(&mut self, c: &Validated, pools: &[Pool]) -> Result<()> {
        for p in pools {
            for k in c.technology().unwrap().models.keys() {
                bump(&mut self.made, k, p.ledger.flows[k].produced)?;
            }
        }
        Ok(())
    }
    pub(super) fn reclaim(&mut self, key: &str, n: u64) -> Result<()> {
        let retired = self
            .lost
            .get_mut(key)
            .ok_or("unrecorded equipment return")?;
        *retired = retired
            .checked_sub(n)
            .ok_or("equipment return exceeds losses")?;
        Ok(())
    }
    pub(super) fn count_losses(&mut self, before: &BTreeMap<String, u64>, a: &Army) -> Result<()> {
        let after = Self::equipped(a)?;
        for (k, &q) in before {
            bump(
                &mut self.lost,
                k,
                q.checked_sub(after.get(k).copied().unwrap_or(0))
                    .ok_or("unexpected equipment creation")?,
            )?;
        }
        Ok(())
    }
    pub(super) fn equipped(a: &Army) -> Result<BTreeMap<String, u64>> {
        let mut totals = BTreeMap::new();
        for (k, n) in a.models() {
            bump(&mut totals, k, n)?;
        }
        Ok(totals)
    }
    pub(super) fn split(&mut self, slot: usize) {
        let mut child = Program::new(None);
        for (k, x) in &self.governments[slot].progress {
            if x.completed.is_some() {
                let mut inherited = x.clone();
                inherited.shared = Some("inheritance".into());
                inherited.paid = 0;
                child.progress.insert(k.clone(), inherited);
            }
        }
        self.governments.push(child);
        self.notices.push(vec![]);
    }
    pub(super) fn permissions(&mut self, c: &Validated, w: &State) {
        for (slot, p) in self.governments.iter_mut().enumerate() {
            let g = GovernmentId {
                slot: slot as u32,
                generation: w.governments[slot].generation,
            };
            p.lines.retain(|l, _| at_line(c, w, g, l));
            p.pilots.retain(|l, _| at_line(c, w, g, l));
        }
    }
    fn issue(
        &mut self,
        w: &mut State,
        c: &Validated,
        g: GovernmentId,
        order: &TechOrder,
    ) -> Decision {
        use Decision::*;
        let slot = g.slot as usize;
        let d = day(w.next_tick);
        let b = c.technology().unwrap();
        let p = &mut self.governments[slot];
        match order {
            TechOrder::Preset(k) => {
                let Some(policy) = b.presets.get(k) else {
                    return InvalidOrder;
                };
                p.plan = Some(policy.clone());
            }
            TechOrder::Plan(plan) => {
                if !plan.valid() {
                    return InvalidRatio;
                }
                p.plan = Some(plan.clone());
            }
            TechOrder::Queue(q) => {
                if !queue_valid(b, q) {
                    return InvalidOrder;
                }
                p.queue = q.clone();
            }
            TechOrder::Pause { project, paused } => {
                if b.project(project).is_none() {
                    return InvalidOrder;
                }
                if *paused {
                    p.paused.insert(project.clone());
                } else {
                    p.paused.remove(project);
                }
            }
            TechOrder::Leave(key) => {
                if !b.agreements.iter().any(|a| {
                    a.id == *key
                        && (country(c, &a.provider).0 == g.slot
                            || country(c, &a.recipient).0 == g.slot)
                }) {
                    return Unauthorized;
                }
                p.left.insert(key.clone());
            }
            TechOrder::Stop(line) => {
                if !at_line(c, w, g, line) {
                    return Unauthorized;
                }
                if p.lines.remove(line).is_none() {
                    return InvalidOrder;
                }
            }
            TechOrder::Pilot { line, model } | TechOrder::Produce { line, model, .. } => {
                if !at_line(c, w, g, line) {
                    return Unauthorized;
                }
                if !b.models.contains_key(model) {
                    return InvalidOrder;
                }
                if !p.allowed(c, w, slot, d, model) {
                    return Unauthorized;
                }
                if p.lines.get(line).is_some_and(|x| x.remaining > 0) {
                    return Busy;
                }
                let e = c.extensions().economy.as_ref().unwrap();
                let l = e.lines.iter().find(|l| l.id == *line).unwrap();
                if !b.models.values().any(|x| x.recipe == l.recipe) {
                    return InvalidOrder;
                }
                let certified = p.pilots.get(line).is_some_and(|v| v.contains(model));
                let (batches, pilot, remaining) = match order {
                    TechOrder::Produce { batches, .. } => {
                        if !certified || *batches == 0 || *batches > l.batches {
                            return InvalidOrder;
                        }
                        if let Some(active) = p.lines.get_mut(line)
                            && active.model == *model
                        {
                            active.batches = *batches;
                            return Applied;
                        }
                        (*batches, false, b.conversion_days)
                    }
                    _ => {
                        if certified || p.lines.contains_key(line) {
                            return InvalidOrder;
                        }
                        (0, true, b.pilot_days)
                    }
                };
                p.lines.insert(
                    line.clone(),
                    LineChange {
                        model: model.clone(),
                        batches,
                        pilot,
                        remaining,
                        blocked: None,
                        continuation: None,
                    },
                );
            }
            TechOrder::Equip {
                unit,
                origin,
                model,
                quantity,
            } => {
                let Some(a) = &w.army else {
                    return InvalidOrder;
                };
                let Ok(i) = c.extensions().units.binary_search_by(|u| u.id.cmp(unit)) else {
                    return InvalidOrder;
                };
                let id = UnitId(i as u32);
                let Some(src) = region(c, origin) else {
                    return UnknownRegion;
                };
                if w.restricted(i) || w.admin.owners[i] != Some(g) || w.regions[src].controller != g
                {
                    return Unauthorized;
                }
                if self.shipments.iter().any(|s| s.unit == id) {
                    return Busy;
                }
                if !a.accepts(c, id, model, *quantity) {
                    return InvalidOrder;
                }
                let (_, _, _, dest) = a.loadout(id).unwrap();
                if w.regions[dest.0 as usize].controller != g {
                    return Unauthorized;
                }
                let mut path = vec![RegionId(src as u32)];
                let start = w.next_tick + quantity.div_ceil(u64::from(b.delivery_capacity));
                let mut arrival = start;
                if path[0] != dest {
                    let Some(legs) = army::route(c, w, g, path[0], dest, b.delivery_kmh, start)
                    else {
                        return NoRoute;
                    };
                    for leg in legs {
                        path.push(leg.to);
                        arrival = leg.arrive;
                    }
                }
                let ready = arrival + u64::from(b.models[model].training_hours);
                if ready > u64::from(c.scenario().days) * 24 {
                    return TooLate;
                }
                let Some(q) = w.regions[src].industry.other_stocks.get_mut(model) else {
                    return InvalidOrder;
                };
                if *q < *quantity {
                    return InvalidOrder;
                }
                *q -= quantity;
                self.shipments.push(Consignment {
                    unit: id,
                    owner: g,
                    model: model.clone(),
                    quantity: *quantity,
                    path,
                    sent: w.next_tick,
                    arrival,
                    ready,
                });
            }
        }
        Applied
    }
    pub(super) fn deliveries(&mut self, c: &Validated, w: &mut State) -> Result<()> {
        self.permissions(c, w);
        let end = w.next_tick + 1;
        let mut pending = vec![];
        for mut s in self.shipments.drain(..) {
            if w.diplomacy.is_some() {
                s.owner.generation = w.governments[s.owner.slot as usize].generation;
            }
            let dest = *s.path.last().unwrap();
            let target = dest.0 as usize;
            let route_ok = s.path.iter().all(|r| w.passable(s.owner, *r));
            let restricted = w.restricted(s.unit.0 as usize);
            let a = w.army.as_mut().unwrap();
            let still_there = a.loadout(s.unit).unwrap().3 == dest;
            let notice = if restricted
                || w.admin.owners[s.unit.0 as usize] != Some(s.owner)
                || !still_there
                || w.regions[target].controller != s.owner
                || (!route_ok && end <= s.arrival)
                || !a.accepts(c, s.unit, &s.model, s.quantity)
            {
                let depot = if end <= s.arrival {
                    s.path[0].0 as usize
                } else {
                    target
                };
                credit(w, depot, &s.model, s.quantity)?;
                format!(
                    "{} interrupted, returned to {}",
                    s.model,
                    c.scenario().regions[depot].id
                )
            } else if end >= s.ready {
                let (old, n) = a.install(s.unit, s.model.clone(), s.quantity)?;
                credit(w, target, &old, n)?;
                format!("{} issued {}, returned {n} {old}", s.model, s.quantity)
            } else {
                pending.push(s);
                continue;
            };
            let log = &mut self.notices[s.owner.slot as usize];
            log.push(notice);
            if log.len() > 16 {
                log.remove(0);
            }
        }
        self.shipments = pending;
        Ok(())
    }
}
impl State {
    pub(super) fn assign_research(&mut self, c: &Validated) {
        let Some(t) = &mut self.technology else {
            return;
        };
        for (slot, p) in t.governments.iter_mut().enumerate() {
            let institutes = c
                .technology()
                .unwrap()
                .institutes
                .iter()
                .filter(|l| {
                    self.regions[region(c, &l.region).unwrap()].controller.slot as usize == slot
                })
                .map(|l| l.region.clone())
                .collect();
            p.assigned = Some(Assignment {
                day: day(self.next_tick),
                plan: p.plan.clone(),
                queue: p.queue.clone(),
                paused: p.paused.clone(),
                institutes,
            });
        }
    }
    pub(super) fn tech_conflict(&self, seat: SeatId, id: u64) -> bool {
        self.technology.as_ref().is_some_and(|t| {
            t.history
                .get(seat.0 as usize)
                .is_some_and(|h| h.contains_key(&id))
        })
    }
    pub(super) fn apply_technology(
        &mut self,
        c: &Validated,
        seat: SeatId,
        cmd: SetTechnology,
    ) -> Result<Receipt> {
        let s = seat.0 as usize;
        let mut receipt = Receipt {
            request: cmd.request,
            tick: self.next_tick,
            decision: Decision::Unauthorized,
        };
        let Some(actor) = self.seats.get(s) else {
            return Ok(receipt);
        };
        if cmd.request == 0 {
            receipt.decision = Decision::InvalidRequest;
            return Ok(receipt);
        }
        if self.diplomatic_conflict(seat, cmd.request)
            || self.joint_conflict(seat, cmd.request)
            || self.other_request(seat, cmd.request)
            || self.army_conflict(seat, cmd.request)
        {
            receipt.decision = Decision::Conflict;
            return Ok(receipt);
        }
        // License checks consult both governments' pre-command programs.
        let mut tech = self.technology.clone().ok_or("technology not enabled")?;
        receipt.decision = if !self.live(cmd.government) {
            Decision::StaleGovernment
        } else if actor.government != cmd.government || !self.admin.choices[s].is_empty() {
            Decision::Unauthorized
        } else {
            tech.issue(self, c, cmd.government, &cmd.order)
        };
        tech.history[s].insert(cmd.request, (cmd, receipt));
        self.technology = Some(tech);
        Ok(receipt)
    }
}
impl Engine {
    pub fn step_technology(&mut self, seat: SeatId, cmd: SetTechnology) -> Result<Receipt> {
        self.single(seat, Intent::Technology(cmd))
    }
    pub fn technology_view(&self, seat: SeatId) -> Result<Option<TechnologyView>> {
        let w = &self.state;
        let c = &self.content;
        let g = w
            .seats
            .get(seat.0 as usize)
            .ok_or("unknown seat")?
            .government;
        let Some(t) = &w.technology else {
            return Ok(None);
        };
        let slot = g.slot as usize;
        let b = c.technology().unwrap();
        let p = &t.governments[slot];
        let d = day(w.next_tick);
        let e = c.extensions().economy.as_ref().unwrap();
        let mut stock = BTreeMap::new();
        let mut machines = 0;
        for (i, r) in w
            .regions
            .iter()
            .enumerate()
            .filter(|(_, r)| r.controller == g)
        {
            let key = &c.scenario().regions[i].id;
            machines = machines.max(e.sites[key].machines);
            stock.insert(
                key.clone(),
                b.models
                    .keys()
                    .map(|k| (k.clone(), r.industry.quantity(e, k)))
                    .collect(),
            );
        }
        let capacity = b
            .institutes
            .iter()
            .filter(|l| stock.contains_key(&l.region))
            .map(|l| {
                let available = w.people.as_ref().map_or(e.sites[&l.region].jobs, |people| {
                    people.jobs(region(c, &l.region).expect("validated institute"), 1)
                });
                u64::from(l.capacity.min(l.staff)).min(available)
            })
            .sum::<u64>();
        let budget = p.plan.as_ref().map_or(0, |v| u64::from(v.budget));
        let estimate = p.schedule(b, d, machines, capacity.min(budget));
        let candidates = b
            .projects
            .iter()
            .map(|node| {
                let x = p.progress.get(&node.id);
                let cost = x.map_or_else(|| b.cost(node, d), |v| v.cost);
                let remaining = if p.known(&node.id, d) {
                    0
                } else {
                    cost - x.map_or(0, |v| v.paid)
                };
                let mut reason = p.block(node, d, machines);
                let allocation = estimate
                    .grants
                    .iter()
                    .find(|(n, _)| n.id == node.id)
                    .map(|(_, n)| *n);
                if reason.is_none() && allocation.is_none() {
                    reason = Some(if capacity == 0 {
                        "no active institute"
                    } else if budget == 0 {
                        "budget paused"
                    } else {
                        "not scheduled"
                    });
                }
                Candidate {
                    project: node.id.clone(),
                    field: node.field,
                    cost,
                    remaining,
                    estimate_days: allocation.map(|n| remaining.div_ceil(n)),
                    blocked: reason.map(str::to_owned),
                }
            })
            .collect();
        let licenses = rights(c, w, slot, d)
            .filter(|a| !a.joint)
            .map(|a| a.id.clone())
            .collect();
        let drafts = b
            .models
            .iter()
            .filter(|(k, m)| m.technology.is_some() && p.allowed(c, w, slot, d, k))
            .map(|(k, _)| k.clone())
            .collect();
        let issued = w.army.as_ref().map_or_else(Vec::new, |a| {
            c.extensions()
                .units
                .iter()
                .enumerate()
                .filter(|(i, _)| w.admin.owners[*i] == Some(g))
                .map(|(i, u)| {
                    let (key, quantity, _, _) = a.loadout(UnitId(i as u32)).unwrap();
                    let m = &b.models[key];
                    Issued {
                        unit: u.id.clone(),
                        model: key.into(),
                        quantity,
                        fire_bp: m.effective(10000, m.fire_bp),
                        defense_bp: m.effective(10000, m.defense_bp),
                    }
                })
                .collect()
        });
        Ok(Some(TechnologyView {
            government: g,
            program: p.clone(),
            candidates,
            licenses,
            drafts,
            issued,
            stock,
            shipments: t
                .shipments
                .iter()
                .filter(|s| s.owner == g)
                .cloned()
                .collect(),
            notices: t.notices[slot].clone(),
        }))
    }
}

impl State {
    pub(super) fn validate_technology(&self, c: &Validated) -> Result<()> {
        let Some(t) = &self.technology else {
            return if c.technology().is_none() {
                Ok(())
            } else {
                Err("missing technology state".into())
            };
        };
        let b = c.technology().ok_or("unexpected technology state")?;
        let end = (self.next_tick / 24) as u32;
        if t.governments.len() != self.governments.len()
            || t.notices.len() != self.governments.len()
            || t.history.len() != self.seats.len()
        {
            return Err("technology dimensions".into());
        }
        for (i, h) in t.history.iter().enumerate() {
            let seat = SeatId(i as u32);
            for (&id, (cmd, r)) in h {
                if id == 0
                    || id != cmd.request
                    || id != r.request
                    || r.tick >= self.next_tick
                    || self.other_request(seat, id)
                    || self.army_conflict(seat, id)
                {
                    return Err("invalid research command history".into());
                }
            }
        }
        for (slot, p) in t.governments.iter().enumerate() {
            let g = GovernmentId {
                slot: slot as u32,
                generation: self.governments[slot].generation,
            };
            let authorized = |line: &str, model: &str, pilot: bool, days: u32| {
                t.history.iter().flat_map(|h| h.values()).any(|(cmd, r)| {
                    if cmd.government.slot != g.slot
                        || cmd.government.generation > g.generation
                        || r.decision != Decision::Applied
                        || r.tick / 24 + u64::from(days) > u64::from(end)
                    {
                        return false;
                    }
                    match &cmd.order {
                        TechOrder::Pilot { line: l, model: m } => pilot && l == line && m == model,
                        TechOrder::Produce {
                            line: l, model: m, ..
                        } => !pilot && l == line && m == model,
                        _ => false,
                    }
                })
            };
            if !matches!(
                p.weights.iter().map(|&x| u32::from(x)).sum::<u32>(),
                0 | 10000
            ) || p.fractions.iter().any(|&x| x.unsigned_abs() > 60000)
                || p.fractions.iter().sum::<i32>() != 0
                || p.assigned.is_some() == self.next_tick.is_multiple_of(24)
                || p.assigned.as_ref().is_some_and(|v| {
                    v.day != day(self.next_tick)
                        || v.plan.as_ref().is_some_and(|p| !p.valid())
                        || !queue_valid(b, &v.queue)
                        || v.paused.iter().any(|k| b.project(k).is_none())
                        || v.institutes
                            .iter()
                            .any(|k| !b.institutes.iter().any(|l| l.region == *k))
                })
                || p.plan.as_ref().is_some_and(|v| !v.valid())
                || !queue_valid(b, &p.queue)
                || p.paused.iter().any(|k| b.project(k).is_none())
                || p.left
                    .iter()
                    .any(|k| !b.agreements.iter().any(|a| a.id == *k))
                || p.week.len() > 7
                || p.week.last().is_some_and(|v| v.day != end)
                || p.week
                    .windows(2)
                    .any(|v| v[0].day.checked_add(1) != Some(v[1].day))
            {
                return Err("invalid research plan or reporting window".into());
            }
            let mut invested = 0;
            for (k, x) in &p.progress {
                let node = b.project(k).ok_or("unknown saved project")?;
                if x.started == 0
                    || x.started > end
                    || x.cost != b.cost(node, x.started)
                    || x.paid > x.cost
                    || x.completed.is_some_and(|d| d > end || d < x.started)
                    || x.completed.is_some() != (x.cost == x.paid || x.shared.is_some())
                    || x.shared.as_ref().is_some_and(|v| {
                        if v == "inheritance" {
                            slot < c.scenario().countries.len() || x.paid != 0
                        } else {
                            !b.agreements.iter().any(|a| {
                                a.id == *v
                                    && a.joint
                                    && a.project == *k
                                    && country(c, &a.recipient).0 as usize == slot
                                    && x.completed
                                        .is_some_and(|d| a.first_day <= d && d < a.until_day)
                            })
                        }
                    })
                    || node.requires.iter().any(|pre| !p.known(pre, x.started))
                {
                    return Err(format!("invalid progress {k}"));
                }
                invested = add(invested, x.paid)?;
            }
            if invested != p.invested {
                return Err("research expenditure imbalance".into());
            }
            for r in &p.week {
                if r.day == 0
                    || r.spent > r.capacity
                    || r.allocated.values().map(|&x| u128::from(x)).sum::<u128>()
                        != u128::from(r.spent)
                    || r.allocated.iter().any(|(k, &n)| {
                        p.progress
                            .get(k)
                            .is_none_or(|x| x.started > r.day || x.paid < n)
                    })
                    || r.completed
                        .iter()
                        .any(|k| p.progress.get(k).and_then(|v| v.completed) != Some(r.day))
                {
                    return Err("invalid research report".into());
                }
            }
            let accounts = self.accounts.as_ref().unwrap();
            if let Some(ledger) = accounts.fiscal[slot].last.as_ref() {
                let charged = accounts
                    .sites
                    .iter()
                    .filter_map(|s| s.last.as_ref())
                    .filter(|s| s.government.slot == g.slot)
                    .map(|s| u128::from(s.research_jobs))
                    .sum::<u128>();
                if p.week.last().is_none_or(|r| r.spent != ledger.research)
                    || charged != u128::from(ledger.research)
                {
                    return Err("research charge mismatch".into());
                }
            }
            for (id, models) in &p.pilots {
                if !at_line(c, self, g, id)
                    || models.iter().any(|k| {
                        !b.models.contains_key(k) || !authorized(id, k, true, b.pilot_days)
                    })
                {
                    return Err("invalid pilot site".into());
                }
            }
            for (id, x) in &p.lines {
                let l = c
                    .extensions()
                    .economy
                    .as_ref()
                    .unwrap()
                    .lines
                    .iter()
                    .find(|l| l.id == *id)
                    .ok_or("unknown converted line")?;
                if !at_line(c, self, g, id)
                    || !b.models.contains_key(&x.model)
                    || !authorized(
                        id,
                        &x.model,
                        x.pilot,
                        if x.pilot {
                            b.pilot_days
                        } else {
                            b.conversion_days
                        }
                        .saturating_sub(x.remaining),
                    )
                    || (x.pilot
                        && (x.batches != 0 || x.remaining == 0 || x.remaining > b.pilot_days))
                    || (!x.pilot
                        && (x.batches == 0
                            || x.batches > l.batches
                            || x.remaining > b.conversion_days
                            || p.pilots.get(id).is_none_or(|set| !set.contains(&x.model))))
                    || x.continuation.as_ref().is_some_and(|k| {
                        !b.agreements.iter().any(|a| {
                            a.id == *k
                                && !a.joint
                                && a.continue_production
                                && country(c, &a.recipient).0 as usize == slot
                                && Some(a.project.as_str()) == eligible(b, &x.model)
                        })
                    })
                {
                    return Err("invalid line conversion".into());
                }
            }
        }
        let mut balance = BTreeMap::<&str, i128>::new();
        for k in b.models.keys() {
            balance.insert(k, 0);
        }
        for cell in &c.scenario().cells {
            if let Some(total) = balance.get_mut(cell.resource.as_str()) {
                *total += i128::from(cell.opening);
            }
        }
        for u in &c.extensions().units {
            *balance.get_mut(b.issue[&u.id].as_str()).unwrap() += i128::from(u.equipment);
        }
        // External grants and withdrawals are distinct from factory production.
        if let Some(rules) = &self.rules {
            for effect in rules.effects_since(0) {
                if let game_content::RuleEffect::Resource {
                    resource, delta, ..
                } = effect
                    && let Some(total) = balance.get_mut(resource.as_str())
                {
                    *total += i128::from(*delta);
                }
            }
        }
        for (k, &n) in &t.made {
            *balance
                .get_mut(k.as_str())
                .ok_or("unknown manufactured model")? += i128::from(n);
        }
        for (k, &n) in &t.lost {
            *balance
                .get_mut(k.as_str())
                .ok_or("unknown equipment loss")? -= i128::from(n);
        }
        if let Some(a) = &self.army {
            for (k, n) in a.models() {
                *balance.get_mut(k).ok_or("unknown issued model")? -= i128::from(n);
            }
        }
        for r in &self.regions {
            for (k, &q) in &r.industry.other_stocks {
                if let Some(total) = balance.get_mut(k.as_str()) {
                    *total -= i128::from(q);
                }
            }
        }
        if let Some(j) = &self.joint {
            j.equipment_balance(c, &mut balance)?;
        }
        for (i, contract) in c.scenario().contracts.iter().enumerate() {
            if let Some(n) = balance.get_mut(contract.resource.as_str())
                && c.extensions()
                    .freight
                    .as_ref()
                    .is_some_and(|net| net.terms.contains_key(&contract.id))
            {
                *n -= i128::from(self.admin.holdings[i].in_transit)
                    + i128::from(self.transport.as_ref().unwrap().lost(i));
            }
        }
        let mut busy = BTreeSet::new();
        for s in &t.shipments {
            let model = b.models.get(&s.model).ok_or("unknown delivery")?;
            let a = self.army.as_ref().ok_or("delivery without army")?;
            let (_, _, _, pos) = a.loadout(s.unit).ok_or("missing delivery recipient")?;
            if !busy.insert(s.unit.0)
                || s.quantity == 0
                || s.quantity > 1_000_000
                || s.sent >= self.next_tick
                || s.arrival <= s.sent
                || s.ready <= self.next_tick
                || s.ready > u64::from(c.scenario().days) * 24
                || s.arrival.checked_add(u64::from(model.training_hours)) != Some(s.ready)
                || self.admin.owners[s.unit.0 as usize] != Some(s.owner)
                || s.path.last() != Some(&pos)
                || s.path.iter().any(|p| p.0 as usize >= self.regions.len())
                || !a.accepts(c, s.unit, &s.model, s.quantity)
            {
                return Err("invalid equipment delivery".into());
            }
            let mut arrival = s.sent + s.quantity.div_ceil(u64::from(b.delivery_capacity));
            let mut visited = BTreeSet::new();
            for leg in s.path.windows(2) {
                if !visited.insert(leg[0].0) {
                    return Err("equipment delivery loop".into());
                }
                let duration = army::edges(c, leg[0])
                    .into_iter()
                    .filter(|(dest, _, _)| *dest == leg[1])
                    .map(|(_, km, bp)| {
                        (u64::from(km) * 10000).div_ceil(u64::from(b.delivery_kmh) * u64::from(bp))
                    })
                    .min()
                    .ok_or("disconnected equipment delivery")?;
                arrival = add(arrival, duration)?;
            }
            let unit = &c.extensions().units[s.unit.0 as usize].id;
            let origin = &c.scenario().regions[s.path[0].0 as usize].id;
            if visited.contains(&pos.0)||arrival!=s.arrival||
                !t.history.iter().flat_map(|h|h.values()).any(|(cmd,r)|{
                    r.tick==s.sent&&r.decision==Decision::Applied&&cmd.government==s.owner&&
                    matches!(&cmd.order,TechOrder::Equip{unit:u,origin:o,model:m,quantity:q} if u==unit&&o==origin&&m==&s.model&&*q==s.quantity)
                }){return Err("equipment route or receipt mismatch".into());}
            *balance.get_mut(s.model.as_str()).unwrap() -= i128::from(s.quantity);
        }
        if balance.values().any(|&diff| diff != 0) {
            return Err("equipment models do not balance".into());
        }
        Ok(())
    }
}
