//! G01 hourly simulation. The host supplies commands, never wall-clock time.
pub mod ai;
pub mod campaign;
mod pledge;
pub mod relief;
pub use ai::{AiView, AutoStop, ControlOrder, Mandate, SetControl, Task};
pub mod diplomacy;
use diplomacy::Diplomacy;
pub use diplomacy::{DiplomacyView, DiplomaticOrder, SetDiplomacy};
mod joint;
use joint::Joint;
pub use joint::{
    Element, Group, JointOrder, JointView, Mission, Operation, Report, SetJoint, Stage, Track,
};
mod technology;
use technology::Technology;
pub use technology::{
    Candidate, Consignment, Issued, LineChange, Program, Progress, ResearchDay, SetTechnology,
    TechOrder, TechnologyView,
};
/// All manual inputs share one acceptance order and one request namespace per seat.
/// The transport supplies the seat separately, never from the command payload.
macro_rules! intents {
    ($($variant:ident($command:ty)),*) => {
        #[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
        #[serde(rename_all = "snake_case")]
        pub enum Intent { $($variant($command)),* }
        impl Intent {
            pub fn request(&self) -> u64 {
                match self { $(Self::$variant(c) => c.request),* }
            }
            pub fn government(&self) -> GovernmentId {
                match self { $(Self::$variant(c) => c.government),* }
            }
        }
    }
}
intents!(
    Repair(SetRepair),
    Budget(SetBudget),
    People(SetPeople),
    Engineering(SetEngineering),
    Event(ChooseEvent),
    Army(SetArmy),
    Technology(SetTechnology),
    Joint(SetJoint),
    Diplomacy(SetDiplomacy),
    Control(SetControl)
);
mod army;
use army::Army;
pub use army::{
    ArmyOrder, ArmyView, BattleView, CommandView, Engagement, Force, FormationView, Front,
    GarrisonView, Leg, Losses, March, Movement, Occupation, Posture, SetArmy, Site, UnitReport,
};
mod rules;
use rules::Rules;
pub use rules::{
    ChooseEvent, ConditionValue, EventOptionView, ProductionSource, RuleDiagnostic, RuleEventView,
    RuleRecord, RuleSource, RuleView,
};
mod engineering;
use engineering::Works;
pub use engineering::{
    EngineeringAudit, EngineeringOrder, EngineeringView, FacilityView, ProductionLineView,
    ProjectId, ProjectStage, ProjectView, RefitPreview, SetEngineering,
};
mod population;
use population::People;
pub use population::{
    NeedView, PeopleOrder, PopulationAudit, PopulationChange, PopulationView, SetPeople,
};
mod economy;
mod reconciliation;
use economy::Accounts;
pub use economy::{FiscalDay, LineDay, Policy, RuleOutput, SetBudget, SiteDay, StockFlow};
mod freight;
use freight::Transport;
pub use freight::{CargoView, OrderView, Ruling};
mod government;
mod save;
mod triggers;
use crate::{add, production};
use game_content::{Result, Validated};
use government::Administration;
pub use government::{
    AppointmentView, Audit, GovernmentView, Holding, NationalSupportView, PoliticalSupportView,
    SupportRecord, UnitView,
};
pub use save::SaveInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use triggers::EventRecord;

