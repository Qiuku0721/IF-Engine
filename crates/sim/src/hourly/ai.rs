//! W05. A seat delegates capabilities, never ownership or treaty signatures.
//! Only the host dispatches intents. The planner receives no world reference.
use super::*;
use crate::Execution;
use game_content::technology::ResearchPlan;

mod check;
mod planning;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Task {
    Army(ArmyOrder),
    Joint(JointOrder),
}

impl Task {
    fn unit(&self) -> Option<UnitId> {
        match self {
            Self::Army(
                ArmyOrder::Post {
                    force: Force::Unit(u),
                    ..
                }
                | ArmyOrder::March {
                    force: Force::Unit(u),
                    ..
                }
                | ArmyOrder::Attack {
                    force: Force::Unit(u),
                    ..
                }
                | ArmyOrder::Withdraw(u)
                | ArmyOrder::Stop(u),
            ) => Some(*u),
            _ => None,
        }
    }
    fn passenger(&self) -> Option<&str> {
        match self {
            Self::Joint(JointOrder::Launch {
                mission: Mission::Landing { unit, .. },
                ..
            }) => Some(unit),
            _ => None,
        }
    }
    fn land_unit(&self, c: &Validated) -> Option<UnitId> {
        self.unit().or_else(|| {
            let key = self.passenger()?;
            c.extensions()
                .units
                .iter()
                .position(|u| u.id == key)
                .map(|i| UnitId(i as u32))
        })
    }
    fn owned(&self, w: &State, c: &Validated, g: GovernmentId) -> bool {
        if self
            .land_unit(c)
            .is_some_and(|u| w.admin.owners[u.0 as usize] != Some(g))
        {
            return false;
        }
        match self {
            Self::Joint(JointOrder::Launch { units, .. }) => w
                .joint
                .as_ref()
                .is_some_and(|j| units.iter().all(|key| j.own_group(g, key))),
            _ => true,
        }
    }
    fn valid(&self, c: &Validated) -> bool {
        match self {
            Self::Army(order) => {
                c.army().is_some()
                    && self
                        .unit()
                        .is_some_and(|u| (u.0 as usize) < c.extensions().units.len())
                    && match order {
                        ArmyOrder::Attack { to, .. } | ArmyOrder::March { to, .. } => {
                            (to.0 as usize) < c.scenario().regions.len()
                        }
                        _ => true,
                    }
            }
            Self::Joint(JointOrder::Launch { units, .. }) => {
                c.joint().is_some()
                    && !units.is_empty()
                    && (self.passenger().is_none() || self.land_unit(c).is_some())
            }
            _ => false,
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mandate {
    /// Exclusive simulation tick. None lasts until revoked or the government changes.
    pub until: Option<u64>,
    pub reserve: u64,
    pub production_limit: Option<u64>,
    /// Stop discretionary production once own warehouses reach this quantity.
    pub production_target: Option<(String, u64)>,
    pub stock_target: Option<u64>,
    pub repair_max_bp: u16,
    pub research_limit: Option<u32>,
    /// Exactly one attempt, at this tick or at activation if omitted.
    pub task: Option<Task>,
    pub task_tick: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ControlOrder {
    National(Mandate),
    Delegate(Mandate),
    Manual,
}
impl ControlOrder {
    fn mandate(&self) -> Option<&Mandate> {
        match self {
            Self::National(m) | Self::Delegate(m) => Some(m),
            Self::Manual => None,
        }
    }
    fn valid(&self, c: &Validated, at: u64) -> bool {
        let end = u64::from(c.scenario().days) * 24;
        if at >= end {
            return false;
        }
        let Some(m) = self.mandate() else { return true };
        let until = m.until.unwrap_or(end);
        until <= end
            && at < until
            && m.repair_max_bp <= 10000
            && (m.repair_max_bp == 0 || m.stock_target.is_some())
            && (m.production_limit.is_none() || c.extensions().economy.is_some())
            && m.production_target.as_ref().is_none_or(|(key, _)| {
                m.production_limit.is_some() && c.scenario().resources.contains(key)
            })
            && m.research_limit
                .is_none_or(|n| n <= 1_000_000 && c.technology().is_some())
            && m.task.as_ref().is_none_or(|t| t.valid(c))
            && m.task_tick
                .is_none_or(|t| m.task.is_some() && (at..until).contains(&t))
            && (matches!(self, Self::National(_))
                || m.production_limit.is_some()
                || m.stock_target.is_some()
                || m.research_limit.is_some()
                || m.task.is_some())
    }
}

macro_rules! record {
    ($name:ident { $($key:ident:$ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $key:$ty),* }
    }
}
record!(SetControl {
    request: u64,
    government: GovernmentId,
    order: ControlOrder
});
record!(Goal {
    region: RegionId,
    score: u64
});
record!(Weekly{
    tick:u64, diplomacy:Option<Advice>, construction:Option<RegionId>
});
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Advice {
    Review(u64),
    SeekCeasefire(GovernmentId),
    DiscussTrade(GovernmentId),
}
record!(Plan{
    tick:u64, goal:Option<Goal>, retained:bool, crisis:bool,
    obligations:u64, domestic:u64, free:u64, production_gap:Option<u64>,
    budget:Option<Policy>, repairs:Vec<(RegionId,u16)>, research:Option<ResearchPlan>,
    weekly:Option<Weekly>,
});
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Domain {
    Budget,
    Region(RegionId),
    Research,
    Task,
}
record!(Action {
    domain: Domain,
    receipt: Receipt
});
record!(AiView{
    government:GovernmentId, tick:u64, active:Option<SetControl>, pending:Option<SetControl>,
    plan:Option<Plan>, manual:Vec<Domain>, recent:Vec<Action>,
});
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Desk {
    pub(super) history: BTreeMap<u64, (SetControl, Receipt)>,
    active: Option<u64>,
    pending: Option<u64>,
    plan: Option<Plan>,
    manual: Vec<Domain>,
    recent: Vec<Action>,
}
impl Desk {
    fn clear(&mut self, erase_log: bool) {
        self.active = None;
        self.pending = None;
        self.plan = None;
        self.manual.clear();
        if erase_log {
            self.recent.clear();
        }
    }
    fn next(&self) -> Option<&SetControl> {
        let id = self.pending.or(self.active)?;
        let (cmd, _) = self.history.get(&id)?;
        cmd.order.mandate().map(|_| cmd)
    }
    fn task_tick(&self) -> Option<u64> {
        let cmd = self.next()?;
        let m = cmd.order.mandate()?;
        m.task.as_ref()?;
        Some(m.task_tick.unwrap_or(self.history[&cmd.request].1.tick + 1))
    }
}

impl State {
    pub(super) fn control_conflict(&self, s: SeatId, id: u64) -> bool {
        self.controllers
            .as_ref()
            .and_then(|v| v.get(s.0 as usize))
            .is_some_and(|d| d.history.contains_key(&id))
    }
    fn control_collision(&self, s: SeatId, id: u64) -> bool {
        self.civil_request(s, id)
            || self.army_conflict(s, id)
            || self.tech_conflict(s, id)
            || self.joint_conflict(s, id)
            || self.diplomatic_conflict(s, id)
    }
    pub(super) fn apply_control(
        &mut self,
        c: &Validated,
        s: SeatId,
        cmd: SetControl,
    ) -> Result<Receipt> {
        use Decision::*;
        let i = s.0 as usize;
        let reply = |decision| Receipt {
            request: cmd.request,
            tick: self.next_tick,
            decision,
        };
        let Some(actor) = self.seats.get(i) else {
            return Ok(reply(Unauthorized));
        };
        if cmd.request == 0 {
            return Ok(reply(InvalidRequest));
        }
        if self.control_collision(s, cmd.request) {
            return Ok(reply(Conflict));
        }
        let decision = if !self.live(cmd.government) {
            StaleGovernment
        } else if actor.government != cmd.government || !self.admin.choices[i].is_empty() {
            Unauthorized
        } else if self.next_tick + 1 >= u64::from(c.scenario().days) * 24 {
            TooLate
        } else if !cmd.order.valid(c, self.next_tick + 1) {
            InvalidOrder
        } else if cmd
            .order
            .mandate()
            .and_then(|m| m.task.as_ref())
            .is_some_and(|task| !task.owned(self, c, cmd.government))
        {
            Unauthorized
        } else {
            Applied
        };
        let result = reply(decision);
        let desks = self
            .controllers
            .get_or_insert_with(|| vec![Desk::default(); self.seats.len()]);
        let desk = &mut desks[i];
        if decision == Applied {
            desk.pending = Some(cmd.request);
            desk.plan = None;
            desk.manual.clear();
        }
        desk.history.insert(cmd.request, (cmd, result));
        Ok(result)
    }
    pub(super) fn control_boundary(&mut self) {
        let Some(mut list) = self.controllers.take() else {
            return;
        };
        for (i, d) in list.iter_mut().enumerate() {
            if let Some(id) = d.pending.take() {
                d.active = Some(id);
            }
            let government = self.seats[i].government;
            if !self.admin.choices[i].is_empty()
                || d.active
                    .is_some_and(|id| d.history[&id].0.government != government)
                || d.recent
                    .first()
                    .is_some_and(|a| !self.action_valid(i, a, government))
            {
                d.clear(true)
            } else if d.active.is_some_and(|id| {
                d.history[&id]
                    .0
                    .order
                    .mandate()
                    .is_none_or(|m| m.until.is_some_and(|t| t <= self.next_tick))
            }) {
                d.clear(false)
            }
        }
        self.controllers = Some(list);
    }
    fn scheduled_task(&self, s: SeatId) -> Option<&Task> {
        let d = self.controllers.as_ref()?.get(s.0 as usize)?;
        if d.task_tick()? < self.next_tick {
            return None;
        }
        d.next()?.order.mandate()?.task.as_ref()
    }
    pub(super) fn army_override(&self, c: &Validated, s: SeatId, cmd: &SetArmy) -> bool {
        let Some(unit) = self.scheduled_task(s).and_then(|task| task.land_unit(c)) else {
            return false;
        };
        match &cmd.order {
            ArmyOrder::Attack { force, .. }
            | ArmyOrder::March { force, .. }
            | ArmyOrder::Post { force, .. } => self.army.as_ref().is_some_and(|a| {
                a.members(self, c.army().unwrap(), cmd.government, force)
                    .contains(&unit)
            }),
            ArmyOrder::Withdraw(u)
            | ArmyOrder::Stop(u)
            | ArmyOrder::Assign { unit: u, .. }
            | ArmyOrder::Reform { unit: u, .. } => *u == unit,
            ArmyOrder::Transfer { from, to, .. } => *from == unit || *to == unit,
        }
    }
    pub(super) fn joint_override(&self, c: &Validated, s: SeatId, order: &JointOrder) -> bool {
        let Some(task) = self.scheduled_task(s) else {
            return false;
        };
        let planned: &[String] = match task {
            Task::Joint(JointOrder::Launch { units, .. }) => units,
            _ => &[],
        };
        match order {
            JointOrder::Launch { units, mission, .. } => {
                units.iter().any(|u| planned.contains(u))
                    || matches!(mission,Mission::Landing{unit,..} if task.land_unit(c).is_some_and(|u|c.extensions().units[u.0 as usize].id==*unit))
            }
            JointOrder::Recall(id) => self
                .joint
                .as_ref()
                .is_some_and(|j| j.recall_overlaps(*id, planned)),
            JointOrder::Refit { unit, .. } => planned.contains(unit),
        }
    }
    pub(super) fn manual_override(&mut self, s: SeatId, result: Receipt, domain: Domain) {
        if result.tick == self.next_tick
            && result.decision == Decision::Applied
            && let Some(d) = self
                .controllers
                .as_mut()
                .and_then(|v| v.get_mut(s.0 as usize))
            && d.active.is_some()
            && !d.manual.contains(&domain)
        {
            d.manual.push(domain);
        }
    }
    pub(super) fn planning_seats(&self, c: &Validated) -> Vec<SeatId> {
        let Some(list) = &self.controllers else {
            return vec![];
        };
        let tick = self.next_tick + 1;
        if tick >= u64::from(c.scenario().days) * 24 {
            return vec![];
        }
        list.iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let cmd = d.next()?;
                if cmd.order.mandate()?.until.is_some_and(|t| t <= tick) {
                    return None;
                }
                let reassess = d.plan.as_ref().is_none_or(|p| {
                    p.goal.as_ref().is_some_and(|g| {
                        self.regions[g.region.0 as usize].controller != cmd.government
                    }) || (!p.crisis
                        && (self
                            .admin
                            .warnings(c, self.governments[cmd.government.slot as usize].country)
                            .next()
                            .is_some()
                            || self
                                .diplomacy
                                .as_ref()
                                .and_then(|d| d.current())
                                .is_some_and(|war| {
                                    war.status == diplomacy::WarStatus::War
                                        && war.side(cmd.government.slot).is_some()
                                })))
                });
                (tick.is_multiple_of(24) || reassess).then_some(SeatId(i as u32))
            })
            .collect()
    }
}

impl Engine {
    pub fn step_control(&mut self, seat: SeatId, cmd: SetControl) -> Result<Receipt> {
        self.single(seat, Intent::Control(cmd))
    }
    /// Only this seat's current government may review its control changes.
    pub fn control_receipts(&self, seat: SeatId) -> Result<Vec<(ControlOrder, Receipt)>> {
        let i = seat.0 as usize;
        let government = self.state.seats.get(i).ok_or("unknown seat")?.government;
        Ok(self
            .state
            .controllers
            .as_ref()
            .and_then(|ds| ds.get(i))
            .into_iter()
            .flat_map(|d| d.history.values().rev())
            .filter(|(cmd, _)| cmd.government == government)
            .take(32)
            .map(|(cmd, r)| (cmd.order.clone(), *r))
            .collect())
    }
    pub fn ai_view(&self, seat: SeatId) -> Result<AiView> {
        let i = seat.0 as usize;
        let government = self.state.seats.get(i).ok_or("unknown seat")?.government;
        let empty = Desk::default();
        let d = self.state.controllers.as_ref().map_or(&empty, |v| &v[i]);
        let command = |id| d.history[&id].0.clone();
        Ok(AiView {
            government,
            tick: self.state.next_tick,
            active: d.active.map(command),
            pending: d.pending.map(command),
            plan: d.plan.clone(),
            manual: d.manual.clone(),
            recent: d.recent.clone(),
        })
    }
}

fn proposal(d: &DiplomacyView) -> Option<u64> {
    proposals(d).next()
}
fn proposals(d: &DiplomacyView) -> impl Iterator<Item = u64> + '_ {
    d.treaties
        .iter()
        .filter(|t| {
            t.status == diplomacy::Status::Proposed
                && t.terms.party(d.government.slot)
                && !t.signatures.iter().any(|s| s.government == d.government)
        })
        .map(|t| t.revision)
}
impl State {
    pub(super) fn execute_plans(&mut self, c: &Validated) -> Result<()> {
        let Some(list) = &self.controllers else {
            return Ok(());
        };
        let tick = self.next_tick;
        // Freeze all intents before the first seat spends anything. Manual orders
        // already accepted this hour take precedence over the matching delegation.
        let jobs = list
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                if d.pending.is_some() {
                    return None;
                }
                let cmd = d.next()?;
                let plan = d.plan.as_ref().filter(|p| p.tick == tick);
                let task = if d.task_tick() == Some(tick) {
                    cmd.order.mandate()?.task.clone()
                } else {
                    None
                };
                (plan.is_some() || task.is_some()).then(|| {
                    (
                        SeatId(i as u32),
                        cmd.government,
                        d.manual.clone(),
                        plan.cloned(),
                        task,
                    )
                })
            })
            .collect::<Vec<_>>();
        for (seat, government, manual, plan, task) in jobs {
            let mut actions = vec![];
            if let Some(p) = plan {
                if let Some(policy) = p.budget
                    && !manual.contains(&Domain::Budget)
                {
                    let request = self.next_request(seat)?;
                    let receipt = self.apply_budget(
                        seat,
                        SetBudget {
                            request,
                            government,
                            policy,
                        },
                    )?;
                    actions.push(Action {
                        domain: Domain::Budget,
                        receipt,
                    });
                }
                for (region, value_bp) in p.repairs {
                    let domain = Domain::Region(region);
                    if manual.contains(&domain) {
                        continue;
                    }
                    let request = self.next_request(seat)?;
                    let receipt = self.apply(
                        seat,
                        SetRepair {
                            request,
                            government,
                            region,
                            value_bp,
                        },
                    );
                    actions.push(Action { domain, receipt });
                }
                if let Some(research) = p.research
                    && !manual.contains(&Domain::Research)
                {
                    let request = self.next_request(seat)?;
                    let receipt = self.apply_technology(
                        c,
                        seat,
                        SetTechnology {
                            request,
                            government,
                            order: TechOrder::Plan(research),
                        },
                    )?;
                    actions.push(Action {
                        domain: Domain::Research,
                        receipt,
                    });
                }
            }
            if let Some(task) = task
                && !manual.contains(&Domain::Task)
            {
                let request = self.next_request(seat)?;
                let receipt = match task {
                    Task::Army(order) => self.apply_army(
                        c,
                        seat,
                        SetArmy {
                            request,
                            government,
                            order,
                        },
                    )?,
                    Task::Joint(order) => self.apply_joint(
                        c,
                        seat,
                        SetJoint {
                            request,
                            government,
                            order,
                        },
                    )?,
                };
                actions.push(Action {
                    domain: Domain::Task,
                    receipt,
                });
            }
            let recent = &mut self.controllers.as_mut().unwrap()[seat.0 as usize].recent;
            recent.extend(actions);
            recent.drain(..recent.len().saturating_sub(32));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum AutoStop {
    Limit,
    Finished,
    ChooseSide,
    Event(u64),
    Treaty(u64),
}
impl Engine {
    /// Stop at the first decision visible to this seat. Never select a side,
    /// answer an event or sign on behalf of the player.
    pub fn auto_advance(
        &mut self,
        seat: SeatId,
        hours: u64,
        execution: Execution,
    ) -> Result<AutoStop> {
        let until = self.state.next_tick.saturating_add(hours);
        loop {
            let stop = self.auto_stop(seat)?;
            if stop != AutoStop::Limit || self.state.next_tick >= until {
                return Ok(stop);
            }
            self.step_with(&[], None, execution)?;
        }
    }
    pub fn auto_stop(&self, seat: SeatId) -> Result<AutoStop> {
        Ok(self
            .decisions(seat)?
            .first()
            .copied()
            .unwrap_or(AutoStop::Limit))
    }
    /// A room must account for simultaneous decisions, including multiple
    /// proposals visible to the same seat at one frozen hour.
    pub fn decisions(&self, seat: SeatId) -> Result<Vec<AutoStop>> {
        let i = seat.0 as usize;
        let g = self.state.seats.get(i).ok_or("unknown seat")?.government;
        if !self.state.admin.choices[i].is_empty() {
            return Ok(vec![AutoStop::ChooseSide]);
        }
        let mut waiting = vec![];
        if let Some(events) = self.state.rule_view(&self.content, g) {
            waiting.extend(
                events
                    .pending
                    .iter()
                    .filter(|e| !e.options.is_empty())
                    .map(|e| AutoStop::Event(e.instance)),
            );
        }
        if let Some(d) = self.diplomacy_view(seat)? {
            waiting.extend(proposals(&d).map(AutoStop::Treaty));
        }
        if self.state.next_tick >= u64::from(self.content.scenario().days) * 24 {
            waiting.push(AutoStop::Finished);
        }
        Ok(waiting)
    }
}
