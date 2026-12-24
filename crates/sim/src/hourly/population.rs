//! Whole-person accounting and deterministic daily workforce allocation.
use super::{Decision, Engine, GovernmentId, Receipt, RegionId, SeatId, State, UnitId, add};
use game_content::{Population, Result, Validated};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeopleOrder {
    Priority { region: RegionId, sectors: [u8; 4] },
    Recruit { unit: UnitId, count: u64 },
    Demobilize { unit: UnitId, count: u64 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPeople {
    pub request: u64,
    pub government: GovernmentId,
    pub order: PeopleOrder,
}
/// Host-only demographic facts. Migration always names both endpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PopulationChange {
    Birth {
        region: RegionId,
        count: u64,
    },
    Death {
        region: RegionId,
        age: u8,
        count: u64,
    },
    Immigration {
        region: RegionId,
        age: u8,
        count: u64,
    },
    Emigration {
        region: RegionId,
        age: u8,
        count: u64,
    },
    Migrate {
        from: RegionId,
        to: RegionId,
        age: u8,
        count: u64,
    },
    Age {
        region: RegionId,
        from: u8,
        count: u64,
    },
    Casualties {
        unit: UnitId,
        killed: u64,
        wounded: u64,
    },
    Participation {
        region: RegionId,
        basis_points: u16,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeedView {
    pub demand: u64,
    pub consumed: u64,
    pub unmet: u64,
    pub stock_days: u64,
    pub satisfaction_bp: u16,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationView {
    pub ages: [u64; 3],
    pub eligible: u64,
    pub inactive: u64,
    pub employed: [u64; 4],
    pub serving: u64,
    pub unavailable: u64,
    pub adapting: u64,
    pub unemployed: u64,
    pub priority: [u8; 4],
    pub needs: BTreeMap<String, NeedView>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopulationAudit {
    pub living: u128,
    pub initial: u128,
    pub births: u128,
    pub immigration: u128,
    pub civilian_deaths: u128,
    pub military_deaths: u128,
    pub emigration: u128,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Waiting {
    count: u64,
    until: u64,
    wounded: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Residents {
    pub ages: [u64; 3],
    participation: u16,
    unavailable: u64,
    employed: [u64; 4],
    priority: [u8; 4],
    waiting: Vec<Waiting>,
    samples: Vec<BTreeMap<String, (u64, u64)>>,
    needs: BTreeMap<String, NeedView>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct People {
    pub regions: Vec<Residents>,
    // Standalone demographic packs own their roster. Field packs instead
    // reserve living home cohorts (including wounded, prisoners and reserves).
    pub personnel: Vec<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    mobilized: Vec<u64>,
    /// Initial population, births, immigration, civilian deaths, military deaths, emigration.
    ledger: [u128; 6],
    pub history: Vec<BTreeMap<u64, (SetPeople, Receipt)>>,
    facts: BTreeMap<u64, PopulationChange>,
}
fn sum(values: impl IntoIterator<Item = u64>) -> Result<u64> {
    values.into_iter().try_fold(0, add)
}
fn permutation(p: [u8; 4]) -> bool {
    BTreeSet::from(p) == BTreeSet::from([0, 1, 2, 3])
}
fn index(c: &Validated, id: &str) -> usize {
    c.scenario()
        .regions
        .binary_search_by(|r| r.id.as_str().cmp(id))
        .unwrap()
}
impl Residents {
    fn eligible(&self) -> u64 {
        (u128::from(self.ages[1]) * u128::from(self.participation) / 10000) as u64
    }
    fn pending(&self) -> Result<u64> {
        sum(self.waiting.iter().filter(|w| !w.wounded).map(|w| w.count))
    }
    fn free(&self, serving: u64) -> Result<u64> {
        self.eligible()
            .checked_sub(sum([
                serving,
                self.unavailable,
                self.pending()?,
                sum(self.employed)?,
            ])?)
            .ok_or("population labor pool exhausted".into())
    }
    fn trim(&mut self, serving: u64) -> Result<()> {
        let mut remaining = self
            .eligible()
            .checked_sub(sum([serving, self.unavailable, self.pending()?])?)
            .ok_or("protected population exceeds legal workforce".to_owned())?;
        for sector in self.priority {
            let value = &mut self.employed[sector as usize];
            *value = (*value).min(remaining);
            remaining -= *value;
        }
        Ok(())
    }
}
impl People {
    fn check_facts(&self, c: &Validated, deaths: &[u64]) -> Result<()> {
        let config = c.extensions().population.as_ref().unwrap();
        let mut ages: Vec<[i128; 3]> = c
            .scenario()
            .regions
            .iter()
            .map(|r| config.regions[&r.id].ages.map(i128::from))
            .collect();
        let mut units: Vec<i128> = c
            .extensions()
            .units
            .iter()
            .map(|u| i128::from(u.personnel))
            .collect();
        let initial = ages.iter().flatten().map(|n| *n as u128).sum();
        let mut ledger = [initial, 0, 0, 0, 0, 0];
        if c.army().is_some() {
            let mut expected = Population::mobilized(c)?;
            for (i, &n) in deaths.iter().enumerate() {
                expected[i] = expected[i].checked_sub(n).ok_or("excess military deaths")?;
                ages[i][1] -= i128::from(n);
                ledger[4] += u128::from(n);
            }
            if self.mobilized != expected || !self.personnel.is_empty() {
                return Err("field mobilization disagrees with home cohorts".into());
            }
            units.clear();
        } else if !self.mobilized.is_empty() || self.personnel.len() != units.len() {
            return Err("incorrect population roster".into());
        }
        for (id, fact) in &self.facts {
            if *id == 0 {
                return Err("invalid demographic fact ID".into());
            }
            let mut change = |r: RegionId, age: u8, count: i128| -> Result<()> {
                *ages
                    .get_mut(r.0 as usize)
                    .and_then(|v| v.get_mut(age as usize))
                    .ok_or("invalid saved demographic cohort")? += count;
                Ok(())
            };
            match *fact {
                PopulationChange::Birth { region, count } => {
                    change(region, 0, i128::from(count))?;
                    ledger[1] += u128::from(count);
                }
                PopulationChange::Death { region, age, count } => {
                    change(region, age, -i128::from(count))?;
                    ledger[3] += u128::from(count);
                }
                PopulationChange::Immigration { region, age, count } => {
                    change(region, age, i128::from(count))?;
                    ledger[2] += u128::from(count);
                }
                PopulationChange::Emigration { region, age, count } => {
                    change(region, age, -i128::from(count))?;
                    ledger[5] += u128::from(count);
                }
                PopulationChange::Migrate {
                    from,
                    to,
                    age,
                    count,
                } => {
                    if from == to {
                        return Err("invalid saved migration".into());
                    }
                    change(from, age, -i128::from(count))?;
                    change(to, age, i128::from(count))?;
                }
                PopulationChange::Age {
                    region,
                    from,
                    count,
                } => {
                    if from >= 2 {
                        return Err("invalid saved aging cohort".into());
                    }
                    change(region, from, -i128::from(count))?;
                    change(region, from + 1, i128::from(count))?;
                }
                PopulationChange::Casualties {
                    unit,
                    killed,
                    wounded,
                } => {
                    if c.army().is_some() {
                        return Err("duplicate field casualty source".into());
                    }
                    let u = c
                        .extensions()
                        .units
                        .get(unit.0 as usize)
                        .ok_or("invalid saved unit")?;
                    change(RegionId(index(c, &u.region) as u32), 1, -i128::from(killed))?;
                    units[unit.0 as usize] -= i128::from(add(killed, wounded)?);
                    ledger[4] += u128::from(killed);
                }
                PopulationChange::Participation {
                    region,
                    basis_points,
                } => {
                    if region.0 as usize >= ages.len() || basis_points > 10000 {
                        return Err("invalid saved participation".into());
                    }
                }
            }
        }
        for history in &self.history {
            for (command, receipt) in history.values() {
                if receipt.decision != Decision::Applied {
                    continue;
                }
                match command.order {
                    PeopleOrder::Recruit { unit, count }
                    | PeopleOrder::Demobilize { unit, count } => {
                        if count == 0 {
                            return Err("empty saved personnel order".into());
                        }
                        let n = units
                            .get_mut(unit.0 as usize)
                            .ok_or("invalid saved personnel order")?;
                        *n += if matches!(command.order, PeopleOrder::Recruit { .. }) {
                            i128::from(count)
                        } else {
                            -i128::from(count)
                        };
                    }
                    PeopleOrder::Priority { region, sectors } => {
                        if region.0 as usize >= ages.len() || !permutation(sectors) {
                            return Err("invalid saved priority order".into());
                        }
                    }
                }
            }
        }
        if ledger != self.ledger
            || ages
                .iter()
                .zip(&self.regions)
                .any(|(expected, r)| *expected != r.ages.map(i128::from))
            || units
                .iter()
                .zip(&self.personnel)
                .any(|(expected, actual)| *expected != i128::from(*actual))
        {
            return Err("demographic history disagrees with population or personnel".into());
        }
        Ok(())
    }
    pub fn new(c: &Validated, p: &Population) -> Self {
        let regions: Vec<_> = c
            .scenario()
            .regions
            .iter()
            .map(|r| {
                let v = &p.regions[&r.id];
                Residents {
                    ages: v.ages,
                    participation: v.participation_bp,
                    unavailable: v.unavailable,
                    employed: [0; 4],
                    priority: v.priority,
                    waiting: vec![],
                    samples: vec![],
                    needs: BTreeMap::new(),
                }
            })
            .collect();
        let total = regions.iter().flat_map(|r| r.ages).map(u128::from).sum();
        Self {
            regions,
            personnel: if c.army().is_none() {
                c.extensions().units.iter().map(|u| u.personnel).collect()
            } else {
                vec![]
            },
            mobilized: if c.army().is_some() {
                Population::mobilized(c).expect("validated mobilization")
            } else {
                vec![]
            },
            ledger: [total, 0, 0, 0, 0, 0],
            history: vec![BTreeMap::new(); c.scenario().countries.len()],
            facts: BTreeMap::new(),
        }
    }
    fn serving(&self, c: &Validated, region: usize) -> Result<u64> {
        if c.army().is_some() {
            return self
                .mobilized
                .get(region)
                .copied()
                .ok_or("missing home cohort".into());
        }
        sum(c
            .extensions()
            .units
            .iter()
            .zip(&self.personnel)
            .filter(|(u, _)| index(c, &u.region) == region)
            .map(|(_, n)| *n))
    }
    pub fn view(&self, c: &Validated, i: usize) -> PopulationView {
        let r = &self.regions[i];
        let serving = self.serving(c, i).expect("validated personnel");
        PopulationView {
            ages: r.ages,
            eligible: r.eligible(),
            inactive: r.ages[1] - r.eligible(),
            employed: r.employed,
            serving,
            unavailable: r.unavailable,
            adapting: r.pending().expect("validated waiting"),
            unemployed: r.free(serving).expect("validated labor"),
            priority: r.priority,
            needs: r.needs.clone(),
        }
    }
    pub fn jobs(&self, i: usize, sector: usize) -> u64 {
        self.regions[i].employed[sector]
    }
    pub fn total(&self, i: usize) -> Result<u64> {
        sum(self.regions[i].ages)
    }
    pub fn demand(&self, c: &Validated, i: usize, key: &str) -> Result<Option<u64>> {
        c.extensions()
            .population
            .as_ref()
            .unwrap()
            .needs
            .get(key)
            .map(|n| {
                u64::try_from((u128::from(self.total(i)?) * u128::from(*n)).div_ceil(1000))
                    .map_err(|_| "civilian demand overflow".into())
            })
            .transpose()
    }
    fn allocate(&mut self, c: &Validated, tick: u64) -> Result<()> {
        let p = c.extensions().population.as_ref().unwrap();
        for i in 0..self.regions.len() {
            let serving = self.serving(c, i)?;
            let r = &mut self.regions[i];
            for w in &r.waiting {
                if w.until <= tick && w.wounded {
                    r.unavailable -= w.count;
                }
            }
            r.waiting.retain(|w| w.until > tick);
            let target = &p.regions[&c.scenario().regions[i].id].jobs;
            let mut remaining = r
                .eligible()
                .checked_sub(sum([serving, r.unavailable, r.pending()?])?)
                .ok_or("population allocation overflow")?;
            let mut desired = [0; 4];
            for j in r.priority {
                let j = j as usize;
                desired[j] = target[j].min(remaining);
                remaining -= desired[j];
            }
            let mut released = 0;
            for (have, want) in r.employed.iter_mut().zip(desired) {
                released = add(released, have.saturating_sub(want))?;
                *have = (*have).min(want);
            }
            if released > 0 {
                r.waiting.push(Waiting {
                    count: released,
                    until: tick + u64::from(p.adaptation_days) * 24,
                    wounded: false,
                });
            }
            let mut free = r.free(serving)?;
            for j in r.priority {
                let j = j as usize;
                let hired = (desired[j] - r.employed[j]).min(free);
                r.employed[j] += hired;
                free -= hired;
            }
        }
        Ok(())
    }
    fn apply_order(&mut self, c: &Validated, order: PeopleOrder, tick: u64) -> Result<()> {
        let p = c.extensions().population.as_ref().unwrap();
        match order {
            PeopleOrder::Priority { region, sectors } => {
                if !permutation(sectors) {
                    return Err("invalid sector priority".into());
                }
                self.regions[region.0 as usize].priority = sectors;
            }
            PeopleOrder::Recruit { unit, count } | PeopleOrder::Demobilize { unit, count } => {
                if c.army().is_some() {
                    return Err("field roster controls service".into());
                }
                if count == 0 {
                    return Err("empty personnel order".into());
                }
                let u = unit.0 as usize;
                let i = index(c, &c.extensions().units[u].region);
                if matches!(order, PeopleOrder::Recruit { .. }) {
                    self.personnel[u] = add(self.personnel[u], count)?;
                    let serving = self.serving(c, i)?;
                    self.regions[i].trim(serving)?;
                } else {
                    self.personnel[u] = self.personnel[u]
                        .checked_sub(count)
                        .ok_or("insufficient personnel")?;
                    self.regions[i].waiting.push(Waiting {
                        count,
                        until: tick + u64::from(p.demobilization_days) * 24,
                        wounded: false,
                    });
                }
            }
        }
        Ok(())
    }
    fn fact(&mut self, c: &Validated, change: PopulationChange, tick: u64) -> Result<()> {
        if c.army().is_some() && matches!(change, PopulationChange::Casualties { .. }) {
            return Err("field roster controls casualties".into());
        }
        let previous: Vec<_> = self.regions.iter().map(Residents::eligible).collect();
        let mut bump = |r: RegionId, age: u8, count: u64, incoming: bool| -> Result<()> {
            let v = self
                .regions
                .get_mut(r.0 as usize)
                .and_then(|r| r.ages.get_mut(age as usize))
                .ok_or("invalid demographic cohort")?;
            *v = if incoming {
                add(*v, count)?
            } else {
                v.checked_sub(count).ok_or("insufficient population")?
            };
            Ok(())
        };
        match change {
            PopulationChange::Birth { region, count } => {
                bump(region, 0, count, true)?;
                self.ledger[1] += u128::from(count);
            }
            PopulationChange::Death { region, age, count } => {
                bump(region, age, count, false)?;
                self.ledger[3] += u128::from(count);
            }
            PopulationChange::Immigration { region, age, count } => {
                bump(region, age, count, true)?;
                self.ledger[2] += u128::from(count);
            }
            PopulationChange::Emigration { region, age, count } => {
                bump(region, age, count, false)?;
                self.ledger[5] += u128::from(count);
            }
            PopulationChange::Migrate {
                from,
                to,
                age,
                count,
            } => {
                if from == to {
                    return Err("migration requires distinct regions".into());
                }
                bump(from, age, count, false)?;
                bump(to, age, count, true)?;
            }
            PopulationChange::Age {
                region,
                from,
                count,
            } => {
                if from >= 2 {
                    return Err("invalid aging cohort".into());
                }
                bump(region, from, count, false)?;
                bump(region, from + 1, count, true)?;
            }
            PopulationChange::Participation {
                region,
                basis_points,
            } => {
                if basis_points > 10000 {
                    return Err("invalid participation".into());
                }
                self.regions
                    .get_mut(region.0 as usize)
                    .ok_or("unknown region")?
                    .participation = basis_points;
            }
            PopulationChange::Casualties {
                unit,
                killed,
                wounded,
            } => {
                let u = unit.0 as usize;
                let def = c.extensions().units.get(u).ok_or("unknown unit")?;
                let i = index(c, &def.region);
                self.personnel[u] = self.personnel[u]
                    .checked_sub(add(killed, wounded)?)
                    .ok_or("insufficient unit personnel")?;
                let r = &mut self.regions[i];
                r.ages[1] = r.ages[1]
                    .checked_sub(killed)
                    .ok_or("insufficient working-age population")?;
                r.unavailable = add(r.unavailable, wounded)?;
                if wounded > 0 {
                    r.waiting.push(Waiting {
                        count: wounded,
                        until: tick
                            + u64::from(c.extensions().population.as_ref().unwrap().recovery_days)
                                * 24,
                        wounded: true,
                    });
                }
                self.ledger[4] += u128::from(killed);
            }
        }
        let incoming = match change {
            PopulationChange::Immigration { region, age: 1, .. } => Some(region),
            PopulationChange::Migrate { to, age: 1, .. } => Some(to),
            _ => None,
        };
        if let Some(region) = incoming {
            let i = region.0 as usize;
            let r = &mut self.regions[i];
            let count = r.eligible().saturating_sub(previous[i]);
            if count > 0 {
                r.waiting.push(Waiting {
                    count,
                    until: tick
                        + u64::from(c.extensions().population.as_ref().unwrap().adaptation_days)
                            * 24,
                    wounded: false,
                });
            }
        }
        for i in 0..self.regions.len() {
            let serving = self.serving(c, i)?;
            self.regions[i].trim(serving)?;
        }
        Ok(())
    }
}
impl State {
    pub(super) fn population_allocate(&mut self, c: &Validated) -> Result<()> {
        if let Some(p) = &mut self.people {
            p.allocate(c, self.next_tick)?;
        }
        Ok(())
    }
    pub(super) fn refresh_population_stock_days(&mut self) -> Result<()> {
        if let Some(p) = &mut self.people {
            for (i, r) in p.regions.iter_mut().enumerate() {
                for (key, v) in &mut r.needs {
                    let flow = &self.accounts.as_ref().unwrap().sites[i]
                        .last
                        .as_ref()
                        .unwrap()
                        .flows[key];
                    v.stock_days = if v.demand == 0 {
                        0
                    } else {
                        flow.closing / v.demand
                    };
                }
            }
        }
        Ok(())
    }
    pub(super) fn population_report(&mut self, c: &Validated) -> Result<()> {
        let Some(p) = &mut self.people else {
            return Ok(());
        };
        let config = c.extensions().population.as_ref().unwrap();
        for i in 0..p.regions.len() {
            let flows = &self.accounts.as_ref().unwrap().sites[i]
                .last
                .as_ref()
                .unwrap()
                .flows;
            let sample = config
                .needs
                .keys()
                .map(|k| (k.clone(), (flows[k].consumed, flows[k].unmet)))
                .collect();
            let r = &mut p.regions[i];
            r.samples.push(sample);
            if r.samples.len() > config.satisfaction_days as usize {
                r.samples.remove(0);
            }
            for k in config.needs.keys() {
                let f = &flows[k];
                let demand = add(f.consumed, f.unmet)?;
                let (mut fulfilled, mut needed) = (0u128, 0u128);
                for day in &r.samples {
                    let (a, b) = day[k];
                    fulfilled += u128::from(a);
                    needed += u128::from(a) + u128::from(b);
                }
                r.needs.insert(
                    k.clone(),
                    NeedView {
                        demand,
                        consumed: f.consumed,
                        unmet: f.unmet,
                        stock_days: if demand == 0 { 0 } else { f.closing / demand },
                        satisfaction_bp: if needed == 0 {
                            10000
                        } else {
                            (fulfilled * 10000 / needed) as u16
                        },
                    },
                );
            }
        }
        Ok(())
    }
    pub(super) fn people_conflict(&self, seat: SeatId, request: u64) -> bool {
        self.people
            .as_ref()
            .is_some_and(|p| p.history[seat.0 as usize].contains_key(&request))
    }
    pub(super) fn apply_people(
        &mut self,
        c: &Validated,
        seat: SeatId,
        cmd: SetPeople,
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
            || self.engineering_conflict(seat, cmd.request)
        {
            return Ok(reply(Decision::Conflict));
        }
        if actor.history.contains_key(&cmd.request)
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
        let p = self.people.as_ref().ok_or("no population module")?;
        if let Some((old, r)) = p.history[seat.0 as usize].get(&cmd.request) {
            return Ok(if *old == cmd {
                *r
            } else {
                reply(Decision::Conflict)
            });
        }
        let decision = if !self.live(cmd.government) {
            Decision::StaleGovernment
        } else if actor.government != cmd.government {
            Decision::Unauthorized
        } else {
            let region = match cmd.order {
                PeopleOrder::Priority { region, .. } => Some(region.0 as usize),
                PeopleOrder::Recruit { unit, .. } | PeopleOrder::Demobilize { unit, .. } => c
                    .extensions()
                    .units
                    .get(unit.0 as usize)
                    .filter(|_| self.admin.owners[unit.0 as usize] == Some(cmd.government))
                    .map(|u| index(c, &u.region)),
            };
            if region.is_none_or(|i| {
                self.regions
                    .get(i)
                    .is_none_or(|r| r.controller != cmd.government)
            }) {
                Decision::Unauthorized
            } else {
                Decision::Applied
            }
        };
        let mut candidate = p.clone();
        let decision = if decision == Decision::Applied
            && candidate.apply_order(c, cmd.order, self.next_tick).is_err()
        {
            Decision::InvalidRequest
        } else {
            decision
        };
        let receipt = reply(decision);
        candidate.history[seat.0 as usize].insert(cmd.request, (cmd, receipt));
        // Invalid operations must retain only the receipt.
        if decision == Decision::Applied {
            self.people = Some(candidate);
        } else {
            self.people.as_mut().unwrap().history[seat.0 as usize]
                .insert(cmd.request, (cmd, receipt));
        }
        Ok(receipt)
    }
    fn field_deaths(&self, c: &Validated) -> Result<Vec<u64>> {
        let Some(a) = &self.army else {
            return Ok(vec![]);
        };
        let mut deaths = vec![0; c.scenario().regions.len()];
        a.home_deaths(c, &mut deaths)?;
        if let Some(j) = &self.joint {
            j.home_deaths(c, &mut deaths)?;
        }
        Ok(deaths)
    }
    pub(super) fn settle_casualties(&mut self, c: &Validated) -> Result<()> {
        if self.people.is_none() || self.army.is_none() {
            return Ok(());
        }
        let deaths = self.field_deaths(c)?;
        let p = self.people.as_mut().unwrap();
        for (i, initial) in Population::mobilized(c)?.into_iter().enumerate() {
            let living = initial
                .checked_sub(deaths[i])
                .ok_or("excess field casualties")?;
            let lost = p.mobilized[i]
                .checked_sub(living)
                .ok_or("military death reversal")?;
            let r = &mut p.regions[i];
            r.ages[1] = r.ages[1]
                .checked_sub(lost)
                .ok_or("missing home population")?;
            p.ledger[4] += u128::from(lost);
            p.mobilized[i] = living;
        }
        Ok(())
    }
    pub(super) fn validate_people(&self, c: &Validated) -> Result<()> {
        let (p, config) = match (&self.people, &c.extensions().population) {
            (None, None) => return Ok(()),
            (Some(p), Some(v)) => (p, v),
            _ => return Err("population state mismatch".into()),
        };
        if p.regions.len() != self.regions.len() || p.history.len() != self.seats.len() {
            return Err("invalid population dimensions".into());
        }
        p.check_facts(c, &self.field_deaths(c)?)?;
        let mut total = 0u128;
        for (i, r) in p.regions.iter().enumerate() {
            total += u128::from(p.total(i)?);
            if r.participation > 10000
                || !permutation(r.priority)
                || r.samples.len()
                    != (self.next_tick / 24).min(u64::from(config.satisfaction_days)) as usize
                || r.samples.iter().any(|s| s.keys().ne(config.needs.keys()))
                || (self.next_tick >= 24 && r.needs.keys().ne(config.needs.keys()))
                || r.employed
                    .iter()
                    .zip(config.regions[&c.scenario().regions[i].id].jobs)
                    .any(|(n, target)| *n > target)
                || r.waiting.iter().any(|w| w.count == 0 || w.until == 0)
                || add(
                    config.regions[&c.scenario().regions[i].id].unavailable,
                    sum(r.waiting.iter().filter(|w| w.wounded).map(|w| w.count))?,
                )? != r.unavailable
                || r.needs.values().any(|v| {
                    v.satisfaction_bp > 10000 || v.demand != v.consumed.saturating_add(v.unmet)
                })
            {
                return Err("invalid population records".into());
            }
            r.free(p.serving(c, i)?)?;
            for (k, v) in &r.needs {
                let (fulfilled, needed) =
                    r.samples.iter().try_fold((0u128, 0u128), |(a, b), s| {
                        let (n, m) = s.get(k).ok_or("missing civilian sample")?;
                        Ok::<_, String>((a + u128::from(*n), b + u128::from(*n) + u128::from(*m)))
                    })?;
                let satisfaction = if needed == 0 {
                    10000
                } else {
                    (fulfilled * 10000 / needed) as u16
                };
                let flow = self.accounts.as_ref().unwrap().sites[i]
                    .last
                    .as_ref()
                    .and_then(|d| d.flows.get(k))
                    .ok_or("missing civilian ledger")?;
                if v.satisfaction_bp != satisfaction
                    || (v.consumed, v.unmet) != (flow.consumed, flow.unmet)
                    || r.samples.last().and_then(|d| d.get(k)) != Some(&(v.consumed, v.unmet))
                    || v.stock_days
                        != if v.demand == 0 {
                            0
                        } else {
                            flow.closing / v.demand
                        }
                {
                    return Err("civilian report disagrees with consumption ledger".into());
                }
            }
        }
        if p.ledger[0] + p.ledger[1] + p.ledger[2]
            != total + p.ledger[3] + p.ledger[4] + p.ledger[5]
        {
            return Err("population conservation failed".into());
        }
        for (i, h) in p.history.iter().enumerate() {
            for (id, (cmd, r)) in h {
                if *id == 0
                    || cmd.request != *id
                    || r.request != *id
                    || r.tick >= self.next_tick
                    || self.seats[i].history.contains_key(id)
                    || self.accounts.as_ref().unwrap().policies[i].contains_key(id)
                    || self
                        .admin
                        .queued
                        .values()
                        .flatten()
                        .any(|(seat, v)| seat.0 as usize == i && v.request == *id)
                {
                    return Err("invalid population command history".into());
                }
            }
        }
        Ok(())
    }
    pub(super) fn unit_personnel(&self, c: &Validated, i: usize) -> u64 {
        if let Some(a) = &self.army {
            return a.counts(i).0;
        }
        self.people
            .as_ref()
            .map_or(c.extensions().units[i].personnel, |p| p.personnel[i])
    }
}
impl Engine {
    pub fn population_audit(&self) -> Option<PopulationAudit> {
        self.state.people.as_ref().map(|p| PopulationAudit {
            living: p.regions.iter().flat_map(|r| r.ages).map(u128::from).sum(),
            initial: p.ledger[0],
            births: p.ledger[1],
            immigration: p.ledger[2],
            civilian_deaths: p.ledger[3],
            military_deaths: p.ledger[4],
            emigration: p.ledger[5],
        })
    }
    /// Demographic facts are transactional and idempotent, separate from player orders.
    pub fn rule_population(&mut self, request: u64, change: PopulationChange) -> Result<()> {
        if request == 0 {
            return Err("invalid population fact ID".into());
        }
        let mut next = self.state.clone();
        let tick = next.next_tick;
        let p = next.people.as_mut().ok_or("no population module")?;
        if let Some(old) = p.facts.get(&request) {
            return if *old == change {
                Ok(())
            } else {
                Err("population fact conflict".into())
            };
        }
        p.fact(&self.content, change, tick)?;
        p.facts.insert(request, change);
        next.validate(&self.content)?;
        self.state = next;
        Ok(())
    }
}