macro_rules! id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub struct $name(pub u32);
    };
}
id!(CountryId);
id!(RegionId);
id!(PartyId);
id!(UnitId);
id!(SeatId);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GovernmentId {
    pub slot: u32,
    pub generation: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Government {
    country: CountryId,
    generation: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Industry {
    pub repair_bp: u16,
    pub stock: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub other_stocks: BTreeMap<String, u64>,
    pub repair_points: u64,
    pub last_output: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Region {
    controller: GovernmentId,
    industry: Industry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetRepair {
    pub request: u64,
    pub government: GovernmentId,
    pub region: RegionId,
    pub value_bp: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    Applied,
    StaleGovernment,
    Unauthorized,
    InvalidRatio,
    UnknownRegion,
    InvalidRequest,
    Conflict,
    InvalidOrder,
    Busy,
    NoRoute,
    NotTogether,
    TooLate,
    Capacity,
    MissingSupport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub request: u64,
    pub tick: u64,
    pub decision: Decision,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Seat {
    government: GovernmentId,
    // Hourly transactions share prior receipts until an order actually writes.
    history: std::sync::Arc<BTreeMap<u64, (SetRepair, Receipt)>>,
}

/// A host decision, never accepted through the player settings API.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transition {
    Succeed(GovernmentId),
    Partition {
        from: GovernmentId,
        regions: Vec<RegionId>,
        units: Vec<UnitId>,
    },
    Split {
        from: GovernmentId,
        region: RegionId,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct State {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    campaign: Option<campaign::Ledger>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pledges: Vec<pledge::Balance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relief: Option<relief::Account>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    controllers: Option<Vec<ai::Desk>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    diplomacy: Option<Diplomacy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joint: Option<Joint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    technology: Option<Technology>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    army: Option<Army>,
    next_tick: u64,
    governments: Vec<Government>,
    regions: Vec<Region>,
    seats: Vec<Seat>,
    pending: Option<Transition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    additional: Vec<Transition>,
    #[serde(default, skip_serializing_if = "Administration::is_empty")]
    admin: Administration,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    accounts: Option<Accounts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    transport: Option<Transport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    people: Option<People>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    works: Option<Works>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rules: Option<Rules>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionView {
    pub id: RegionId,
    pub name: String,
    pub owner: CountryId,
    pub controller: GovernmentId,
    pub industry: Option<Industry>,
    pub daily: Option<SiteDay>,
    pub adults: Option<u64>,
    pub population: Option<PopulationView>,
    pub facility: Option<FacilityView>,
    pub local_modifiers: Vec<(String, i64, Option<u64>)>,
    pub political_support: Option<PoliticalSupportView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub campaign: Option<campaign::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relief: Option<relief::Brief>,
    pub authority: GovernmentView,
    pub engineering: Option<EngineeringView>,
    pub events: Option<RuleView>,
    pub fiscal: Option<FiscalDay>,
    pub orders: Vec<OrderView>,
    pub policy: Option<Policy>,
    pub primary: String,
    pub next_tick: u64,
    pub end_tick: u64,
    pub government: GovernmentId,
    pub regions: Vec<RegionView>,
    pub last_modifiers: Vec<(String, i64)>,
}

#[derive(Clone)]
pub struct Engine {
    content: std::sync::Arc<Validated>,
    state: State,
}

/// G01 ordering is shared by the runtime and tests. Empty phases are explicit
/// extension points, not calls into the old daily simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Freeze,
    Boundary,
    Commands,
    Arrivals,
    DayStart,
    Activity,
    Results,
    Economy,
    Politics,
    Planning,
    Commit,
}

pub fn phases(tick: u64) -> impl Iterator<Item = Phase> {
    use Phase::*;
    [
        Freeze, Boundary, Commands, Arrivals, DayStart, Activity, Results, Economy, Politics,
        Planning, Commit,
    ]
    .into_iter()
    .filter(move |phase| match phase {
        DayStart => tick.is_multiple_of(24),
        Economy | Politics => tick % 24 == 23,
        _ => true,
    })
}

fn country(content: &Validated, name: &str) -> CountryId {
    CountryId(
        content
            .scenario()
            .countries
            .binary_search_by(|s| s.as_str().cmp(name))
            .expect("validated country") as u32,
    )
}

impl Engine {
    pub fn new(content: Validated) -> Result<Self> {
        if !content.commands().is_empty() {
            return Err("load packs without legacy fixture commands".into());
        }
        let content = content.revalidate()?;
        let s = content.scenario();
        u32::try_from(s.regions.len().max(s.countries.len())).map_err(|_| "too many objects")?;
        let initial = |slot| GovernmentId {
            slot,
            generation: 1,
        };
        let governments = (0..s.countries.len() as u32)
            .map(|i| Government {
                country: CountryId(i),
                generation: 1,
            })
            .collect();
        let seats = (0..s.countries.len() as u32)
            .map(|i| Seat {
                government: initial(i),
                history: Default::default(),
            })
            .collect();
        let mut regions: Vec<_> = s
            .regions
            .iter()
            .map(|r| Region {
                controller: initial(country(&content, &r.controller).0),
                industry: Industry {
                    repair_bp: r.repair_bp,
                    stock: 0,
                    other_stocks: BTreeMap::new(),
                    repair_points: 0,
                    last_output: None,
                },
            })
            .collect();
        let primary = content
            .extensions()
            .economy
            .as_ref()
            .map_or(&s.resources[0], |e| &e.primary);
        for cell in &s.cells {
            let i = s
                .regions
                .binary_search_by(|r| r.id.cmp(&cell.region))
                .unwrap();
            let industry = &mut regions[i].industry;
            if cell.resource == *primary {
                industry.stock = cell.opening;
            } else {
                industry
                    .other_stocks
                    .insert(cell.resource.clone(), cell.opening);
            }
        }
        let accounts = content
            .extensions()
            .economy
            .as_ref()
            .map(|e| Accounts::new(&content, e));
        let transport = content
            .extensions()
            .freight
            .as_ref()
            .map(|_| Transport::new(&content));
        let people = content
            .extensions()
            .population
            .as_ref()
            .map(|p| People::new(&content, p));
        let works = content
            .extensions()
            .engineering
            .as_ref()
            .map(|_| Works::new(&content, &regions))
            .transpose()?;
        let rules = content
            .extensions()
            .rules
            .as_ref()
            .map(|_| Rules::new(&content));
        let admin = Administration::new(&content, &regions);
        let diplomacy = Diplomacy::new(&content);
        let joint = Joint::new(&content, &regions);
        let technology = Technology::new(&content);
        let army = Army::new(&content);
        let campaign = content
            .extensions()
            .campaign
            .as_ref()
            .map(|b| campaign::Ledger::new(b.goals.len()));
        let relief = content.corridor().map(|_| relief::Account::default());
        let pledges = content
            .extensions()
            .campaign
            .as_ref()
            .map_or_else(Vec::new, |b| {
                vec![pledge::Balance::default(); b.pledges.len()]
            });
        let engine = Self {
            content: content.into(),
            state: State {
                campaign,
                pledges,
                relief,
                controllers: None,
                diplomacy,
                joint,
                technology,
                army,
                next_tick: 0,
                governments,
                regions,
                seats,
                pending: None,
                additional: Vec::new(),
                admin,
                accounts,
                transport,
                people,
                works,
                rules,
            },
        };
        engine.state.validate(&engine.content)?;
        Ok(engine)
    }

    pub fn next_tick(&self) -> u64 {
        self.state.next_tick
    }
    pub fn next_request(&self, seat: SeatId) -> Result<u64> {
        self.state.next_request(seat)
    }

    pub fn controller_country(&self, region: RegionId) -> Result<CountryId> {
        let id = self
            .state
            .regions
            .get(region.0 as usize)
            .ok_or("unknown region")?
            .controller;
        self.state
            .governments
            .get(id.slot as usize)
            .filter(|g| g.generation == id.generation)
            .map(|g| g.country)
            .ok_or_else(|| "stale region controller".into())
    }

    pub fn view(&self, seat: SeatId) -> Result<View> {
        self.project(seat, false)
    }

    // The planner needs the same authority and field filtering as the UI, but
    // never consumes the public geography rows of foreign territories.
    fn project(&self, seat: SeatId, controlled_only: bool) -> Result<View> {
        let w = &self.state;
        let s = self.content.scenario();
        let government = w
            .seats
            .get(seat.0 as usize)
            .ok_or("unknown seat")?
            .government;
        let regions = w
            .regions
            .iter()
            .zip(&s.regions)
            .enumerate()
            .filter(|(_, (r, _))| !controlled_only || government == r.controller)
            .map(|(i, (r, def))| RegionView {
                id: RegionId(i as u32),
                name: def.id.clone(),
                owner: w
                    .diplomacy
                    .as_ref()
                    .map_or_else(|| country(&self.content, &def.owner), |d| d.owners[i]),
                controller: r.controller,
                daily: w
                    .accounts
                    .as_ref()
                    .and_then(|a| a.sites[i].last.as_ref())
                    .filter(|d| government == r.controller && d.government == government)
                    .cloned(),
                industry: (government == r.controller).then(|| r.industry.clone()),
                local_modifiers: if government == r.controller {
                    w.admin.modifiers_at(i, (w.next_tick / 24) as u32)
                } else {
                    vec![]
                },
                political_support: w.admin.political_support_view(i, r.controller, government),
                facility: w
                    .works
                    .as_ref()
                    .filter(|_| government == r.controller)
                    .map(|f| f.facility(&self.content, i).expect("validated facility")),
                population: w
                    .people
                    .as_ref()
                    .filter(|_| government == r.controller)
                    .map(|p| p.view(&self.content, i)),
                adults: (government == r.controller).then(|| {
                    if let Some(p) = &w.people {
                        return p.regions[i].ages[1];
                    }
                    self.content
                        .extensions()
                        .adults
                        .get(&def.id)
                        .copied()
                        .unwrap_or(0)
                }),
            })
            .collect();
        let last_modifiers = self
            .modifiers((w.next_tick / 24) as u32)
            .filter(|m| {
                self.content
                    .extensions()
                    .economy
                    .as_ref()
                    .is_none_or(|e| m.target.resource == e.primary)
            })
            .map(|m| (m.id.clone(), m.modifier.add_basis_points))
            .collect();
        Ok(View {
            relief: w.relief_view(&self.content, government),
            // AI briefing forecasts the next tick before the day has committed.
            campaign: if controlled_only {
                None
            } else {
                self.campaign_report(seat, None)?
            },
            authority: self.authority(seat, government),
            engineering: w.engineering_view(&self.content, government),
            events: w.rule_view(&self.content, government),
            orders: w.freight_view(&self.content, government),
            policy: w
                .accounts
                .as_ref()
                .zip(self.content.extensions().economy.as_ref())
                .map(|(a, e)| {
                    let slot = government.slot as usize;
                    a.policy(
                        slot,
                        &e.budgets[&s.countries[w.governments[slot].country.0 as usize]],
                    )
                }),
            fiscal: w
                .accounts
                .as_ref()
                .and_then(|a| a.fiscal[government.slot as usize].last.clone())
                .filter(|d| d.government == government),
            primary: self
                .content
                .extensions()
                .economy
                .as_ref()
                .map_or_else(|| s.resources[0].clone(), |e| e.primary.clone()),
            next_tick: w.next_tick,
            end_tick: u64::from(s.days) * 24,
            government,
            regions,
            last_modifiers,
        })
    }

    fn modifiers(&self, day: u32) -> impl Iterator<Item = &game_content::Modifier> {
        self.content.scenario().modifiers.iter().filter(move |m| {
            let range = &m.when.campaign_day;
            range.min <= day && day <= range.max
        })
    }

    /// The slice is already in host acceptance order. The host supplies seat IDs.
    /// No receipt or new view is published until the whole hour commits.
    pub fn step(
        &mut self,
        commands: &[(SeatId, SetRepair)],
        political_outcome: Option<Transition>,
    ) -> Result<Vec<Receipt>> {
        self.step_with(commands, political_outcome, crate::Execution::Serial)
    }
    pub fn step_with(
        &mut self,
        commands: &[(SeatId, SetRepair)],
        political_outcome: Option<Transition>,
        execution: crate::Execution,
    ) -> Result<Vec<Receipt>> {
        let batch = commands
            .iter()
            .map(|&(s, c)| (s, Intent::Repair(c)))
            .collect::<Vec<_>>();
        self.advance(&batch, political_outcome, execution)
    }
    /// Return exactly one receipt per submitted intent. Previously scheduled repairs
    /// run first and their receipts stay in the simulation's own history.
    pub fn step_batch(
        &mut self,
        batch: &[(SeatId, Intent)],
        execution: crate::Execution,
    ) -> Result<Vec<Receipt>> {
        let mut r = self.advance(batch, None, execution)?;
        Ok(r.split_off(r.len() - batch.len()))
    }
    fn single(&mut self, seat: SeatId, cmd: Intent) -> Result<Receipt> {
        self.human_input(seat)?;
        if let Some(r) = self.state.prior_order(seat, &cmd) {
            return Ok(r);
        }
        self.step_batch(&[(seat, cmd)], crate::Execution::Serial)?
            .pop()
            .ok_or("missing receipt".into())
    }
    pub fn step_budget(&mut self, seat: SeatId, cmd: SetBudget) -> Result<Receipt> {
        self.single(seat, Intent::Budget(cmd))
    }
    pub fn step_people(&mut self, seat: SeatId, cmd: SetPeople) -> Result<Receipt> {
        self.single(seat, Intent::People(cmd))
    }
    pub fn step_engineering(&mut self, seat: SeatId, cmd: SetEngineering) -> Result<Receipt> {
        self.single(seat, Intent::Engineering(cmd))
    }
    pub fn step_event(&mut self, seat: SeatId, cmd: ChooseEvent) -> Result<Receipt> {
        self.single(seat, Intent::Event(cmd))
    }
    fn advance(
        &mut self,
        commands: &[(SeatId, Intent)],
        political_outcome: Option<Transition>,
        execution: crate::Execution,
    ) -> Result<Vec<Receipt>> {
        self.advance_observed(commands, political_outcome, execution, |_| {})
    }

    /// Host diagnostics. The callback observes phase completions only, including
    /// tentative phases of a transaction that may still roll back.
    pub fn advance_observed(
        &mut self,
        commands: &[(SeatId, Intent)],
        political_outcome: Option<Transition>,
        execution: crate::Execution,
        mut completed: impl FnMut(Phase),
    ) -> Result<Vec<Receipt>> {
        let tick = self.state.next_tick;
        if tick >= 24 * u64::from(self.content.scenario().days) {
            return Err("campaign finished".into());
        }
        for (seat, _) in commands {
            self.human_input(*seat)?;
        }
        let mut next = self.state.clone();
        let mut receipts = Vec::with_capacity(commands.len());
        let mut rounds: Vec<army::Round> = vec![];
        for phase in phases(tick) {
            match phase {
                Phase::Freeze => {
                    if political_outcome.is_some() && tick % 24 != 23 {
                        return Err("political outcome outside day end".into());
                    }
                }
                Phase::Boundary => self.boundary(&mut next, execution)?,
                Phase::Commands => {
                    for (seat, command) in next.admin.queued.remove(&tick).unwrap_or_default() {
                        let result = next.apply(seat, command);
                        next.manual_override(seat, result, ai::Domain::Region(command.region));
                        receipts.push(result);
                    }
                    for (seat, cmd) in commands {
                        let s = *seat;
                        if let Some(receipt) = next.prior_order(s, cmd) {
                            receipts.push(receipt);
                            continue;
                        }
                        let content = &self.content;
                        let (result, overrides) = match cmd {
                            Intent::Repair(c) => {
                                (next.apply(s, *c), Some(ai::Domain::Region(c.region)))
                            }
                            Intent::Budget(c) => {
                                (next.apply_budget(s, *c)?, Some(ai::Domain::Budget))
                            }
                            Intent::People(c) => (next.apply_people(content, s, *c)?, None),
                            Intent::Engineering(c) => {
                                (next.apply_engineering(content, s, *c)?, None)
                            }
                            Intent::Event(c) => (next.apply_event(content, s, *c)?, None),
                            Intent::Control(c) => {
                                (next.apply_control(content, s, c.clone())?, None)
                            }
                            Intent::Diplomacy(c) => {
                                (next.apply_diplomacy(content, s, c.clone())?, None)
                            }
                            Intent::Joint(c) => {
                                let overlap = next.joint_override(content, s, &c.order);
                                (
                                    next.apply_joint(content, s, c.clone())?,
                                    overlap.then_some(ai::Domain::Task),
                                )
                            }
                            Intent::Army(c) => {
                                let overlap = next.army_override(content, s, c);
                                (
                                    next.apply_army(content, s, c.clone())?,
                                    overlap.then_some(ai::Domain::Task),
                                )
                            }
                            Intent::Technology(c) => (
                                next.apply_technology(content, s, c.clone())?,
                                matches!(c.order, TechOrder::Plan(_) | TechOrder::Preset(_))
                                    .then_some(ai::Domain::Research),
                            ),
                        };
                        if let Some(domain) = overrides {
                            next.manual_override(s, result, domain);
                        }
                        receipts.push(result);
                    }
                    if tick == 0 {
                        next.assign_opponents(&self.content)?;
                    }
                    next.execute_plans(&self.content)?;
                }
                Phase::Economy => {
                    let day = (tick / 24 + 1) as u32;
                    if let Some(e) = &self.content.extensions().economy {
                        next.population_allocate(&self.content)?;
                        self.settle(&mut next, e, day, execution)?;
                        next.freight_step(&self.content, true)?;
                        next.population_report(&self.content)?;
                        next.run_rules(&self.content, game_content::RuleHook::DayEnd, execution)?;
                    } else {
                        self.produce(&mut next, day)?;
                        next.run_rules(&self.content, game_content::RuleHook::DayEnd, execution)?;
                    }
                }
                Phase::Politics => {
                    next.politics(&self.content, political_outcome.clone())?;
                }
                Phase::DayStart => {
                    next.assign_research(&self.content);
                    next.events(&self.content)?;
                    next.run_rules(&self.content, game_content::RuleHook::DayStart, execution)?;
                }
                Phase::Commit => {
                    next.next_tick += 1;
                    if next.next_tick.is_multiple_of(24) {
                        next.relief_day(&self.content)?;
                        next.settle_pledges(&self.content)?;
                        next.score_day(&self.content);
                    }
                    if self
                        .content
                        .extensions()
                        .rules
                        .as_ref()
                        .is_some_and(|b| b.library.is_some())
                        && let Some(r) = next.rules.as_mut()
                    {
                        r.expire(next.next_tick);
                    }
                    next.validate(&self.content)?;
                }
                Phase::Arrivals => {
                    next.joint_phase(&self.content, Phase::Arrivals, execution)?;
                    if let Some(mut a) = next.army.take() {
                        a.battle_arrivals(&next, &self.content)?;
                        next.army = Some(a);
                    }
                    let before = next.deliveries();
                    next.freight_step(&self.content, false)?;
                    if before != next.deliveries() {
                        next.run_rules(&self.content, game_content::RuleHook::Delivery, execution)?;
                    }
                }
                Phase::Activity => {
                    next.joint_phase(&self.content, Phase::Activity, execution)?;
                    if let Some(mut a) = next.army.take() {
                        rounds = a.battle_activity(&next, &self.content, execution)?;
                        next.army = Some(a);
                    }
                }
                Phase::Results => {
                    if let Some(mut a) = next.army.take() {
                        let before = next
                            .technology
                            .as_ref()
                            .map(|_| Technology::equipped(&a))
                            .transpose()?;
                        a.battle_results(&mut next, &self.content, std::mem::take(&mut rounds))?;
                        next.army = Some(a);
                        next.joint_phase(&self.content, Phase::Results, execution)?;
                        let a = next.army.take().unwrap();
                        if next.joint.is_some()
                            && let Some(mut works) = next.works.take()
                        {
                            works.transitions(&self.content, &next.regions, &next.governments);
                            next.works = Some(works);
                        }
                        if let Some(before) = before {
                            next.technology
                                .as_mut()
                                .unwrap()
                                .count_losses(&before, &a)?;
                        }
                        next.army = Some(a);
                    }
                    next.settle_casualties(&self.content)?;
                    if let Some(mut t) = next.technology.take() {
                        t.deliveries(&self.content, &mut next)?;
                        next.technology = Some(t);
                    }
                    self.state.check_transfers(&next, &self.content)?;
                }
                Phase::Planning => {
                    if tick % 24 == 23
                        && let Some(mut a) = next.army.take()
                    {
                        a.resupply(&mut next, &self.content)?;
                        next.army = Some(a);
                    }
                    if tick % 24 == 23 {
                        next.refresh_population_stock_days()?;
                    }
                    let due = next.planning_seats(&self.content);
                    if !due.is_empty() {
                        let mut snapshot = Self {
                            content: self.content.clone(),
                            state: next,
                        };
                        snapshot.plan_seats(due, execution)?;
                        next = snapshot.state;
                    }
                }
            }
            completed(phase);
        }
        self.state = next;
        Ok(receipts)
    }

    fn produce(&self, next: &mut State, day: u32) -> Result<()> {
        let s = self.content.scenario();
        let modifier = self.modifiers(day).try_fold(0i128, |n, m| {
            n.checked_add(i128::from(m.modifier.add_basis_points))
                .ok_or("modifier overflow")
        })?;
        for cell in &s.cells {
            let i = s
                .regions
                .binary_search_by_key(&&cell.region, |r| &r.id)
                .unwrap();
            let (adjust, cap) = next.admin.output(i, day)?;
            let (rule_bp, rule_cap) = next.rule_output(i, &cell.resource)?;
            let occupation = self
                .content
                .battle()
                .filter(|_| {
                    next.governments[next.regions[i].controller.slot as usize].country
                        != country(&self.content, &s.regions[i].controller)
                })
                .map_or(10000, |r| r.occupation_output_bp);
            let data = &mut next.regions[i].industry;
            let output = production(
                cell.base_output,
                data.repair_bp,
                modifier
                    .checked_add(adjust)
                    .and_then(|n| n.checked_add(rule_bp))
                    .ok_or("modifier overflow")?,
            )?
            .min(cap)
            .min(rule_cap);
            let output = (u128::from(output) * u128::from(occupation) / 10000) as u64;
            data.stock = add(data.stock, output)?;
            data.last_output = Some(output);
            if cell.base_output > 0 {
                data.repair_points = add(data.repair_points, u64::from(data.repair_bp))?;
            }
        }
        Ok(())
    }

    /// Queue a validated seat's future input in acceptance order. Authority is
    /// checked again at execution. Retrying an identical request is a no-op.
    pub fn queue(&mut self, tick: u64, seat: SeatId, cmd: SetRepair) -> Result<()> {
        self.human_input(seat)?;
        let who = self
            .state
            .seats
            .get(seat.0 as usize)
            .ok_or("unknown seat")?;
        if self
            .state
            .accounts
            .as_ref()
            .is_some_and(|a| a.policies[seat.0 as usize].contains_key(&cmd.request))
        {
            return Err("request conflict".into());
        }
        if let Some((previous, _)) = who.history.get(&cmd.request) {
            return if *previous == cmd {
                Ok(())
            } else {
                Err("request conflict".into())
            };
        }
        for (&time, batch) in &self.state.admin.queued {
            if let Some((_, old)) = batch
                .iter()
                .find(|(s, c)| *s == seat && c.request == cmd.request)
            {
                return if *old == cmd && tick == time {
                    Ok(())
                } else {
                    Err("request conflict".into())
                };
            }
        }
        if self.state.control_conflict(seat, cmd.request)
            || self.state.diplomatic_conflict(seat, cmd.request)
            || self.state.joint_conflict(seat, cmd.request)
            || self.state.tech_conflict(seat, cmd.request)
            || self.state.army_conflict(seat, cmd.request)
            || self.state.rules_conflict(seat, cmd.request)
            || self.state.people_conflict(seat, cmd.request)
            || self.state.engineering_conflict(seat, cmd.request)
        {
            return Err("request conflict".into());
        }
        if cmd.request == 0
            || tick < self.state.next_tick
            || tick >= 24 * u64::from(self.content.scenario().days)
        {
            return Err("invalid scheduled command".into());
        }
        self.state
            .admin
            .queued
            .entry(tick)
            .or_default()
            .push((seat, cmd));
        Ok(())
    }
}

impl Transition {
    fn subject(&self) -> GovernmentId {
        match self {
            Self::Succeed(g) => *g,
            Self::Split { from, .. } | Self::Partition { from, .. } => *from,
        }
    }
}

impl State {
    // The specialized single-order endpoints historically handled retries before
    // entering the hour. Check the tentative state's history inside batches too,
    // so a repeated order cannot overwrite its receipt or trigger an override.
    fn prior_order(&self, seat: SeatId, intent: &Intent) -> Option<Receipt> {
        fn lookup<T: PartialEq>(
            history: &BTreeMap<u64, (T, Receipt)>,
            request: u64,
            tick: u64,
            cmd: &T,
        ) -> Option<Receipt> {
            let (old, receipt) = history.get(&request)?;
            Some(if old == cmd {
                *receipt
            } else {
                Receipt {
                    request,
                    tick,
                    decision: Decision::Conflict,
                }
            })
        }
        let i = seat.0 as usize;
        let n = intent.request();
        let t = self.next_tick;
        match intent {
            Intent::Event(c) => lookup(self.rules.as_ref()?.history.get(i)?, n, t, c),
            Intent::Control(c) => lookup(&self.controllers.as_ref()?.get(i)?.history, n, t, c),
            Intent::Army(c) => lookup(self.army.as_ref()?.history.get(i)?, n, t, c),
            Intent::Joint(c) => lookup(self.joint.as_ref()?.history.get(i)?, n, t, c),
            Intent::Technology(c) => lookup(self.technology.as_ref()?.history.get(i)?, n, t, c),
            Intent::Diplomacy(c) => lookup(self.diplomacy.as_ref()?.history.get(i)?, n, t, c),
            _ => None,
        }
    }
    pub fn next_request(&self, seat: SeatId) -> Result<u64> {
        let history = &self
            .seats
            .get(seat.0 as usize)
            .ok_or("unknown seat")?
            .history;
        let budget = self
            .accounts
            .as_ref()
            .and_then(|a| a.policies[seat.0 as usize].keys().next_back().copied());
        let queued = self
            .admin
            .queued
            .values()
            .flatten()
            .filter(|(id, _)| id == &seat)
            .map(|(_, c)| c.request);
        add(
            history
                .keys()
                .next_back()
                .copied()
                .into_iter()
                .chain(budget)
                .chain(
                    self.people
                        .as_ref()
                        .and_then(|p| p.history[seat.0 as usize].keys().next_back().copied()),
                )
                .chain(
                    self.works
                        .as_ref()
                        .and_then(|w| w.history[seat.0 as usize].keys().next_back().copied()),
                )
                .chain(
                    self.rules
                        .as_ref()
                        .and_then(|r| r.history[seat.0 as usize].keys().next_back().copied()),
                )
                .chain(
                    self.army
                        .as_ref()
                        .and_then(|a| a.history[seat.0 as usize].keys().next_back().copied()),
                )
                .chain(
                    self.technology
                        .as_ref()
                        .and_then(|a| a.history[seat.0 as usize].keys().next_back().copied()),
                )
                .chain(
                    self.joint
                        .as_ref()
                        .and_then(|j| j.history[seat.0 as usize].keys().next_back().copied()),
                )
                .chain(
                    self.diplomacy
                        .as_ref()
                        .and_then(|d| d.history[seat.0 as usize].keys().next_back().copied()),
                )
                .chain(
                    self.controllers
                        .as_ref()
                        .and_then(|v| v[seat.0 as usize].history.keys().next_back().copied()),
                )
                .chain(queued)
                .max()
                .unwrap_or(0),
            1,
        )
    }

    fn live(&self, id: GovernmentId) -> bool {
        self.governments
            .get(id.slot as usize)
            .is_some_and(|g| g.generation == id.generation)
    }

    fn apply(&mut self, seat: SeatId, cmd: SetRepair) -> Receipt {
        use Decision::*;
        let reply = |decision| Receipt {
            request: cmd.request,
            tick: self.next_tick,
            decision,
        };
        let Some(actor) = self.seats.get(seat.0 as usize) else {
            return reply(Unauthorized);
        };
        if self
            .admin
            .queued
            .values()
            .flatten()
            .any(|(s, c)| *s == seat && c.request == cmd.request)
        {
            return reply(Conflict);
        }
        if self
            .accounts
            .as_ref()
            .is_some_and(|a| a.policies[seat.0 as usize].contains_key(&cmd.request))
        {
            return reply(Conflict);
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
            return reply(Conflict);
        }
        if cmd.request == 0 {
            return reply(InvalidRequest);
        }
        if let Some((original, receipt)) = actor.history.get(&cmd.request) {
            return if *original == cmd {
                *receipt
            } else {
                reply(Conflict)
            };
        }
        let decision = if !self.live(cmd.government) {
            StaleGovernment
        } else if actor.government != cmd.government {
            Unauthorized
        } else if cmd.value_bp > 10000 {
            InvalidRatio
        } else if let Some(region) = self.regions.get_mut(cmd.region.0 as usize) {
            if region.controller != actor.government {
                Unauthorized
            } else {
                region.industry.repair_bp = cmd.value_bp;
                Applied
            }
        } else {
            UnknownRegion
        };
        let receipt = reply(decision);
        std::sync::Arc::make_mut(&mut self.seats[seat.0 as usize].history)
            .insert(cmd.request, (cmd, receipt));
        receipt
    }

    fn validate(&self, content: &Validated) -> Result<()> {
        let s = content.scenario();
        if self.next_tick > u64::from(s.days) * 24
            || self.regions.len() != s.regions.len()
            || self.seats.len() != s.countries.len()
            || self
                .governments
                .iter()
                .any(|g| g.generation == 0 || g.country.0 as usize >= s.countries.len())
            || self
                .regions
                .iter()
                .any(|r| !self.live(r.controller) || r.industry.repair_bp > 10000)
            || self.seats.iter().enumerate().any(|(i, seat)| {
                !self.live(seat.government)
                    || self.governments[seat.government.slot as usize].country.0 as usize != i
                    || seat.history.iter().any(|(&n, (cmd, receipt))| {
                        n == 0
                            || cmd.request != n
                            || receipt.request != n
                            || receipt.tick >= self.next_tick
                    })
            })
        {
            return Err("invalid hourly state".into());
        }
        self.validate_admin(content)?;
        if content.extensions().politics.is_some() {
            if self.admin.political_support.len() != self.regions.len()
                || self.admin.political_unaffiliated.len() != self.regions.len()
            {
                return Err("invalid political support dimensions".into());
            }
            for (i, region) in self.admin.political_support.iter().enumerate() {
                let total = region.values().try_fold(
                    u64::from(self.admin.political_unaffiliated[i]),
                    |n, share| {
                        n.checked_add(u64::from(*share))
                            .ok_or("political support overflow")
                    },
                )?;
                let owner = &content.scenario().regions[i].owner;
                if total != 1_000_000
                    || region.keys().any(|id| {
                        !content.extensions().politics.as_ref().is_some_and(|p| {
                            p.parties
                                .iter()
                                .any(|party| &party.id == id && &party.country == owner)
                        })
                    })
                {
                    return Err("invalid political support shares".into());
                }
            }
        } else if !self.admin.political_support.is_empty()
            || !self.admin.political_unaffiliated.is_empty()
        {
            return Err("political state without politics definition".into());
        }
        self.validate_accounts(content)?;
        self.validate_freight(content)?;
        self.validate_people(content)?;
        self.validate_engineering(content)?;
        self.validate_rules(content)?;
        self.validate_diplomacy(content)?;
        self.validate_army(content)?;
        self.validate_joint(content)?;
        self.validate_technology(content)?;
        self.validate_controllers(content)?;
        self.validate_pledges(content)?;
        self.validate_campaign(content)?;
        self.validate_relief(content)?;
        if self.pending.is_none() && !self.additional.is_empty() {
            return Err("missing first pending change".into());
        }
        let mut affected = std::collections::BTreeSet::new();
        for change in self.pending.iter().chain(&self.additional) {
            if !affected.insert(change.subject().slot) {
                return Err("duplicate pending change".into());
            }
            if let Transition::Partition { units, .. } = change
                && units.iter().any(|unit| {
                    content
                        .extensions()
                        .units
                        .get(unit.0 as usize)
                        .is_some_and(|u| u.loyalty.as_deref() == Some("neutral"))
                })
            {
                return Err("cannot assign neutral units".into());
            }
            if self.next_tick == 0 || !self.next_tick.is_multiple_of(24) {
                return Err("invalid transition time".into());
            }
            self.check_change(change)?;
        }
        Ok(())
    }
}

impl Engine {
    fn boundary(&self, next: &mut State, execution: crate::Execution) -> Result<()> {
        let tick = next.next_tick;
        next.admin
            .apply_pending_laws(tick, &self.content, &next.governments)?;
        next.admin
            .apply_appointments(tick, &self.content, &next.governments)?;
        let previous = next
            .army
            .as_ref()
            .filter(|_| next.pending.is_some())
            .map(|_| next.admin.owners.clone());
        let changes = next
            .pending
            .take()
            .into_iter()
            .chain(std::mem::take(&mut next.additional));
        for change in changes {
            next.diplomatic_transition(&change);
            next.transition(change, &self.content)?;
        }
        next.control_boundary();
        next.diplomatic_boundary(&self.content)?;
        if let Some(before) = previous
            && let Some(mut a) = next.army.take()
        {
            a.boundary(next, &before);
            next.army = Some(a);
        }
        next.joint_phase(&self.content, Phase::Boundary, execution)?;
        if let Some(mut t) = next.technology.take() {
            t.permissions(&self.content, next);
            next.technology = Some(t);
        }
        if let Some(mut w) = next.works.take() {
            w.transitions(&self.content, &next.regions, &next.governments);
            next.works = Some(w);
        }
        if let Some(mut r) = next.rules.take() {
            r.transition(&self.content, next);
            next.rules = Some(r);
        }
        Ok(())
    }
    /// Use the same ratifications, side changes and expirations as the next command phase.
    fn preview_boundary(&self) -> Result<Option<State>> {
        if self.state.diplomacy.is_none() {
            return Ok(None);
        }
        let mut next = self.state.clone();
        self.boundary(&mut next, crate::Execution::Serial)?;
        Ok(Some(next))
    }
}
