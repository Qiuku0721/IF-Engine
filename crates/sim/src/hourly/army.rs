//! Local, deterministic land command. The administration owns allegiance.
//! The roster owns current strength and position. HQ totals are derived views.
use super::*;
mod combat;
use crate::rules::{Scale, scale};
pub(super) use combat::Round;
pub use combat::{BattleView, Engagement, Front, Losses, Movement, Occupation, Site, UnitReport};
use game_content::army::{ArmyBook, Template};
use game_content::date_at;
use std::{
    cmp::Reverse,
    collections::{BTreeSet, BinaryHeap},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Force {
    Unit(UnitId),
    Command(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Posture {
    Ready,
    Garrison,
    Reserve,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArmyOrder {
    Attack {
        force: Force,
        to: RegionId,
    },
    Withdraw(UnitId),
    March {
        force: Force,
        to: RegionId,
        garrison: bool,
    },
    Post {
        force: Force,
        posture: Posture,
    },
    Stop(UnitId),
    Assign {
        unit: UnitId,
        hq: Option<String>,
    },
    Reform {
        unit: UnitId,
        template: String,
    },
    Transfer {
        from: UnitId,
        to: UnitId,
        personnel: u64,
        equipment: u64,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetArmy {
    pub request: u64,
    pub government: GovernmentId,
    pub order: ArmyOrder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leg {
    pub from: RegionId,
    pub to: RegionId,
    pub km: u32,
    pub speed_bp: u16,
    pub depart: u64,
    pub arrive: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct March {
    pub largest: UnitId,
    pub speed_kmh: u32,
    pub legs: Vec<Leg>,
    pub garrison: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Job {
    March(March),
    Reform(String),
    Transfer { personnel: u64, equipment: u64 },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Task {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delegate: Option<u32>,
    government: GovernmentId,
    members: Vec<UnitId>,
    start: u64,
    job: Job,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldUnit {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    embarked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    issued_delta: Option<i64>,
    position: RegionId,
    template: String,
    hq: Option<String>,
    personnel: u64,
    equipment: u64,
    posture: Posture,
    since: u64,
    organization: u16,
    experience: u16,
    fatigue: u16,
    remainder: u16,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Army {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    battle: Option<combat::Theater>,
    roster: Vec<FieldUnit>,
    tasks: Vec<Task>,
    pub(super) history: Vec<BTreeMap<u64, (SetArmy, Receipt)>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormationView {
    pub embarked: bool,
    pub id: UnitId,
    pub key: String,
    pub name: String,
    pub position: RegionId,
    pub template: String,
    pub hq: Option<String>,
    pub posture: Posture,
    pub since: u64,
    pub personnel: u64,
    pub equipment: u64,
    pub establishment: u64,
    pub required_equipment: u64,
    pub strength_bp: u16,
    pub organization_bp: u16,
    pub experience_bp: u16,
    pub fatigue_bp: u16,
    pub scale: Scale,
    pub march: Option<March>,
    pub reform_until: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandView {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
    pub members: Vec<UnitId>,
    pub personnel: u64,
    pub equipment: u64,
    pub largest: Option<UnitId>,
    pub speed_kmh: Option<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmyView {
    pub battle: Option<BattleView>,
    pub units: Vec<FormationView>,
    pub commands: Vec<CommandView>,
    pub garrisons: Vec<GarrisonView>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GarrisonView {
    pub region: RegionId,
    pub members: Vec<UnitId>,
    pub personnel: u64,
    pub equipment: u64,
}

fn duration(km: u32, speed: u32, bp: u16) -> u64 {
    (u64::from(km) * 10000).div_ceil(u64::from(speed) * u64::from(bp))
}
pub(super) fn edges(c: &Validated, from: RegionId) -> Vec<(RegionId, u32, u16)> {
    let g = c.geography().unwrap();
    let book = c.army().unwrap();
    let key = &g.land[from.0 as usize];
    let mut out = vec![];
    for &j in g.adjacent(from.0).unwrap() {
        let dest = &g.land[j as usize];
        let (km, bp) = book
            .roads
            .iter()
            .find(|r| r.from == *key && r.to == *dest)
            .map_or((book.default_km, 10000), |r| (r.km, r.speed_bp));
        if bp > 0 {
            out.push((RegionId(j), km, bp));
        }
    }
    for x in &g.crossings {
        if let Some(&km) = book.open_crossings.get(&x.id) {
            let dest = if x.from == *key {
                &x.to
            } else if x.bidirectional && x.to == *key {
                &x.from
            } else {
                continue;
            };
            out.push((
                RegionId(g.land.binary_search(dest).unwrap() as u32),
                km,
                10000,
            ));
        }
    }
    out.sort_by_key(|(to, km, bp)| (to.0, *km, *bp));
    out
}
pub(super) fn route(
    c: &Validated,
    w: &State,
    g: GovernmentId,
    from: RegionId,
    to: RegionId,
    speed: u32,
    start: u64,
) -> Option<Vec<Leg>> {
    if from == to || !w.passable(g, to) {
        return None;
    }
    let mut time = vec![u64::MAX; w.regions.len()];
    let mut prev = vec![None; time.len()];
    time[from.0 as usize] = start;
    let mut q = BinaryHeap::from([Reverse((start, from.0))]);
    while let Some(Reverse((depart, i))) = q.pop() {
        if i == to.0 {
            break;
        }
        if depart != time[i as usize] {
            continue;
        }
        for (dest, km, speed_bp) in edges(c, RegionId(i)) {
            let j = dest.0 as usize;
            if !w.passable(g, dest) {
                continue;
            }
            let arrive = depart.checked_add(duration(km, speed, speed_bp))?;
            if arrive < time[j] {
                time[j] = arrive;
                prev[j] = Some(Leg {
                    from: RegionId(i),
                    to: dest,
                    km,
                    speed_bp,
                    depart,
                    arrive,
                });
                q.push(Reverse((arrive, dest.0)));
            }
        }
    }
    let mut legs = vec![];
    let mut at = to;
    while at != from {
        let leg = prev[at.0 as usize].take()?;
        at = leg.from;
        legs.push(leg);
    }
    legs.reverse();
    Some(legs)
}
impl FieldUnit {
    fn template<'a>(&self, b: &'a ArmyBook) -> &'a Template {
        &b.templates[&self.template]
    }
    fn post(&mut self, p: Posture, tick: u64) {
        if self.posture != p {
            self.posture = p;
            self.since = tick;
        }
    }
    fn fits(&self, t: &Template) -> bool {
        let (n, e) = t.strength();
        self.personnel <= n && self.equipment <= e && (self.personnel > 0 || self.equipment == 0)
    }
}
impl Army {
    pub(super) fn new(c: &Validated) -> Option<Self> {
        let b = c.army()?;
        let g = c.geography().unwrap();
        let roster = c
            .extensions()
            .units
            .iter()
            .map(|u| {
                let p = &b.postings[&u.id];
                FieldUnit {
                    embarked: false,
                    model: c.technology().map(|b| b.issue[&u.id].clone()),
                    issued_delta: c.technology().map(|_| 0),
                    position: RegionId(g.land.binary_search(&u.region).unwrap() as u32),
                    template: p.template.clone(),
                    hq: p.hq.clone(),
                    personnel: u.personnel,
                    equipment: u.equipment,
                    posture: if p.reserve {
                        Posture::Reserve
                    } else {
                        Posture::Ready
                    },
                    since: 0,
                    organization: p.organization_bp,
                    experience: p.experience_bp,
                    fatigue: 0,
                    remainder: 0,
                }
            })
            .collect();
        Some(Self {
            battle: combat::Theater::new(c),
            roster,
            tasks: vec![],
            history: vec![BTreeMap::new(); c.scenario().countries.len()],
        })
    }
    fn unit(&self, id: UnitId) -> &FieldUnit {
        &self.roster[id.0 as usize]
    }
    pub(super) fn counts(&self, i: usize) -> (u64, u64) {
        let u = &self.roster[i];
        (u.personnel, u.equipment)
    }
    pub(super) fn guarding(&self, w: &State, region: RegionId) -> bool {
        self.roster.iter().enumerate().any(|(i, u)| {
            u.position == region
                && u.posture == Posture::Garrison
                && u.personnel > 0
                && !u.embarked
                && self.task(UnitId(i as u32)).is_none()
                && !self.engaged(UnitId(i as u32))
                && w.admin.owners[i] == Some(w.regions[region.0 as usize].controller)
        })
    }
    pub(super) fn position(&self, i: usize) -> RegionId {
        self.roster[i].position
    }
    fn task(&self, id: UnitId) -> Option<&Task> {
        self.tasks.iter().find(|t| t.members.contains(&id))
    }
    pub(super) fn members(
        &self,
        w: &State,
        b: &ArmyBook,
        g: GovernmentId,
        force: &Force,
    ) -> Vec<UnitId> {
        self.roster
            .iter()
            .enumerate()
            .filter(|(i, u)| {
                w.admin.owners[*i] == Some(g)
                    && !w.restricted(*i)
                    && u.personnel > 0
                    && !u.embarked
                    && match force {
                        Force::Unit(id) => id.0 as usize == *i,
                        Force::Command(h) => {
                            u.posture != Posture::Reserve && b.reports_to(u.hq.as_deref(), h)
                        }
                    }
            })
            .map(|(i, _)| UnitId(i as u32))
            .collect()
    }
    fn stats(&self, b: &ArmyBook, ids: &[UnitId]) -> Option<(UnitId, u32)> {
        // UnitId order is canonical stable key order.
        let largest = ids
            .iter()
            .copied()
            .max_by_key(|&id| (self.unit(id).template(b).strength().0, Reverse(id.0)))?;
        let speed = ids
            .iter()
            .map(|&id| self.unit(id).template(b).speed_kmh)
            .min()?;
        Some((largest, speed))
    }
    fn plan(
        &self,
        w: &State,
        c: &Validated,
        g: GovernmentId,
        force: &Force,
        to: RegionId,
        garrison: bool,
    ) -> std::result::Result<Task, Decision> {
        use Decision::*;
        let b = c.army().unwrap();
        let ids = self.members(w, b, g, force);
        let (largest, speed) = self.stats(b, &ids).ok_or(Unauthorized)?;
        let origin = self.unit(largest).position;
        if ids
            .iter()
            .any(|&id| self.task(id).is_some() || self.engaged(id))
        {
            return Err(Busy);
        }
        if ids.iter().any(|&id| self.unit(id).position != origin) {
            return Err(NotTogether);
        }
        if !w.passable(g, origin)
            || (garrison
                && w.regions
                    .get(to.0 as usize)
                    .is_none_or(|r| r.controller != g))
        {
            return Err(Unauthorized);
        }
        if to.0 as usize >= w.regions.len() {
            return Err(UnknownRegion);
        }
        let prep = scale(self.unit(largest).template(b).strength().0)
            .unwrap()
            .muster_hours;
        let depart = w.next_tick + u64::from(prep);
        let legs = route(c, w, g, origin, to, speed, depart).ok_or(NoRoute)?;
        if legs.last().unwrap().arrive > u64::from(c.scenario().days) * 24 {
            return Err(TooLate);
        }
        Ok(Task {
            delegate: None,
            government: g,
            members: ids,
            start: w.next_tick,
            job: Job::March(March {
                largest,
                speed_kmh: speed,
                legs,
                garrison,
            }),
        })
    }
    fn transfer_ok(&self, c: &Validated, from: UnitId, to: UnitId, n: u64, e: u64) -> bool {
        let b = c.army().unwrap();
        let a = self.unit(from);
        let z = self.unit(to);
        let (cap, eq) = z.template(b).strength();
        from != to
            && a.position == z.position
            && (n == 0
                || c.extensions().population.is_none()
                || c.extensions().units[from.0 as usize].region
                    == c.extensions().units[to.0 as usize].region)
            && a.hq == z.hq
            && (e == 0 || a.model == z.model)
            && c.extensions().units[from.0 as usize].loyalty
                == c.extensions().units[to.0 as usize].loyalty
            && a.personnel > 0
            && (n > 0 || e > 0)
            && n <= a.personnel
            && e <= a.equipment
            && (a.personnel != n || e == a.equipment)
            && z.personnel + n > 0
            && z.personnel + n <= cap
            && z.equipment + e <= eq
    }
    fn order(
        &mut self,
        w: &State,
        c: &Validated,
        cmd: &SetArmy,
    ) -> std::result::Result<(), Decision> {
        use ArmyOrder::*;
        use Decision::*;
        let mut g = cmd.government;
        if let Some(d) = &w.diplomacy {
            let direct = match &cmd.order {
                March {
                    force: Force::Unit(u),
                    ..
                }
                | Attack {
                    force: Force::Unit(u),
                    ..
                }
                | Post {
                    force: Force::Unit(u),
                    ..
                }
                | Stop(u)
                | Withdraw(u) => Some(*u),
                _ => None,
            };
            if let Some(u) = direct
                && let Some(Some(owner)) = w.admin.owners.get(u.0 as usize)
                && d.delegated(u, owner.slot, g.slot)
            {
                g = *owner
            }
            if d.grounded(g.slot)
                || d.grounded(cmd.government.slot)
                || direct.is_some_and(|u| d.withdrawal(u.0 as usize).is_some())
            {
                return Err(Unauthorized);
            }
        }
        let b = c.army().unwrap();
        let tick = w.next_tick;
        let owned = |id: UnitId| w.admin.owners.get(id.0 as usize) == Some(&Some(g));
        let mut task = match &cmd.order {
            Attack { force, to } => {
                self.attack(w, c, g, force, *to)?;
                if let Force::Unit(id) = force
                    && g != cmd.government
                {
                    self.battle.as_mut().unwrap().units[id.0 as usize].delegate =
                        Some(cmd.government.slot);
                }
                return Ok(());
            }
            Withdraw(id) => {
                if !owned(*id) {
                    return Err(Unauthorized);
                }
                return self.withdraw(w, c, *id);
            }
            March {
                force,
                to,
                garrison,
            } => self.plan(w, c, g, force, *to, *garrison)?,
            Post { force, posture } => {
                let ids = self.members(w, b, g, force);
                if ids.is_empty()
                    || ids
                        .iter()
                        .any(|&id| w.regions[self.unit(id).position.0 as usize].controller != g)
                {
                    return Err(Unauthorized);
                }
                if ids
                    .iter()
                    .any(|&id| self.task(id).is_some() || self.engaged(id))
                {
                    return Err(Busy);
                }
                for id in ids {
                    self.roster[id.0 as usize].post(*posture, tick);
                }
                return Ok(());
            }
            Stop(id) => {
                if !owned(*id) {
                    return Err(Unauthorized);
                }
                let i = self
                    .tasks
                    .iter()
                    .position(|t| t.members.contains(id))
                    .ok_or(InvalidOrder)?;
                self.tasks.remove(i);
                return Ok(());
            }
            Assign { unit, hq } => {
                if !owned(*unit) {
                    return Err(Unauthorized);
                }
                if self.task(*unit).is_some() || self.engaged(*unit) {
                    return Err(Busy);
                }
                if hq.as_ref().is_some_and(|id| !b.commands.contains_key(id)) {
                    return Err(InvalidOrder);
                }
                self.roster[unit.0 as usize].hq = hq.clone();
                return Ok(());
            }
            Reform { unit, template } => {
                if !owned(*unit) {
                    return Err(Unauthorized);
                }
                let u = self.unit(*unit);
                let t = b.templates.get(template).ok_or(InvalidOrder)?;
                let country =
                    &c.scenario().countries[w.governments[g.slot as usize].country.0 as usize];
                let day =
                    date_at(&c.scenario().start, (tick / 24) as u32).map_err(|_| InvalidOrder)?;
                if u.model.as_ref().is_some_and(|k| {
                    !c.technology().unwrap().models[k]
                        .templates
                        .contains(template)
                }) || !t.available(country, &day)
                    || !u.fits(t)
                    || u.template == *template
                {
                    return Err(InvalidOrder);
                }
                Task {
                    delegate: None,
                    government: g,
                    members: vec![*unit],
                    start: tick,
                    job: Job::Reform(template.clone()),
                }
            }
            Transfer {
                from,
                to,
                personnel,
                equipment,
            } => {
                if !owned(*from) || !owned(*to) {
                    return Err(Unauthorized);
                }
                if !self.transfer_ok(c, *from, *to, *personnel, *equipment) {
                    return Err(InvalidOrder);
                }
                Task {
                    delegate: None,
                    government: g,
                    members: vec![*from, *to],
                    start: tick,
                    job: Job::Transfer {
                        personnel: *personnel,
                        equipment: *equipment,
                    },
                }
            }
        };
        if task
            .members
            .iter()
            .any(|&id| self.task(id).is_some() || self.engaged(id))
        {
            return Err(Busy);
        }
        if g != cmd.government {
            task.delegate = Some(cmd.government.slot)
        }
        if !matches!(task.job, Job::March(_))
            && task
                .members
                .iter()
                .any(|&id| w.regions[self.unit(id).position.0 as usize].controller != g)
        {
            return Err(Unauthorized);
        }
        if tick + 24 > u64::from(c.scenario().days) * 24 && !matches!(task.job, Job::March(_)) {
            return Err(TooLate);
        }
        if task.members.iter().any(|id| w.restricted(id.0 as usize)) {
            return Err(Unauthorized);
        }
        for id in &task.members {
            self.roster[id.0 as usize].post(Posture::Ready, tick);
        }

        self.tasks.push(task);
        Ok(())
    }
}

impl Task {
    fn authorized(&self, w: &State, roster: &[FieldUnit]) -> bool {
        let controlled = |r: RegionId| {
            if matches!(self.job, Job::March(_)) {
                w.passable(self.government, r)
            } else {
                w.regions
                    .get(r.0 as usize)
                    .is_some_and(|x| x.controller == self.government)
            }
        };
        w.live(self.government)
            && self.members.iter().all(|id| {
                w.admin.owners.get(id.0 as usize) == Some(&Some(self.government))
                    && !w.restricted(id.0 as usize)
                    && self.delegate.is_none_or(|k| {
                        w.diplomacy
                            .as_ref()
                            .is_some_and(|d| d.delegated(*id, self.government.slot, k))
                    })
                    && controlled(roster[id.0 as usize].position)
            })
            && match &self.job {
                Job::March(m) => m
                    .legs
                    .iter()
                    .filter(|l| l.arrive > w.next_tick)
                    .all(|l| controlled(l.to)),
                _ => true,
            }
    }
}
impl Army {
    pub(super) fn boundary(&mut self, w: &State, previous: &[Option<GovernmentId>]) {
        self.tasks.retain(|t| t.authorized(w, &self.roster));
        for (i, u) in self.roster.iter_mut().enumerate() {
            if previous[i].map(|g| g.slot) != w.admin.owners[i].map(|g| g.slot) {
                u.hq = None;
                u.post(Posture::Ready, w.next_tick);
            }
            if w.admin.owners[i] != Some(w.regions[u.position.0 as usize].controller) {
                u.post(Posture::Ready, w.next_tick);
            }
        }
    }
    fn transfer(&mut self, from: UnitId, to: UnitId, n: u64, e: u64) {
        let a = self.unit(from).clone();
        if let Some(b) = &mut self.battle {
            b.transfer_stores(from, to, n, a.personnel);
        }
        let dst = &mut self.roster[to.0 as usize];
        let mix = |v: u16, x: u16| {
            ((u64::from(v) * dst.personnel + u64::from(x) * n) / (dst.personnel + n)) as u16
        };
        dst.organization = mix(dst.organization, a.organization);
        dst.fatigue = mix(dst.fatigue, a.fatigue);
        dst.experience = mix(dst.experience, a.experience);
        dst.personnel += n;
        dst.equipment += e;
        dst.remainder = 0;
        let src = &mut self.roster[from.0 as usize];
        src.personnel -= n;
        src.equipment -= e;
        src.remainder = 0;
    }
    // An hour covers [tick,tick+1). Credit the final hour on the edge
    // before moving the roster to its destination exactly once.
    pub(super) fn hour(&mut self, w: &State, c: &Validated) -> Result<()> {
        let end = w.next_tick + 1;
        let b = c.army().unwrap();
        let mut busy = vec![false; self.roster.len()];
        for task in std::mem::take(&mut self.tasks) {
            if !task.authorized(w, &self.roster) {
                continue;
            }
            if matches!(&task.job,Job::March(m) if m.legs.iter().any(|l|l.depart<end&&end<=l.arrive))
                && task.members.iter().any(|id| {
                    self.battle
                        .as_ref()
                        .is_some_and(|b| b.units[id.0 as usize].satisfaction[2] < 10000)
                })
            {
                continue;
            }
            for id in &task.members {
                busy[id.0 as usize] = true;
            }
            let complete = match &task.job {
                Job::March(m) => {
                    let due = m.legs.last().unwrap().arrive;
                    if let Some(l) = m.legs.iter().find(|l| l.depart < end && end <= l.arrive) {
                        for &id in &task.members {
                            let u = &mut self.roster[id.0 as usize];
                            u.fatigue = (u.fatigue + 30).min(10000);
                            if l.arrive == end {
                                u.position = l.to;
                                u.since = end;
                                if end == due && m.garrison {
                                    u.post(Posture::Garrison, end);
                                }
                            }
                        }
                    }
                    end == due
                }
                Job::Reform(t) => {
                    if end == task.start + 24 {
                        self.roster[task.members[0].0 as usize].template = t.clone();
                        true
                    } else {
                        false
                    }
                }
                Job::Transfer {
                    personnel,
                    equipment,
                } => {
                    if end == task.start + 24 {
                        self.transfer(task.members[0], task.members[1], *personnel, *equipment);
                        true
                    } else {
                        false
                    }
                }
            };
            if !complete {
                self.tasks.push(task);
            }
        }
        for (i, u) in self.roster.iter_mut().enumerate() {
            if !busy[i]
                && !u.embarked
                && self.battle.as_ref().is_none_or(|b| b.units[i].can_rest())
                && u.personnel > 0
                && w.admin.owners[i] == Some(w.regions[u.position.0 as usize].controller)
            {
                u.fatigue = u.fatigue.saturating_sub(80);
                let gain = scale(u.template(b).strength().0)?.recovery_points * 100 + u.remainder;
                u.organization = (u.organization + gain / 24).min(10000);
                u.remainder = if u.organization == 10000 {
                    0
                } else {
                    gain % 24
                };
            }
        }
        Ok(())
    }
    fn view(&self, w: &State, c: &Validated, g: GovernmentId) -> ArmyView {
        let b = c.army().unwrap();
        let units = self
            .roster
            .iter()
            .enumerate()
            .filter(|(i, _)| w.admin.owners[*i] == Some(g) && !w.restricted(*i))
            .map(|(i, u)| {
                let key = &c.extensions().units[i].id;
                let id = UnitId(i as u32);
                let (n, e) = u.template(b).strength();
                let task = self.task(id);
                FormationView {
                    embarked: u.embarked,
                    id,
                    key: key.clone(),
                    name: b.postings[key].name.clone(),
                    position: u.position,
                    hq: u.hq.clone(),
                    template: u.template.clone(),
                    posture: u.posture,
                    since: u.since,
                    personnel: u.personnel,
                    equipment: u.equipment,
                    establishment: n,
                    required_equipment: e,
                    strength_bp: (u.personnel * 10000 / n)
                        .min((u.equipment * 10000).checked_div(e).unwrap_or(10000))
                        as u16,
                    organization_bp: u.organization,
                    experience_bp: u.experience,
                    fatigue_bp: u.fatigue,
                    scale: scale(n).unwrap(),
                    march: task.and_then(|t| match &t.job {
                        Job::March(m) => Some(m.clone()),
                        _ => None,
                    }),
                    reform_until: task
                        .filter(|t| !matches!(t.job, Job::March(_)))
                        .map(|t| t.start + 24),
                }
            })
            .collect::<Vec<_>>();
        let commands = b
            .commands
            .iter()
            .map(|(id, h)| {
                let members = self.members(w, b, g, &Force::Command(id.clone()));
                let stats = self.stats(b, &members);
                CommandView {
                    id: id.clone(),
                    name: h.name.clone(),
                    parent: h.parent.clone(),
                    personnel: members.iter().map(|&id| self.unit(id).personnel).sum(),
                    equipment: members.iter().map(|&id| self.unit(id).equipment).sum(),
                    largest: stats.map(|s| s.0),
                    speed_kmh: stats.map(|s| s.1),
                    members,
                }
            })
            .collect();
        let mut guards = BTreeMap::new();
        for u in units.iter().filter(|u| u.posture == Posture::Garrison) {
            let entry = guards.entry(u.position.0).or_insert_with(|| GarrisonView {
                region: u.position,
                members: vec![],
                personnel: 0,
                equipment: 0,
            });
            entry.members.push(u.id);
            entry.personnel += u.personnel;
            entry.equipment += u.equipment;
        }
        ArmyView {
            battle: self.battle.as_ref().map(|b| b.view(w, c, g)),
            units,
            commands,
            garrisons: guards.into_values().collect(),
        }
    }
    fn valid_task(&self, t: &Task, w: &State, c: &Validated) -> bool {
        let book = c.army().unwrap();
        if t.members.is_empty()
            || t.start >= w.next_tick
            || !t.authorized(w, &self.roster)
            || t.members
                .iter()
                .any(|&id| self.unit(id).posture != Posture::Ready)
        {
            return false;
        }
        let first = self.unit(t.members[0]);
        // A saved task must originate from an acknowledged order at this hour.
        // Current HQ membership may have changed since dispatch.
        let issued = self
            .history
            .iter()
            .flat_map(|h| h.values())
            .any(|(cmd, r)| {
                if (if w.diplomacy.is_some() {
                    cmd.government.slot != t.delegate.unwrap_or(t.government.slot)
                } else {
                    cmd.government != t.government
                }) || r.tick != t.start
                    || r.decision != Decision::Applied
                {
                    return false;
                }
                match (&cmd.order, &t.job) {
                    (
                        ArmyOrder::March {
                            force,
                            to,
                            garrison,
                        },
                        Job::March(m),
                    ) => {
                        m.garrison == *garrison
                            && m.legs.last().is_some_and(|l| l.to == *to)
                            && match force {
                                Force::Unit(id) => t.members == [*id],
                                Force::Command(h) => t
                                    .members
                                    .iter()
                                    .all(|&id| book.reports_to(self.unit(id).hq.as_deref(), h)),
                            }
                    }
                    (ArmyOrder::Reform { unit, template }, Job::Reform(k)) => {
                        t.members == [*unit] && template == k
                    }
                    (
                        ArmyOrder::Transfer {
                            from,
                            to,
                            personnel,
                            equipment,
                        },
                        Job::Transfer {
                            personnel: n,
                            equipment: e,
                        },
                    ) => t.members == [*from, *to] && personnel == n && equipment == e,
                    _ => false,
                }
            });
        if !issued {
            return false;
        }
        let max = 24 * u64::from(c.scenario().days);
        match &t.job {
            Job::March(m) => {
                if t.members.windows(2).any(|s| s[0].0 >= s[1].0)
                    || m.legs.is_empty()
                    || self.stats(book, &t.members) != Some((m.largest, m.speed_kmh))
                    || t.members.iter().any(|&id| {
                        self.unit(id).personnel == 0 || self.unit(id).position != first.position
                    })
                {
                    return false;
                }
                let mut at = m.legs[0].from;
                let mut current = at;
                let mut seen = BTreeSet::from([at.0]);
                let mut due = t.start
                    + u64::from(
                        scale(self.unit(m.largest).template(book).strength().0)
                            .unwrap()
                            .muster_hours,
                    );
                for l in &m.legs {
                    if l.from != at
                        || at.0 as usize >= w.regions.len()
                        || l.depart != due
                        || !seen.insert(l.to.0)
                        || !edges(c, at).contains(&(l.to, l.km, l.speed_bp))
                        || l.arrive != due + duration(l.km, m.speed_kmh, l.speed_bp)
                    {
                        return false;
                    }
                    due = l.arrive;
                    at = l.to;
                    if due <= w.next_tick {
                        current = at;
                    }
                }
                current == first.position && w.next_tick < due && due <= max
            }
            Job::Reform(id) => {
                t.members.len() == 1
                    && t.start + 24 > w.next_tick
                    && t.start + 24 <= max
                    && *id != first.template
                    && book.templates.get(id).is_some_and(|x| {
                        let country = &c.scenario().countries
                            [w.governments[t.government.slot as usize].country.0 as usize];
                        first.fits(x)
                            && date_at(&c.scenario().start, (t.start / 24) as u32)
                                .is_ok_and(|d| x.available(country, &d))
                    })
            }
            Job::Transfer {
                personnel,
                equipment,
            } => {
                t.members.len() == 2
                    && t.start + 24 > w.next_tick
                    && t.start + 24 <= max
                    && self.transfer_ok(c, t.members[0], t.members[1], *personnel, *equipment)
            }
        }
    }
}
impl State {
    pub(super) fn army_conflict(&self, seat: SeatId, id: u64) -> bool {
        self.army
            .as_ref()
            .is_some_and(|a| a.history[seat.0 as usize].contains_key(&id))
    }
    pub(super) fn other_request(&self, seat: SeatId, id: u64) -> bool {
        self.control_conflict(seat, id) || self.civil_request(seat, id)
    }
    pub(super) fn civil_request(&self, seat: SeatId, id: u64) -> bool {
        self.seats[seat.0 as usize].history.contains_key(&id)
            || self.rules_conflict(seat, id)
            || self.people_conflict(seat, id)
            || self.engineering_conflict(seat, id)
            || self
                .accounts
                .as_ref()
                .is_some_and(|a| a.policies[seat.0 as usize].contains_key(&id))
            || self
                .admin
                .queued
                .values()
                .flatten()
                .any(|(s, v)| *s == seat && v.request == id)
    }
    pub(super) fn apply_army(
        &mut self,
        c: &Validated,
        seat: SeatId,
        cmd: SetArmy,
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
        if self.diplomatic_conflict(seat, cmd.request)
            || self.joint_conflict(seat, cmd.request)
            || self.tech_conflict(seat, cmd.request)
            || self.other_request(seat, cmd.request)
        {
            return Ok(reply(Decision::Conflict));
        }
        let mut army = self.army.take().ok_or("army not configured")?;
        let decision = if !self.live(cmd.government) {
            Decision::StaleGovernment
        } else if actor.government != cmd.government
            || !self.admin.choices[seat.0 as usize].is_empty()
        {
            Decision::Unauthorized
        } else {
            army.order(self, c, &cmd).err().unwrap_or(Decision::Applied)
        };
        let receipt = reply(decision);
        army.history[seat.0 as usize].insert(cmd.request, (cmd, receipt));
        self.army = Some(army);
        Ok(receipt)
    }
    pub(super) fn validate_army(&self, c: &Validated) -> Result<()> {
        let Some(a) = &self.army else {
            return if c.army().is_none() {
                Ok(())
            } else {
                Err("missing army state".into())
            };
        };
        let b = c.army().ok_or("unexpected army state")?;
        if a.roster.len() != c.extensions().units.len() || a.history.len() != self.seats.len() {
            return Err("army dimensions".into());
        }
        a.check_battle(self, c)?;
        let mut balance = BTreeMap::new();
        let mut home_balance = BTreeMap::new();
        for (i, u) in a.roster.iter().enumerate() {
            let def = &c.extensions().units[i];
            if u.position.0 as usize >= self.regions.len()
                || u.since > self.next_tick
                || u.organization > 10000
                || u.experience > 10000
                || u.fatigue > 10000
                || u.remainder >= 24
                || u.hq.as_ref().is_some_and(|k| !b.commands.contains_key(k))
                || !b.templates.get(&u.template).is_some_and(|t| u.fits(t))
                || (u.posture == Posture::Garrison
                    && (u.personnel == 0
                        || self.admin.owners[i]
                            != Some(self.regions[u.position.0 as usize].controller)))
            {
                return Err(format!("invalid field unit {}", def.id));
            }
            let region = c
                .geography()
                .unwrap()
                .land
                .binary_search(&def.region)
                .unwrap();
            let key = (&c.scenario().regions[region].controller, &def.loyalty);
            let (p, e) = balance.entry(key).or_insert((0i128, 0i128));
            let prior = *p;
            *p += i128::from(u.personnel) - i128::from(def.personnel);
            *e += i128::from(u.equipment)
                - i128::from(def.equipment)
                - i128::from(u.issued_delta.unwrap_or(0));
            match (&u.model, u.issued_delta, c.technology()) {
                (None, None, None) => {}
                (Some(k), Some(_), Some(t))
                    if t.models
                        .get(k)
                        .is_some_and(|m| m.templates.contains(&u.template)) => {}
                _ => return Err("invalid equipped variant".into()),
            }
            if let Some(b) = &a.battle {
                let (men, gear) = b.units[i].out_of_service();
                *p += men;
                *e += gear;
            }
            if self.people.is_some() {
                *home_balance.entry(&def.region).or_insert(0i128) += *p - prior;
            }
        }
        if balance.values().any(|v| *v != (0, 0)) || home_balance.values().any(|v| *v != 0) {
            return Err("army strength not conserved".into());
        }
        let mut assigned = BTreeSet::new();
        for task in &a.tasks {
            if !a.valid_task(task, self, c) || task.members.iter().any(|id| !assigned.insert(id.0))
            {
                return Err("invalid army task".into());
            }
        }
        for (i, history) in a.history.iter().enumerate() {
            for (&id, (cmd, r)) in history {
                if id == 0
                    || id != cmd.request
                    || id != r.request
                    || r.tick >= self.next_tick
                    || self.tech_conflict(SeatId(i as u32), id)
                    || self.other_request(SeatId(i as u32), id)
                {
                    return Err("invalid army receipt".into());
                }
            }
        }
        Ok(())
    }
}
impl Engine {
    pub fn army_view(&self, seat: SeatId) -> Result<Option<ArmyView>> {
        let g = self
            .state
            .seats
            .get(seat.0 as usize)
            .ok_or("unknown seat")?
            .government;
        Ok(self
            .state
            .army
            .as_ref()
            .map(|a| a.view(&self.state, &self.content, g)))
    }
    pub fn preview_march(
        &self,
        seat: SeatId,
        force: Force,
        to: RegionId,
    ) -> std::result::Result<March, Decision> {
        let projected = self
            .preview_boundary()
            .map_err(|_| Decision::InvalidOrder)?;
        let w = projected.as_ref().unwrap_or(&self.state);
        let g = w
            .seats
            .get(seat.0 as usize)
            .ok_or(Decision::Unauthorized)?
            .government;
        if !w.admin.choices[seat.0 as usize].is_empty() {
            return Err(Decision::Unauthorized);
        }
        let t = w.army.as_ref().ok_or(Decision::InvalidOrder)?.plan(
            w,
            &self.content,
            g,
            &force,
            to,
            false,
        )?;
        let Job::March(m) = t.job else { unreachable!() };
        Ok(m)
    }
    pub fn step_army(&mut self, seat: SeatId, cmd: SetArmy) -> Result<Receipt> {
        self.single(seat, Intent::Army(cmd))
    }
}

impl Army {
    pub(super) fn models(&self) -> impl Iterator<Item = (&str, u64)> {
        self.roster
            .iter()
            .filter_map(|u| Some((u.model.as_deref()?, u.equipment)))
    }
    pub(super) fn loadout(&self, id: UnitId) -> Option<(&str, u64, &str, RegionId)> {
        let u = self.roster.get(id.0 as usize)?;
        Some((u.model.as_deref()?, u.equipment, &u.template, u.position))
    }
    pub(super) fn accepts(&self, c: &Validated, id: UnitId, model: &str, n: u64) -> bool {
        let Some((old, quantity, template, _)) = self.loadout(id) else {
            return false;
        };
        let capacity = self.unit(id).template(c.army().unwrap()).strength().1;
        n > 0
            && n <= capacity
            && self.unit(id).personnel > 0
            && !self.engaged(id)
            && self.task(id).is_none()
            && c.technology()
                .unwrap()
                .models
                .get(model)
                .is_some_and(|m| m.templates.iter().any(|s| s == template))
            && (if old == model {
                n <= capacity - quantity
            } else {
                n == capacity
            })
    }
    pub(super) fn install(&mut self, id: UnitId, model: String, n: u64) -> Result<(String, u64)> {
        let u = &mut self.roster[id.0 as usize];
        let old = u.model.replace(model.clone()).ok_or("missing old model")?;
        let returned = if old == model { 0 } else { u.equipment };
        u.equipment = add(u.equipment - returned, n)?;
        let delta = u.issued_delta.as_mut().ok_or("missing equipment account")?;
        *delta = delta
            .checked_add(n as i64 - returned as i64)
            .ok_or("equipment balance overflow")?;
        Ok((old, returned))
    }
}
impl State {
    pub(super) fn passable(&self, g: GovernmentId, r: RegionId) -> bool {
        let i = r.0 as usize;
        self.regions.get(i).is_some_and(|v| {
            v.controller == g
                || self
                    .diplomacy
                    .as_ref()
                    .is_some_and(|d| d.access(v.controller.slot, g.slot, i, false))
        })
    }
    pub(super) fn restricted(&self, i: usize) -> bool {
        self.diplomacy.as_ref().is_some_and(|d| {
            d.withdrawal(i).is_some()
                || self
                    .admin
                    .owners
                    .get(i)
                    .is_some_and(|g| g.is_some_and(|g| d.grounded(g.slot)))
        })
    }
}
impl Army {
    pub(super) fn on_land(&self, i: usize) -> bool {
        self.roster[i].personnel > 0 && !self.roster[i].embarked
    }
}
