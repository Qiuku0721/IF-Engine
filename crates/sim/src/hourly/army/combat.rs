//! Land combat. Allocation and damage use the same immutable pre-loss roster.
//! Positions, stocks and clocks remain in the hourly transaction.
use super::super::diplomacy::WarStatus;
use super::*;
use crate::{allocate, rules::damage};
use game_content::battle::{BattleBook, Stores};
use rayon::prelude::*;

const HOSPITAL: u64 = 14 * 24;
const BP: u64 = 10_000;
const DEN: u64 = 24 * BP;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Site {
    Land(u32),
    Edge(u32, u32),
}
impl Site {
    fn edge(a: u32, b: u32) -> Self {
        Self::Edge(a.min(b), a.max(b))
    }
    fn region(self) -> usize {
        match self {
            Self::Land(i) | Self::Edge(i, _) => i as usize,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Movement {
    pub government: GovernmentId,
    pub to: RegionId,
    pub depart: u64,
    pub distance: u64,
    pub progress: u64,
    pub speed: u64,
    pub retreat: bool,
    pub leader: UnitId,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Engagement {
    pub site: Site,
    pub joined: u64,
    pub ready: u64,
    pub committed: u64,
    pub defending: bool,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Losses {
    pub dead: u64,
    pub wounded: u64,
    pub recovered: u64,
    pub pool: u64,
    pub prisoners: u64,
    pub repair: u64,
    pub destroyed: u64,
    pub seized: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub returned_equipment: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment_holder: Option<GovernmentId>,
    pub captor: Option<GovernmentId>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Occupation {
    pub region: RegionId,
    pub previous: GovernmentId,
    pub controller: GovernmentId,
    pub tick: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Status {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) delegate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seized_model: Option<String>,
    movement: Option<Movement>,
    contact: Option<Engagement>,
    loss: Losses,
    hospital: BTreeMap<u64, u64>,
    trapped: u8,
    stores: Stores,
    fraction: Stores,
    pub(super) satisfaction: [u16; 3],
    used: Stores,
    abandoned: Stores,
    interrupted: Stores,
    hit: u64,
    engaged_last: bool,
    coordination: Option<UnitId>,
}
impl Status {
    pub(super) fn can_rest(&self) -> bool {
        self.movement.is_none()
            && self.contact.is_none()
            && !self.engaged_last
            && self.satisfaction.iter().all(|&q| q >= 8000)
    }
    pub(super) fn out_of_service(&self) -> (i128, i128) {
        let l = &self.loss;
        (
            i128::from(l.dead)
                + i128::from(l.wounded)
                + i128::from(l.pool)
                + i128::from(l.prisoners),
            i128::from(l.destroyed)
                + i128::from(l.repair)
                + i128::from(l.seized)
                + i128::from(l.returned_equipment),
        )
    }
    fn mobile(&self) -> bool {
        self.movement
            .as_ref()
            .is_some_and(|m| m.retreat || m.progress > 0)
    }
    fn consume(&mut self, rates: Stores, u: &FieldUnit, t: &Template) {
        let (n, e) = t.strength();
        let ratios = [
            u.personnel * BP / n,
            BP,
            (u.equipment * BP).checked_div(e).unwrap_or(0),
        ];
        for k in 0..3 {
            let daily = rates[k] * ratios[k];
            let total = self.fraction[k] + daily;
            let need = total / DEN;
            self.fraction[k] = total % DEN;
            let got = self.stores[k].min(need);
            self.satisfaction[k] = if daily == 0 {
                10000
            } else if need == 0 {
                if self.stores[k] == 0 { 0 } else { 10000 }
            } else {
                (got * BP / need) as u16
            };
            self.stores[k] -= got;
            self.used[k] += got;
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shipment {
    unit: usize,
    owner: GovernmentId,
    path: Vec<RegionId>,
    arrive: u64,
    goods: Stores,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Theater {
    sides: [u32; 2],
    pub(super) units: Vec<Status>,
    decisions: Vec<Occupation>,
    depots: BTreeMap<u32, [u64; 2]>,
    transit: Vec<Shipment>,
    drawn: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitReport {
    pub id: UnitId,
    pub movement: Option<Movement>,
    pub contact: Option<Engagement>,
    pub losses: Losses,
    pub trapped: u8,
    pub stores: Stores,
    pub satisfaction: [u16; 3],
    pub used: Stores,
    pub interrupted: Stores,
    pub hit: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Front {
    pub own: RegionId,
    pub enemy: RegionId,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleView {
    pub active: bool,
    pub units: Vec<UnitReport>,
    pub front: Vec<Front>,
    pub occupations: Vec<Occupation>,
    pub depots: Vec<(RegionId, Stores)>,
    pub inbound: Stores,
}
fn add_stores(to: &mut Stores, from: Stores) {
    for k in 0..3 {
        to[k] += from[k];
    }
}
fn side(w: &State, slot: u32) -> GovernmentId {
    GovernmentId {
        slot,
        generation: w.governments[slot as usize].generation,
    }
}
fn open_site(w: &State, c: &Validated, site: Site) -> bool {
    let Some(d) = &w.diplomacy else {
        return active(c.battle().unwrap(), w.next_tick);
    };
    let open = |i: u32| {
        c.scenario()
            .regions
            .get(i as usize)
            .is_some_and(|r| d.open(&r.id))
    };
    match site {
        Site::Land(i) => open(i),
        Site::Edge(a, b) => open(a) && open(b),
    }
}
fn active(r: &BattleBook, t: u64) -> bool {
    (r.start_tick..r.end_tick).contains(&t)
}
fn field(c: &Validated, site: Site) -> &game_content::battle::Ground {
    let map = c.geography().unwrap();
    &c.battle().unwrap().ground[&map.terrain[&map.land[site.region()]]]
}
impl Theater {
    pub(super) fn new(c: &Validated) -> Option<Self> {
        let r = c.battle()?;
        let b = c.army().unwrap();
        let map = c.geography().unwrap();
        let sides = r
            .sides
            .clone()
            .map(|id| c.scenario().countries.binary_search(&id).unwrap() as u32);
        let units = c
            .extensions()
            .units
            .iter()
            .map(|u| Status {
                stores: if u.personnel == 0 {
                    [0; 3]
                } else {
                    r.profiles[&b.postings[&u.id].template].carry
                },
                satisfaction: [10000; 3],
                ..Default::default()
            })
            .collect();
        let depots = r
            .depots
            .iter()
            .map(|(key, d)| (map.land.binary_search(key).unwrap() as u32, *d))
            .collect();
        Some(Self {
            sides,
            units,
            decisions: vec![],
            depots,
            transit: vec![],
            drawn: 0,
        })
    }
    fn coalition(&self, w: &State, slot: u32) -> Option<usize> {
        if let Some(d) = &w.diplomacy {
            return d.current()?.side(slot);
        }
        self.sides.iter().position(|&k| k == slot)
    }
    fn opposed(&self, w: &State, a: GovernmentId, b: GovernmentId) -> bool {
        matches!((self.coalition(w,a.slot),self.coalition(w,b.slot)),(Some(i),Some(j)) if i!=j)
    }
    pub(super) fn view(&self, w: &State, c: &Validated, g: GovernmentId) -> BattleView {
        let open = w.diplomacy.as_ref().map_or_else(
            || active(c.battle().unwrap(), w.next_tick),
            |d| {
                d.current()
                    .is_some_and(|r| r.status == WarStatus::War && r.side(g.slot).is_some())
            },
        );
        let mut front = vec![];
        if open {
            for (i, _) in w
                .regions
                .iter()
                .enumerate()
                .filter(|(_, r)| r.controller == g)
            {
                for &j in c.geography().unwrap().adjacent(i as u32).unwrap() {
                    if self.opposed(w, g, w.regions[j as usize].controller)
                        && open_site(w, c, Site::edge(i as u32, j))
                    {
                        front.push(Front {
                            own: RegionId(i as u32),
                            enemy: RegionId(j),
                        });
                    }
                }
            }
        }
        let units = self
            .units
            .iter()
            .enumerate()
            .filter(|(i, _)| w.admin.owners[*i] == Some(g))
            .map(|(i, u)| UnitReport {
                id: UnitId(i as u32),
                movement: u.movement.clone(),
                contact: u.contact.clone(),
                losses: u.loss.clone(),
                trapped: u.trapped,
                stores: u.stores,
                satisfaction: u.satisfaction,
                used: u.used,
                interrupted: u.interrupted,
                hit: u.hit,
            })
            .collect();
        let depots = self
            .depots
            .iter()
            .filter(|(i, _)| w.regions[**i as usize].controller == g)
            .map(|(&i, d)| {
                (
                    RegionId(i),
                    [w.regions[i as usize].industry.stock, d[0], d[1]],
                )
            })
            .collect();
        let mut inbound = [0; 3];
        for s in self.transit.iter().filter(|s| s.owner == g) {
            add_stores(&mut inbound, s.goods);
        }
        BattleView {
            active: open,
            units,
            front,
            occupations: self.decisions.clone(),
            depots,
            inbound,
        }
    }
    pub(super) fn transfer_stores(&mut self, from: UnitId, to: UnitId, moved: u64, before: u64) {
        for k in 0..3 {
            let share = (u128::from(self.units[from.0 as usize].stores[k]) * u128::from(moved)
                / u128::from(before)) as u64;
            self.units[from.0 as usize].stores[k] -= share;
            self.units[to.0 as usize].stores[k] += share;
        }
    }
    fn deliver(&mut self, w: &State, a: &Army) {
        let mut pending = vec![];
        for s in self.transit.drain(..) {
            if s.path.iter().any(|p| !w.passable(s.owner, *p))
                || w.admin.owners[s.unit] != Some(s.owner)
            {
                add_stores(&mut self.units[s.unit].interrupted, s.goods);
            } else if s.arrive > w.next_tick {
                pending.push(s);
            } else if a.roster[s.unit].personnel > 0
                && s.path.last() == Some(&a.roster[s.unit].position)
                && !self.units[s.unit].mobile()
            {
                add_stores(&mut self.units[s.unit].stores, s.goods);
            } else {
                add_stores(&mut self.units[s.unit].interrupted, s.goods);
            }
        }
        self.transit = pending;
    }
    fn dispatch(&mut self, w: &mut State, c: &Validated, a: &Army) -> Result<()> {
        let r = c.battle().unwrap();
        for (&depot, stock) in &mut self.depots {
            let g = w.regions[depot as usize].controller;
            let mut requests = vec![];
            for (i, u) in a.roster.iter().enumerate() {
                if u.personnel == 0
                    || u.embarked
                    || w.admin.owners[i] != Some(g)
                    || self.units[i].mobile()
                    || !w.passable(g, u.position)
                    || w.restricted(i)
                {
                    continue;
                }
                let mut path = vec![RegionId(depot)];
                let mut arrive = w.next_tick + 1;
                if u.position != RegionId(depot) {
                    let Some(legs) = route(c, w, g, RegionId(depot), u.position, 16, w.next_tick)
                    else {
                        continue;
                    };
                    for l in legs {
                        path.push(l.to);
                        arrive = l.arrive;
                    }
                }
                // Do not reserve local stock for a delivery outside the campaign.
                if arrive >= u64::from(c.scenario().days) * 24 {
                    continue;
                }
                let mut have = self.units[i].stores;
                for s in self.transit.iter().filter(|s| s.unit == i) {
                    add_stores(&mut have, s.goods);
                }
                let carry = r.profiles[&u.template].carry;
                let goods = std::array::from_fn(|k| carry[k].saturating_sub(have[k]));
                if goods != [0; 3] {
                    requests.push(Shipment {
                        unit: i,
                        owner: g,
                        path,
                        arrive,
                        goods,
                    });
                }
            }
            let food = &mut w.regions[depot as usize].industry.stock;
            for (k, available) in [*food, stock[0], stock[1]].into_iter().enumerate() {
                let demand = requests.iter().map(|s| s.goods[k]).collect::<Vec<_>>();
                let awards = allocate(available, &demand)?;
                for (s, n) in requests.iter_mut().zip(awards) {
                    s.goods[k] = n;
                }
            }
            let weights = requests
                .iter()
                .map(|s| s.goods.iter().sum())
                .collect::<Vec<_>>();
            for (mut s, n) in requests
                .into_iter()
                .zip(allocate(u64::from(r.delivery_limit), &weights)?)
            {
                if n == 0 {
                    continue;
                }
                s.goods = allocate(n, &s.goods)?.try_into().unwrap();
                *food -= s.goods[0];
                if let Some(accounts) = &mut w.accounts {
                    let site = accounts.sites[depot as usize]
                        .last
                        .as_mut()
                        .ok_or("missing depot ledger")?;
                    let flow = site
                        .flows
                        .get_mut(&c.extensions().economy.as_ref().unwrap().primary)
                        .ok_or("missing ration ledger")?;
                    flow.shipped = add(flow.shipped, s.goods[0])?;
                    flow.closing = flow
                        .closing
                        .checked_sub(s.goods[0])
                        .ok_or("depot ledger underflow")?;
                }
                self.drawn = add(self.drawn, s.goods[0])?;
                stock[0] -= s.goods[1];
                stock[1] -= s.goods[2];
                self.transit.push(s);
            }
        }
        Ok(())
    }
}
impl Army {
    pub(in crate::hourly) fn home_deaths(&self, c: &Validated, counts: &mut [u64]) -> Result<()> {
        if let Some(b) = &self.battle {
            for (s, u) in b.units.iter().zip(&c.extensions().units) {
                let i = c
                    .scenario()
                    .regions
                    .binary_search_by(|r| r.id.cmp(&u.region))
                    .unwrap();
                counts[i] = add(counts[i], s.loss.dead)?;
            }
        }
        Ok(())
    }
    pub(super) fn engaged(&self, id: UnitId) -> bool {
        if self.unit(id).embarked {
            return true;
        }
        self.battle.as_ref().is_some_and(|b| {
            let s = &b.units[id.0 as usize];
            s.movement.is_some()
                || s.contact.is_some()
                || s.loss.prisoners > 0
                || s.loss.equipment_holder.is_some()
        })
    }
    pub(super) fn attack(
        &mut self,
        w: &State,
        c: &Validated,
        g: GovernmentId,
        force: &Force,
        to: RegionId,
    ) -> std::result::Result<(), Decision> {
        let b = self.battle.as_ref().ok_or(Decision::InvalidOrder)?;
        let rules = c.battle().unwrap();

        if !open_site(w, c, Site::Land(to.0))
            || w.regions
                .get(to.0 as usize)
                .is_none_or(|x| !b.opposed(w, g, x.controller))
        {
            return Err(Decision::Unauthorized);
        }
        let book = c.army().unwrap();
        let ids = self.members(w, book, g, force);
        let (leader, speed) = self.stats(book, &ids).ok_or(Decision::Unauthorized)?;
        let from = self.unit(leader).position;
        if w.regions[from.0 as usize].controller != g || !open_site(w, c, Site::Land(from.0)) {
            return Err(Decision::Unauthorized);
        }
        if ids.iter().any(|&id| self.unit(id).position != from) {
            return Err(Decision::NotTogether);
        }
        if ids.iter().any(|&id| {
            self.engaged(id) || self.task(id).is_some() || self.unit(id).organization < 1000
        }) {
            return Err(Decision::Busy);
        }
        let (_, km, bp) = edges(c, from)
            .into_iter()
            .find(|e| e.0 == to)
            .ok_or(Decision::NoRoute)?;
        let depart = w.next_tick
            + u64::from(
                scale(self.unit(leader).template(book).strength().0)
                    .unwrap()
                    .muster_hours,
            );
        if depart + duration(km, speed, bp)
            > if w.diplomacy.is_some() {
                u64::from(c.scenario().days) * 24
            } else {
                rules.end_tick
            }
        {
            return Err(Decision::TooLate);
        }
        let movement = Movement {
            government: g,
            to,
            depart,
            distance: u64::from(km) * BP,
            progress: 0,
            speed: u64::from(speed) * u64::from(bp),
            retreat: false,
            leader,
        };
        for id in ids {
            let i = id.0 as usize;
            self.roster[i].post(Posture::Ready, w.next_tick);
            let s = &mut self.battle.as_mut().unwrap().units[i];
            s.movement = Some(movement.clone());
            s.coordination = Some(leader);
        }
        Ok(())
    }
    pub(super) fn withdraw(
        &mut self,
        w: &State,
        c: &Validated,
        id: UnitId,
    ) -> std::result::Result<(), Decision> {
        if self.task(id).is_some() {
            return Err(Decision::Busy);
        }
        let b = self.battle.as_mut().ok_or(Decision::InvalidOrder)?;
        let i = id.0 as usize;
        let s = &b.units[i];
        if self.roster[i].embarked
            || self.roster[i].personnel == 0
            || s.contact.is_none()
                && s.movement.is_none()
                && w.admin.owners[i]
                    == Some(w.regions[self.roster[i].position.0 as usize].controller)
            || s.movement.as_ref().is_some_and(|m| m.retreat)
        {
            return Err(Decision::InvalidOrder);
        }
        if !b.escape(&mut self.roster, w, c, i, w.next_tick) {
            return Err(Decision::NoRoute);
        }
        Ok(())
    }
    pub(in crate::hourly) fn has_battle(&self) -> bool {
        self.battle.is_some()
    }
    pub(in crate::hourly) fn battle_arrivals(&mut self, w: &State, c: &Validated) -> Result<()> {
        let Some(mut b) = self.battle.take() else {
            return self.hour(w, c);
        };
        b.deliver(w, self);
        b.prepare(self, w, c)?;
        self.battle = Some(b);
        self.hour(w, c)
    }
    pub(in crate::hourly) fn battle_activity(
        &mut self,
        w: &State,
        c: &Validated,
        mode: crate::Execution,
    ) -> Result<Vec<Round>> {
        let Some(mut b) = self.battle.take() else {
            return Ok(vec![]);
        };
        let rounds = b.activity(self, w, c, mode)?;
        self.battle = Some(b);
        Ok(rounds)
    }
    pub(in crate::hourly) fn battle_results(
        &mut self,
        w: &mut State,
        c: &Validated,
        rounds: Vec<Round>,
    ) -> Result<()> {
        let Some(mut b) = self.battle.take() else {
            return Ok(());
        };
        b.results(self, w, c, rounds)?;
        self.battle = Some(b);
        Ok(())
    }
    pub(in crate::hourly) fn resupply(&mut self, w: &mut State, c: &Validated) -> Result<()> {
        if let Some(mut b) = self.battle.take() {
            let total = |s: &State, drawn: u64| {
                s.regions
                    .iter()
                    .fold(u128::from(drawn), |n, r| n + u128::from(r.industry.stock))
            };
            let opening = total(w, b.drawn);
            b.dispatch(w, c, self)?;
            if total(w, b.drawn) != opening {
                return Err("army ration transfer imbalance".into());
            }
            self.battle = Some(b);
        }
        Ok(())
    }
}

impl Theater {
    fn escape(
        &mut self,
        roster: &mut [FieldUnit],
        w: &State,
        c: &Validated,
        i: usize,
        depart: u64,
    ) -> bool {
        let Some(g) = w.admin.owners[i] else {
            return false;
        };
        let u = &roster[i];
        let s = &self.units[i];
        let origin = u.position;
        let kph = u64::from(u.template(c.army().unwrap()).speed_kmh);
        let velocity = |bp: u16| {
            if s.satisfaction[2] < 10000 {
                BP
            } else {
                kph * u64::from(bp) * 125 / 100
            }
        };
        let back = s
            .movement
            .as_ref()
            .filter(|m| !m.retreat && w.regions[origin.0 as usize].controller == g);
        let (to, distance, speed) = if let Some(m) = back {
            (origin, m.progress.max(1), velocity(10000))
        } else {
            let best = edges(c, origin)
                .into_iter()
                .filter(|&(id, _, _)| {
                    w.regions[id.0 as usize].controller == g
                        && !self.units.iter().enumerate().any(|(j, v)| {
                            roster[j].personnel > 0
                                && roster[j].position == id
                                && w.admin.owners[j] != Some(g)
                                && !v.movement.as_ref().is_some_and(|m| m.retreat)
                        })
                })
                .map(|(id, n, bp)| (id, u64::from(n) * BP, velocity(bp)))
                .min_by_key(|(id, d, v)| (d.div_ceil(*v), id.0));
            let Some(v) = best else { return false };
            v
        };
        let s = &mut self.units[i];
        s.movement = Some(Movement {
            government: g,
            to,
            depart,
            distance,
            progress: 0,
            speed,
            retreat: true,
            leader: UnitId(i as u32),
        });
        s.contact = None;
        s.coordination = None;
        s.trapped = 0;
        roster[i].post(Posture::Ready, depart);
        true
    }
    fn prepare(&mut self, a: &mut Army, w: &State, c: &Validated) -> Result<()> {
        let now = w.next_tick;
        let rules = c.battle().unwrap();

        let mut delta = vec![0; self.units.len()];
        for (i, (s, u)) in self.units.iter_mut().zip(&mut a.roster).enumerate() {
            let open = open_site(w, c, Site::Land(u.position.0))
                && s.movement
                    .as_ref()
                    .is_none_or(|m| open_site(w, c, Site::Land(m.to.0)))
                && !w.restricted(i);
            s.hit = 0;
            s.engaged_last = s.contact.is_some() || s.movement.is_some();
            if let Some(n) = s.hospital.remove(&(now + 1)) {
                let room = u.template(c.army().unwrap()).strength().0 - u.personnel;
                let reorganizing = a.tasks.iter().any(|t| {
                    !matches!(t.job, Job::March(_)) && t.members.contains(&UnitId(i as u32))
                });
                let returned = if u.personnel == 0 || w.admin.owners[i].is_none() || reorganizing {
                    0
                } else {
                    room.min(n)
                };
                u.personnel += returned;
                s.loss.wounded -= n;
                s.loss.recovered += returned;
                s.loss.pool += n - returned;
            }
            if let Some(m) = s.movement.as_mut()
                && !m.retreat
                && !open
                && m.progress > 0
            {
                m.retreat = true;
                m.depart = now;
                m.distance = m.progress;
                m.progress = 0;
                m.to = u.position;
                m.leader = UnitId(i as u32);
                s.coordination = None;
            }
            if s.movement
                .as_ref()
                .is_some_and(|m| w.admin.owners[i] != Some(m.government) || (!m.retreat && !open))
            {
                s.movement = None;
                s.coordination = None;
            }
            if !open
                || w.admin.owners[i].is_none_or(|g| {
                    w.diplomacy.as_ref().map_or_else(
                        || !self.sides.contains(&g.slot),
                        |d| d.current().is_none_or(|r| r.side(g.slot).is_none()),
                    )
                })
            {
                s.contact = None;
                s.trapped = 0;
            }
            if u.personnel == 0 || w.admin.owners[i].is_none() {
                continue;
            }
            let p = &rules.profiles[&u.template];
            let moving = s.movement.as_ref().is_some_and(|m| m.depart <= now)
                || a.tasks.iter().any(|t| {
                    let Job::March(m) = &t.job else { return false };
                    t.members.contains(&UnitId(i as u32))
                        && m.legs.iter().any(|l| l.depart <= now && now < l.arrive)
                });
            let demand = if s.contact.is_some() {
                p.fight
            } else if moving {
                p.travel
            } else {
                p.idle
            };
            s.consume(demand, u, u.template(c.army().unwrap()));
            if let Some(m) = &s.movement
                && m.depart <= now
            {
                let speed = m.speed * u64::from(s.satisfaction[2]) / BP;
                delta[i] = if m.retreat { speed.max(BP) } else { speed };
            }
        }
        // The slowest supplied member constrains one joint advance.
        let mut speeds = BTreeMap::new();
        for (i, s) in self.units.iter().enumerate() {
            if let Some(m) = &s.movement
                && !m.retreat
            {
                let v = speeds
                    .entry((m.leader.0, m.depart, m.to.0))
                    .or_insert(delta[i]);
                *v = (*v).min(delta[i]);
            }
        }
        let mut paths: BTreeMap<Site, [Vec<usize>; 2]> = BTreeMap::new();
        for (i, s) in self.units.iter().enumerate() {
            if let Some(m) = &s.movement
                && !m.retreat
                && m.depart <= now
            {
                delta[i] = speeds[&(m.leader.0, m.depart, m.to.0)];
                let x = a.roster[i].position.0;
                paths.entry(Site::edge(x, m.to.0)).or_default()[usize::from(x > m.to.0)].push(i);
            }
        }
        let mut stopped = vec![false; self.units.len()];
        for (site, along) in paths {
            if along.iter().any(Vec::is_empty) {
                continue;
            }
            let lead = along.each_ref().map(|ids| {
                *ids.iter()
                    .max_by_key(|&&i| {
                        let m = self.units[i].movement.as_ref().unwrap();
                        (m.progress + delta[i]) * 1_000_000 / m.distance
                    })
                    .unwrap()
            });
            let [i, j] = lead;
            if !self.opposed(w, w.admin.owners[i].unwrap(), w.admin.owners[j].unwrap()) {
                continue;
            }
            // Compare sums of rational distances by cross multiplication.
            // Rounding each side separately can delay an exact meeting by one tick.
            let left = self.units[i].movement.as_ref().unwrap();
            let right = self.units[j].movement.as_ref().unwrap();
            let (d, e) = (u128::from(left.distance), u128::from(right.distance));
            let (p, q) = (u128::from(left.progress), u128::from(right.progress));
            let (dp, dq) = (u128::from(delta[i]), u128::from(delta[j]));
            let gap = (d * e).saturating_sub(p * e + q * d);
            let closing = dp * e + dq * d;
            let locked = self.units[i]
                .contact
                .as_ref()
                .is_some_and(|x| x.site == site);
            if gap > closing && !locked {
                continue;
            }
            let at = if locked {
                [p, q]
            } else {
                [p + gap * dp / closing.max(1), q + gap * dq / closing.max(1)]
            };
            for (ids, limit) in along.iter().zip(at) {
                for &n in ids {
                    let m = self.units[n].movement.as_mut().unwrap();
                    let target = (limit as u64).min(m.distance - 1);
                    if m.progress + delta[n] >= target || lead.contains(&n) {
                        m.progress = target;
                        stopped[n] = true;
                    }
                }
            }
        }
        for (i, s) in self.units.iter_mut().enumerate() {
            let Some(m) = &mut s.movement else { continue };
            if stopped[i] || m.depart > now {
                continue;
            }
            let u = &mut a.roster[i];
            if m.retreat
                && w.regions[m.to.0 as usize].controller != m.government
                && w.diplomacy
                    .as_ref()
                    .is_none_or(|d| d.withdrawal(i).is_none())
            {
                s.movement = None;
                continue;
            }
            if delta[i] > 0 {
                u.fatigue = (u.fatigue + 30).min(10000);
            }
            m.progress += delta[i];
            if m.progress >= m.distance {
                u.position = m.to;
                u.since = now + 1;
                s.movement = None;
            }
        }
        let mut landing = BTreeSet::new();
        for (i, u) in a.roster.iter().enumerate() {
            if u.personnel > 0
                && !u.embarked
                && w.admin.owners[i].is_some_and(|g| {
                    self.opposed(w, g, w.regions[u.position.0 as usize].controller)
                        && open_site(w, c, Site::Land(u.position.0))
                })
                && !self.units[i].mobile()
            {
                landing.insert(u.position.0);
            }
        }
        if !landing.is_empty() {
            a.tasks.retain(|t| {
                !t.members
                    .iter()
                    .any(|id| landing.contains(&a.roster[id.0 as usize].position.0))
            });
        }
        for (i, &stop) in stopped.iter().enumerate() {
            if !stop
                && self.units[i]
                    .contact
                    .as_ref()
                    .is_some_and(|x| matches!(x.site, Site::Edge(..)))
            {
                self.units[i].contact = None;
                self.units[i].trapped = 0;
            }
        }
        for (i, _) in stopped.into_iter().enumerate().filter(|(_, v)| *v) {
            let site = Site::edge(
                a.roster[i].position.0,
                self.units[i].movement.as_ref().unwrap().to.0,
            );
            self.join(a, c, i, site, now, false);
        }
        Ok(())
    }
    fn join(&mut self, a: &Army, c: &Validated, i: usize, site: Site, now: u64, defending: bool) {
        let s = &mut self.units[i];
        if s.contact.as_ref().is_none_or(|v| v.site != site) {
            let leader = s
                .coordination
                .filter(|id| a.unit(*id).personnel > 0)
                .unwrap_or(UnitId(i as u32));
            let size = a.unit(leader).template(c.army().unwrap()).strength().0;
            let delay = scale(size).unwrap().deploy_hours;
            s.contact = Some(Engagement {
                site,
                joined: now,
                ready: now + u64::from(delay),
                committed: 0,
                defending,
            });
            s.trapped = 0;
        }
    }
    fn activity(
        &mut self,
        a: &mut Army,
        w: &State,
        c: &Validated,
        mode: crate::Execution,
    ) -> Result<Vec<Round>> {
        if w.diplomacy.is_none() && !active(c.battle().unwrap(), w.next_tick) {
            return Ok(vec![]);
        }
        let mut groups: BTreeMap<Site, [Vec<usize>; 2]> = BTreeMap::new();
        for (i, u) in a.roster.iter().enumerate() {
            if u.personnel == 0 || u.embarked {
                continue;
            }
            let Some(k) = w.admin.owners[i].and_then(|g| self.coalition(w, g.slot)) else {
                continue;
            };
            let s = &self.units[i];
            let site = match &s.contact {
                Some(x) if matches!(x.site, Site::Edge(..)) => x.site,
                _ if s.mobile() => continue,
                _ => Site::Land(u.position.0),
            };
            if !open_site(w, c, site) || w.restricted(i) {
                continue;
            }
            groups.entry(site).or_default()[k].push(i);
        }
        groups.retain(|_, s| !s[0].is_empty() && !s[1].is_empty());
        for s in &mut self.units {
            if s.contact
                .as_ref()
                .is_some_and(|x| !groups.contains_key(&x.site))
            {
                s.contact = None;
                s.trapped = 0;
            }
        }
        for (&site, forces) in &mut groups {
            for ids in forces {
                let mut remaining = u64::from(field(c, site).capacity);
                for &i in ids.iter() {
                    let u = &a.roster[i];
                    let defender = matches!(site, Site::Land(_))
                        && w.admin.owners[i] == Some(w.regions[u.position.0 as usize].controller);
                    if matches!(site, Site::Land(_)) {
                        self.units[i].movement = None;
                    }
                    self.join(a, c, i, site, w.next_tick, defender);
                }
                ids.sort_by_key(|&i| {
                    let x = self.units[i].contact.as_ref().unwrap();
                    (
                        !x.defending,
                        a.roster[i].posture == Posture::Reserve,
                        x.joined,
                        i,
                    )
                });
                for &i in ids.iter() {
                    let x = self.units[i].contact.as_mut().unwrap();
                    let u = &a.roster[i];
                    x.committed = if x.ready <= w.next_tick && u.organization >= 1000 {
                        remaining.min(u.personnel)
                    } else {
                        0
                    };
                    remaining -= x.committed;
                }
            }
        }
        let fights = groups.into_iter().collect::<Vec<_>>();
        let run = |(site, ids): &(Site, [Vec<usize>; 2])| self.evaluate(a, c, *site, ids, w);
        match mode {
            crate::Execution::Serial => fights.iter().map(run).collect(),
            crate::Execution::Parallel => fights.par_iter().map(run).collect(),
        }
    }
}

#[derive(Debug)]
pub(in crate::hourly) struct Round {
    site: Site,
    forces: [Vec<usize>; 2],
    hits: [u64; 2],
}

// Divide only after all factors, including the partial frontage share.
fn points(base: u32, factors: &[u64], men: u64, total: u64) -> u64 {
    let p = factors
        .iter()
        .fold(u128::from(base), |p, &f| p * u128::from(f));
    let den = 10000u128.pow(factors.len() as u32);
    let n = u128::from(men);
    ((p / den * n + p % den * n / den) / u128::from(total)) as u64
}
fn jitter(seed: u64, tick: u64, site: Site, dir: usize) -> u16 {
    let mut counter = 0;
    loop {
        let key = serde_json::to_vec(&("land-10", seed, tick, site, dir, counter)).unwrap();
        let x = u32::from_le_bytes(blake3::hash(&key).as_bytes()[..4].try_into().unwrap());
        if x < u32::MAX - u32::MAX % 2001 {
            return (9000 + x % 2001) as u16;
        }
        counter += 1;
    }
}
fn apportion(total: u64, weights: &[u64]) -> Result<Vec<u64>> {
    let sum = weights.iter().sum::<u64>();
    if sum == 0 {
        return Ok(vec![0; weights.len()]);
    }
    let mut shares = allocate(total % sum, weights)?;
    for (v, n) in shares.iter_mut().zip(weights) {
        *v += total / sum * n;
    }
    Ok(shares)
}
impl Theater {
    fn evaluate(
        &self,
        a: &Army,
        c: &Validated,
        site: Site,
        forces: &[Vec<usize>; 2],
        w: &State,
    ) -> Result<Round> {
        let tick = w.next_tick;
        let book = c.army().unwrap();
        let rules = c.battle().unwrap();
        let terrain = field(c, site);
        let mut power = [(0, 0, 0); 2];
        for (dir, ids) in forces.iter().enumerate() {
            for &i in ids {
                let s = &self.units[i];
                let u = &a.roster[i];
                let n = s.contact.as_ref().unwrap().committed;
                if n == 0 {
                    continue;
                }
                let (cap, eq) = u.template(book).strength();
                let strength =
                    (u.personnel * BP / cap).min((u.equipment * BP).checked_div(eq).unwrap_or(BP));
                let x = 8000 + u64::from(u.experience) / 2;
                let t = BP - u64::from(u.fatigue) / 2;
                let o = 5000 + u64::from(u.organization) / 2;
                let q = 2500 + 3 * u64::from(*s.satisfaction.iter().min().unwrap()) / 4;
                let leader = s
                    .coordination
                    .filter(|id| {
                        ids.contains(&(id.0 as usize))
                            && self.units[id.0 as usize]
                                .contact
                                .as_ref()
                                .unwrap()
                                .committed
                                > 0
                    })
                    .unwrap_or(UnitId(i as u32));
                let coord =
                    u64::from(scale(a.unit(leader).template(book).strength().0)?.coordination_bp);
                let p = &rules.profiles[&u.template];
                let model = u
                    .model
                    .as_ref()
                    .and_then(|key| c.technology()?.models.get(key));
                power[dir].0 += points(
                    model.map_or(p.fire, |m| m.effective(p.fire, m.fire_bp)),
                    &[strength, x, t, o, q, coord, terrain.fire_bp.into()],
                    n,
                    u.personnel,
                );
                power[dir].1 += points(
                    model.map_or(p.defense, |m| m.effective(p.defense, m.defense_bp)),
                    &[strength, x, t, q, terrain.defense_bp.into()],
                    n,
                    u.personnel,
                );
                power[dir].2 += n;
            }
        }
        if let Some(j) = &w.joint
            && let Site::Land(region) = site
        {
            for (k, side_power) in power.iter_mut().enumerate() {
                if side_power.2 > 0 {
                    side_power.0 = add(
                        side_power.0,
                        if let Some(r) = w.diplomacy.as_ref().and_then(|d| d.current()) {
                            r.members
                                .iter()
                                .filter(|m| m.side as usize == k)
                                .map(|m| {
                                    j.fire_support(side(w, m.government.slot), region as usize)
                                })
                                .sum()
                        } else {
                            j.fire_support(side(w, self.sides[k]), region as usize)
                        },
                    )?;
                }
            }
        }
        let mut hits = [0; 2];
        for i in 0..2 {
            if power[i].2 > 0 && power[1 - i].2 > 0 {
                hits[i] = damage(
                    power[1 - i].0,
                    power[i].1,
                    jitter(c.scenario().seed, tick, site, 1 - i),
                    power[i].2,
                )?
                .hit;
            }
        }
        Ok(Round {
            site,
            forces: forces.clone(),
            hits,
        })
    }
    fn apply_hits(
        &mut self,
        a: &mut Army,
        c: &Validated,
        ids: &[usize],
        hit: u64,
        end: u64,
    ) -> Result<()> {
        let weights = ids
            .iter()
            .map(|&i| self.units[i].contact.as_ref().unwrap().committed)
            .collect::<Vec<_>>();
        let total = weights.iter().sum::<u64>();
        if total == 0 {
            return Ok(());
        }
        let removed = allocate(hit / 10, &weights)?;
        let dead = allocate(removed.iter().sum::<u64>() * 30 / 100, &removed)?;
        let org = apportion((hit * BP / total).min(3000), &weights)?;
        let received = apportion(hit, &weights)?;
        for (j, &i) in ids.iter().enumerate() {
            if weights[j] == 0 {
                continue;
            }
            let u = &mut a.roster[i];
            let s = &mut self.units[i];
            let (cap, eq) = u.template(c.army().unwrap()).strength();
            let deployed = u.equipment * weights[j] / u.personnel;
            let mut gear = (removed[j] * (eq * 1000 / cap) / 1000).min(deployed);
            u.personnel -= removed[j];
            if u.personnel == 0 {
                gear = u.equipment;
                u.post(Posture::Ready, end);
            }
            u.equipment -= gear;
            let repair = gear * 70 / 100;
            s.loss.repair += repair;
            s.loss.destroyed += gear - repair;
            s.loss.dead += dead[j];
            let wounded = removed[j] - dead[j];
            if wounded > 0 {
                s.loss.wounded += wounded;
                *s.hospital.entry(end + HOSPITAL).or_default() += wounded;
            }
            s.hit = received[j];
            u.organization = u.organization.saturating_sub(org[j] as u16);
            u.fatigue = (u.fatigue + 100).min(10000);
        }
        Ok(())
    }
    fn clear_unit(&mut self, u: &mut FieldUnit, i: usize, captor: Option<GovernmentId>, end: u64) {
        let s = &mut self.units[i];
        if let Some(g) = captor {
            s.loss.captor = Some(g);
            s.loss.prisoners += u.personnel;
            s.loss.seized += u.equipment;
        }
        add_stores(&mut s.abandoned, s.stores);
        s.stores = [0; 3];
        u.personnel = 0;
        u.equipment = 0;
        u.post(Posture::Ready, end);
        s.contact = None;
        s.movement = None;
        s.coordination = None;
        s.trapped = 0;
    }
    fn results(
        &mut self,
        a: &mut Army,
        w: &mut State,
        c: &Validated,
        rounds: Vec<Round>,
    ) -> Result<()> {
        let end = w.next_tick + 1;
        for r in &rounds {
            for dir in 0..2 {
                self.apply_hits(a, c, &r.forces[dir], r.hits[dir], end)?;
            }
        }
        let mut withdraw = vec![];
        for r in &rounds {
            for dir in 0..2 {
                for &i in &r.forces[dir] {
                    let u = &mut a.roster[i];
                    if u.personnel == 0 {
                        self.clear_unit(u, i, None, end);
                    } else if u.organization < 1000 {
                        withdraw.push((i, w.admin.owners[r.forces[1 - dir][0]].unwrap()));
                    } else {
                        self.units[i].trapped = 0;
                    }
                }
            }
        }
        for (i, enemy) in withdraw {
            if !self.escape(&mut a.roster, w, c, i, end) {
                self.units[i].trapped += 1;
                if self.units[i].trapped >= 3 {
                    self.clear_unit(&mut a.roster[i], i, Some(enemy), end);
                }
            }
        }
        for r in &rounds {
            if r.forces.iter().any(|ids| {
                ids.iter().all(|&i| {
                    self.units[i]
                        .contact
                        .as_ref()
                        .is_none_or(|x| x.site != r.site)
                })
            }) {
                for &i in r.forces.iter().flatten() {
                    let s = &mut self.units[i];
                    s.contact = None;
                    s.trapped = 0;
                }
            }
        }
        if w.diplomacy.is_some() || active(c.battle().unwrap(), w.next_tick) {
            let mut present = BTreeMap::<u32, [Option<GovernmentId>; 2]>::new();
            for (i, u) in a.roster.iter().enumerate() {
                let s = &self.units[i];
                if u.personnel == 0
                    || u.embarked
                    || s.mobile()
                    || !open_site(w, c, Site::Land(u.position.0))
                    || w.restricted(i)
                {
                    continue;
                }
                if let Some(k) = w.admin.owners[i].and_then(|g| self.coalition(w, g.slot)) {
                    let home =
                        Some(w.regions[u.position.0 as usize].controller) == w.admin.owners[i];
                    if home || u.organization >= 1000 {
                        present.entry(u.position.0).or_default()[k]
                            .get_or_insert(w.admin.owners[i].unwrap());
                    }
                }
            }
            for (id, holds) in present {
                if holds[0].is_some() == holds[1].is_some() {
                    continue;
                }
                let g = holds[0].or(holds[1]).unwrap();
                let previous = w.regions[id as usize].controller;
                if !self.opposed(w, g, previous) {
                    continue;
                }
                self.decisions.push(Occupation {
                    region: RegionId(id),
                    previous,
                    controller: g,
                    tick: end,
                });
                w.regions[id as usize].controller = g;
                for (i, u) in a.roster.iter_mut().enumerate() {
                    if u.position.0 == id && w.admin.owners[i] == Some(g) && !self.units[i].mobile()
                    {
                        u.post(Posture::Garrison, end);
                    }
                }
            }
        }
        for (i, s) in self.units.iter_mut().enumerate() {
            if s.movement.is_none() && s.contact.is_none() {
                s.coordination = None;
                s.delegate = None;
            }
            if a.roster[i].posture == Posture::Garrison
                && w.admin.owners[i] != Some(w.regions[a.roster[i].position.0 as usize].controller)
            {
                a.roster[i].post(Posture::Ready, end);
            }
        }
        a.tasks.retain(|t| {
            t.authorized(w, &a.roster)
                && !t
                    .members
                    .iter()
                    .any(|id| self.units[id.0 as usize].contact.is_some())
        });
        Ok(())
    }
}

impl Army {
    pub(in crate::hourly) fn changed_controller(&self, id: usize) -> Option<GovernmentId> {
        self.battle
            .as_ref()?
            .decisions
            .iter()
            .rev()
            .find(|d| d.region.0 as usize == id)
            .map(|d| d.controller)
    }
    pub(super) fn check_battle(&self, w: &State, c: &Validated) -> Result<()> {
        let Some(b) = &self.battle else {
            return if c.battle().is_none() {
                Ok(())
            } else {
                Err("missing land combat state".into())
            };
        };
        let initial = Theater::new(c).ok_or("unexpected land combat state")?;
        let book = c.battle().unwrap();
        if b.sides != initial.sides
            || b.units.len() != self.roster.len()
            || !b.depots.keys().eq(initial.depots.keys())
        {
            return Err("invalid land combat dimensions".into());
        }
        let mut changes = BTreeMap::new();
        let mut last = 0;
        for d in &b.decisions {
            let r = c
                .scenario()
                .regions
                .get(d.region.0 as usize)
                .ok_or("unknown occupation")?;
            let expected = changes
                .entry(d.region.0)
                .or_insert(country(c, &r.controller).0);
            if d.tick == 0
                || d.tick > w.next_tick
                || d.tick < last
                || w.diplomacy.is_none() && !active(book, d.tick - 1)
                || w.governments
                    .get(d.previous.slot as usize)
                    .is_none_or(|v| v.country.0 != *expected)
                || d.previous.slot == d.controller.slot
                || w.diplomacy.is_none() && !b.sides.contains(&d.previous.slot)
                || w.diplomacy.is_none() && !b.sides.contains(&d.controller.slot)
                || [d.previous, d.controller].iter().any(|g| {
                    g.slot as usize >= w.governments.len()
                        || g.generation == 0
                        || g.generation > w.governments[g.slot as usize].generation
                })
            {
                return Err("invalid control history".into());
            }
            last = d.tick;
            *expected = w.governments[d.controller.slot as usize].country.0;
        }
        let valid_region = |r: RegionId| (r.0 as usize) < w.regions.len();
        let mut balance = [i128::from(b.drawn), 0, 0];
        let mut account = |v: Stores, credit: bool| {
            for k in 0..3 {
                balance[k] += if credit {
                    i128::from(v[k])
                } else {
                    -i128::from(v[k])
                };
            }
        };
        for (&i, d) in &b.depots {
            let [ammo, fuel] = initial.depots[&i];
            account([0, ammo, fuel], true);
            account([0, d[0], d[1]], false);
        }
        for s in &b.transit {
            if s.unit >= b.units.len()
                || s.path.is_empty()
                || s.arrive < w.next_tick
                || s.arrive >= u64::from(c.scenario().days) * 24
                || s.arrive > w.next_tick + 100_000_000
                || s.owner.slot as usize >= w.governments.len()
                || !b.depots.contains_key(&s.path[0].0)
                || s.path.iter().any(|&x| !valid_region(x))
                || s.path
                    .windows(2)
                    .any(|p| !edges(c, p[0]).iter().any(|q| q.0 == p[1]))
                || s.goods.iter().map(|&x| u128::from(x)).sum::<u128>()
                    > u128::from(book.delivery_limit)
            {
                return Err("invalid supply shipment".into());
            }
            account(s.goods, false);
        }
        let mut fronts = BTreeMap::<Site, [(usize, u64); 2]>::new();
        for (i, s) in b.units.iter().enumerate() {
            let u = &self.roster[i];
            let l = &s.loss;
            if !valid_region(u.position)
                || !c.army().unwrap().templates.contains_key(&u.template)
                || s.trapped >= 3
                || s.fraction.iter().any(|&x| x >= DEN)
                || s.satisfaction.iter().any(|&v| v > 10000)
                || s.coordination
                    .is_some_and(|id| id.0 as usize >= b.units.len())
                || (s.trapped > 0 && (u.organization >= 1000 || s.contact.is_none()))
                || l.captor.is_some() != (l.prisoners != 0)
                || s.seized_model.is_some()
                    != (c.technology().is_some() && l.equipment_holder.is_some())
                || s.seized_model
                    .as_ref()
                    .is_some_and(|k| c.technology().is_none_or(|t| !t.models.contains_key(k)))
                || l.equipment_holder.is_some_and(|g| {
                    l.seized == 0
                        || w.diplomacy.is_none()
                        || w.governments
                            .get(g.slot as usize)
                            .is_none_or(|v| g.generation == 0 || g.generation > v.generation)
                })
                || w.diplomacy.is_none() && (l.returned_equipment != 0 || s.delegate.is_some())
                || l.captor.is_some_and(|g| {
                    g.slot as usize >= w.governments.len()
                        || w.diplomacy.is_none() && !b.sides.contains(&g.slot)
                        || g.generation == 0
                        || g.generation > w.governments[g.slot as usize].generation
                        || u.personnel != 0
                        || w.admin.owners[i].is_some_and(|owner| owner.slot == g.slot)
                })
                || s.hospital
                    .iter()
                    .any(|(&due, &n)| due <= w.next_tick || due > w.next_tick + HOSPITAL || n == 0)
                || s.hospital.values().map(|&v| u128::from(v)).sum::<u128>()
                    != u128::from(l.wounded)
            {
                return Err("invalid casualty or supply record".into());
            }
            if let Some(m) = &s.movement
                && (!valid_region(m.to)
                    || !m.retreat
                        && (b.coalition(w, m.government.slot).is_none()
                            || s.coordination != Some(m.leader))
                    || m.retreat && (m.leader.0 as usize != i || s.contact.is_some())
                    || m.depart >= w.next_tick && m.progress != 0
                    || m.progress >= m.distance
                    || m.distance > 100000 * BP
                    || m.speed == 0
                    || m.speed > 12_500_000
                    || m.leader.0 as usize >= b.units.len()
                    || u.personnel == 0
                    || w.admin.owners[i] != Some(m.government)
                    || m.depart > w.next_tick + 6
                    || (m.to != u.position
                        && !edges(c, u.position)
                            .iter()
                            .any(|&(to, n, _)| to == m.to && m.distance == u64::from(n) * BP))
                    || (m.to == u.position && !m.retreat)
                    || self.task(UnitId(i as u32)).is_some())
            {
                return Err("invalid combat movement".into());
            }
            if let Some(x) = &s.contact {
                let bad_site = match x.site {
                    Site::Land(k) => k != u.position.0 || s.movement.is_some(),
                    Site::Edge(a, z) => {
                        a >= z
                            || s.movement.as_ref().is_none_or(|m| {
                                m.retreat || x.site != Site::edge(u.position.0, m.to.0)
                            })
                    }
                };
                if bad_site
                    || u.personnel == 0
                    || x.joined >= w.next_tick
                    || x.ready < x.joined + 2
                    || x.ready > x.joined + 6
                    || x.committed > u.template(c.army().unwrap()).strength().0
                    || if w.diplomacy.is_some() {
                        !open_site(w, c, x.site)
                    } else {
                        !active(book, w.next_tick - 1)
                    }
                    || self.task(UnitId(i as u32)).is_some()
                {
                    return Err("invalid engagement".into());
                }
                let owner = w.admin.owners[i].ok_or("neutral unit in battle")?;
                let k = b
                    .coalition(w, owner.slot)
                    .ok_or("nonbelligerent unit in battle")?;
                let entry = &mut fronts.entry(x.site).or_default()[k];
                entry.0 += 1;
                entry.1 += x.committed;
                if x.ready >= w.next_tick && x.committed > 0 {
                    return Err("premature deployment".into());
                }
            }
            account(initial.units[i].stores, true);
            account(s.stores, false);
            account(s.used, false);
            account(s.abandoned, false);
            account(s.interrupted, false);
        }
        for (site, counts) in fronts {
            if counts
                .iter()
                .any(|&(n, v)| n == 0 || v > u64::from(field(c, site).capacity))
            {
                return Err("unpaired or over-capacity battle".into());
            }
        }
        if balance != [0; 3] {
            return Err("combat stores not conserved".into());
        }
        Ok(())
    }
}

impl Army {
    pub(in crate::hourly) fn can_embark(&self, id: UnitId, port: usize) -> bool {
        self.roster.get(id.0 as usize).is_some_and(|u| {
            u.personnel > 0
                && u.organization >= 1000
                && u.position.0 as usize == port
                && !self.engaged(id)
                && self.task(id).is_none()
        })
    }
    pub(in crate::hourly) fn at_sea(&self) -> impl Iterator<Item = u32> + '_ {
        self.roster
            .iter()
            .enumerate()
            .filter(|(_, u)| u.embarked)
            .map(|(i, _)| i as u32)
    }
    pub(in crate::hourly) fn load(&self, id: UnitId) -> u64 {
        let u = self.unit(id);
        u.personnel + u.equipment * 2
    }
    pub(in crate::hourly) fn embark(&mut self, id: UnitId) {
        let u = &mut self.roster[id.0 as usize];
        u.embarked = true;
        u.posture = Posture::Ready;
    }
    pub(in crate::hourly) fn disembark(&mut self, id: UnitId, to: RegionId, tick: u64) {
        let u = &mut self.roster[id.0 as usize];
        u.embarked = false;
        u.position = to;
        u.since = tick;
        u.posture = Posture::Ready;
    }
    pub(in crate::hourly) fn transport_loss(
        &mut self,
        id: UnitId,
        capacity: u64,
        end: u64,
    ) -> Result<()> {
        let i = id.0 as usize;
        let total = self.load(id);
        let u = &mut self.roster[i];
        let s = &mut self
            .battle
            .as_mut()
            .ok_or("missing passenger ledger")?
            .units[i];
        let survivors = u.personnel * capacity / total;
        let gear = if survivors == 0 {
            0
        } else {
            u.equipment * capacity / total
        };
        let casualties = u.personnel - survivors;
        let saved = casualties / 2;
        s.loss.dead += casualties - saved;
        s.loss.wounded += saved;
        s.loss.destroyed += u.equipment - gear;
        if saved > 0 {
            *s.hospital.entry(end + HOSPITAL).or_default() += saved;
        }
        u.personnel = survivors;
        u.equipment = gear;
        if survivors == 0 {
            u.embarked = false;
            add_stores(&mut s.abandoned, s.stores);
            s.stores = [0; 3];
        }
        Ok(())
    }
}
fn is_zero(n: &u64) -> bool {
    *n == 0
}
impl Army {
    pub(in crate::hourly) fn record_transfer(
        &mut self,
        region: RegionId,
        previous: GovernmentId,
        controller: GovernmentId,
        tick: u64,
    ) {
        self.battle.as_mut().unwrap().decisions.push(Occupation {
            region,
            previous,
            controller,
            tick,
        });
    }
    pub(in crate::hourly) fn release(
        &mut self,
        owners: &[Option<GovernmentId>],
        holder: u32,
        owner: u32,
        equipment: bool,
    ) -> Result<Vec<(String, u64)>> {
        let mut batches = vec![];
        for (i, s) in self.battle.as_mut().unwrap().units.iter_mut().enumerate() {
            if owners[i].is_none_or(|g| g.slot != owner) {
                continue;
            }
            let l = &mut s.loss;
            if l.captor.is_some_and(|g| g.slot == holder) {
                l.pool = add(l.pool, std::mem::take(&mut l.prisoners))?;
                if l.seized > 0 {
                    l.equipment_holder = l.captor;
                    s.seized_model = self.roster[i].model.clone()
                }
                l.captor = None;
            }
            if equipment && l.equipment_holder.is_some_and(|g| g.slot == holder) {
                let n = std::mem::take(&mut l.seized);
                l.returned_equipment = add(l.returned_equipment, n)?;
                l.equipment_holder = None;
                if let Some(model) = s.seized_model.take() {
                    batches.push((model, n))
                }
            }
        }
        Ok(batches)
    }
    pub(in crate::hourly) fn diplomatic_orders(&mut self, w: &State, c: &Validated) {
        let d = w.diplomacy.as_ref().unwrap();
        let update =
            |g: &mut GovernmentId| g.generation = w.governments[g.slot as usize].generation;
        for t in &mut self.tasks {
            update(&mut t.government)
        }
        self.tasks.retain(|t| t.authorized(w, &self.roster));
        let b = self.battle.as_mut().unwrap();
        for s in &mut b.transit {
            update(&mut s.owner)
        }
        for (i, (s, u)) in b.units.iter_mut().zip(&mut self.roster).enumerate() {
            if let Some(m) = &mut s.movement {
                update(&mut m.government)
            }
            if u.posture == Posture::Garrison
                && w.admin.owners[i] != Some(w.regions[u.position.0 as usize].controller)
            {
                u.post(Posture::Ready, w.next_tick)
            }
            let Some(g) = w.admin.owners[i] else { continue };
            let revoked = s
                .delegate
                .is_some_and(|k| !d.delegated(UnitId(i as u32), g.slot, k));
            let cease = !open_site(w, c, Site::Land(u.position.0))
                || s.movement
                    .as_ref()
                    .is_some_and(|m| !open_site(w, c, Site::Land(m.to.0)));
            if cease || w.restricted(i) || revoked {
                s.contact = None;
                s.trapped = 0;
                s.coordination = None;
                s.delegate = None;
                if let Some(m) = &mut s.movement
                    && !m.retreat
                {
                    if m.progress == 0 {
                        s.movement = None
                    } else {
                        m.retreat = true;
                        m.depart = w.next_tick;
                        m.distance = m.progress;
                        m.progress = 0;
                        m.to = u.position;
                        m.leader = UnitId(i as u32);
                    }
                }
            }
            let Some(v) = d.withdrawal(i) else { continue };
            if v.detained {
                s.movement = None;
                continue;
            }
            if s.movement.is_some() {
                continue;
            }
            // One real leg at a time. Only cross the host's territory en route home.
            let mut seen = BTreeSet::from([u.position.0]);
            let mut queue = std::collections::VecDeque::from([(u.position, None)]);
            while let Some((at, first)) = queue.pop_front() {
                let who = w.regions[at.0 as usize].controller.slot;
                if who == g.slot {
                    if let Some((to, km, bp)) = first {
                        s.movement = Some(Movement {
                            government: g,
                            to,
                            depart: w.next_tick,
                            distance: u64::from(km) * BP,
                            progress: 0,
                            speed: u64::from(u.template(c.army().unwrap()).speed_kmh)
                                * u64::from(bp),
                            retreat: true,
                            leader: v.unit,
                        });
                    }
                    break;
                }
                if who != v.host {
                    continue;
                }
                for e in edges(c, at) {
                    if seen.insert(e.0.0) {
                        queue.push_back((e.0, first.or(Some(e))))
                    }
                }
            }
        }
    }
}
