//! Fleet and air operations share the hourly transaction, economy, cargo
//! and army roster. Only the owning seat receives exact launch/repair data.
use super::*;
use game_content::joint::{Class, JointBook, Platform};
use std::collections::BTreeSet;
mod check;
mod encounter;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Mission {
    Control(String),
    Search(String),
    Intercept(String),
    Blockade(String),
    Escort(String),
    Transport(String),
    Superiority(String),
    Recon(String),
    Strike(String),
    Support(String),
    Landing { unit: String, target: String },
}
impl Mission {
    fn sector<'a>(&'a self, b: &'a JointBook) -> Option<&'a str> {
        match self {
            Self::Control(k) | Self::Search(k) | Self::Intercept(k) | Self::Blockade(k) => {
                b.sectors.contains_key(k).then_some(k)
            }
            Self::Escort(k) | Self::Transport(k) => b.shipping.get(k).map(String::as_str),
            Self::Superiority(k) | Self::Recon(k) => b.sector(k),
            Self::Strike(k) | Self::Support(k) | Self::Landing { target: k, .. } => b.coast(k),
        }
    }
    fn accepts(&self, class: Class) -> bool {
        use Class::*;
        match self {
            Self::Control(_) | Self::Search(_) | Self::Intercept(_) | Self::Blockade(_) => {
                !class.air() && class != Transport
            }
            Self::Escort(_) => matches!(class, Destroyer | Cruiser | Capital),
            Self::Transport(_) => class == Transport,
            Self::Superiority(_) => class == Fighter,
            Self::Recon(_) => matches!(class, Fighter | Recon),
            Self::Strike(_) => matches!(class, Bomber | Support),
            Self::Support(_) => class == Support,
            Self::Landing { .. } => {
                matches!(class, Transport | Destroyer | Cruiser | Fighter | Support)
            }
        }
    }
    fn land(&self) -> Option<&str> {
        match self {
            Self::Strike(k) | Self::Support(k) | Self::Landing { target: k, .. } => Some(k),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum JointOrder {
    Launch {
        units: Vec<String>,
        mission: Mission,
        hours: u32,
        intensity_bp: u16,
        reserve: u32,
    },
    Recall(u64),
    Refit {
        unit: String,
        model: String,
    },
}
macro_rules! row{
    ($name:ident{$($field:ident:$ty:ty),*$(,)?})=>{
        #[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
        #[serde(deny_unknown_fields)]
        pub struct $name{$(pub $field:$ty),*}
    }
}
row!(SetJoint {
    government: GovernmentId,
    request: u64,
    order: JointOrder
});
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Preparing,
    Outbound,
    Station,
    Returning,
    Stranded,
}
row!(Refit {
    model: String,
    ready: u64
});
row!(Group{
    owner:GovernmentId,base:String,model:String,count:u32,damage:u32,experience_bp:u16,
    active:u32,dead:u64,wounded:u64,lost:u32,detained:u32,refit:Option<Refit>,
});
row!(Element {
    key: String,
    launched: u32,
    held_back: u32,
    duty: Mission
});
row!(Operation{
    id:u64,owner:GovernmentId,mission:Mission,group:Vec<Element>,origin:String,
    route:Vec<String>,zone:Option<String>,stage:Stage,launch:u64,remaining:u32,
    return_base:Option<String>,fuel:u64,burn:u64,passenger:Option<UnitId>,started:u64
});
row!(Track {
    observer: GovernmentId,
    target: String,
    zone: String,
    seen: u64,
    expires: u64
});
row!(Report {
    tick: u64,
    owner: GovernmentId,
    event: String,
    subject: String,
    amount: u64
});
row!(JointView{groups:BTreeMap<String,Group>,missions:Vec<Operation>,tracks:Vec<Track>,reports:Vec<Report>});
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Joint {
    #[serde(skip)]
    effects: encounter::Effects,
    groups: BTreeMap<String, Group>,
    missions: BTreeMap<u64, Operation>,
    sequence: u64,
    tracks: Vec<Track>,
    reports: Vec<Report>,
    destroyed: BTreeMap<String, u64>,
    drawn: u64,
    burned: u64,
    returned: u64,
    pub(super) history: Vec<BTreeMap<u64, (SetJoint, Receipt)>>,
}
fn region(c: &Validated, k: &str) -> usize {
    c.geography()
        .unwrap()
        .land
        .binary_search_by(|x| x.as_str().cmp(k))
        .unwrap()
}
fn controller(w: &State, c: &Validated, k: &str) -> GovernmentId {
    w.regions[region(c, k)].controller
}
fn war(c: &Validated, t: u64) -> bool {
    let b = c.battle().unwrap();
    (b.start_tick..b.end_tick).contains(&t)
}
fn hostile(w: &State, c: &Validated, g: GovernmentId, other: u32) -> bool {
    if let Some(d) = &w.diplomacy {
        return d.current().is_some_and(|r| r.opposing(g.slot, other));
    }
    opponent(c, g) == Some(other)
}
fn access(w: &State, c: &Validated, k: &str, g: GovernmentId) -> bool {
    let host = controller(w, c, k);
    host == g
        || w.diplomacy
            .as_ref()
            .is_some_and(|d| d.access(host.slot, g.slot, region(c, k), true))
}
fn authorized(w: &State, c: &Validated, g: GovernmentId, m: &Mission) -> bool {
    if let Some(d) = &w.diplomacy {
        if d.grounded(g.slot) {
            return false;
        }
        if matches!(m, Mission::Transport(_)) {
            return true;
        }
        if d.current().is_none_or(|r| r.side(g.slot).is_none())
            || !m.sector(c.joint().unwrap()).is_some_and(|k| d.open(k))
            || m.land().is_some_and(|k| !d.open(k))
        {
            return false;
        }
    } else if !war(c, w.next_tick) || opponent(c, g).is_none() {
        return false;
    }
    m.land()
        .is_none_or(|k| hostile(w, c, g, controller(w, c, k).slot))
}
fn opponent(c: &Validated, g: GovernmentId) -> Option<u32> {
    let sides = &c.battle().unwrap().sides;
    sides
        .iter()
        .position(|k| country(c, k).0 == g.slot)
        .map(|i| country(c, &sides[1 - i]).0)
}
fn fuel(c: &Validated) -> &str {
    &c.extensions().freight.as_ref().unwrap().fuel
}
fn balance<'a>(w: &'a mut State, c: &Validated, base: &str, resource: &str) -> &'a mut u64 {
    w.regions[region(c, base)]
        .industry
        .other_stocks
        .entry(resource.to_owned())
        .or_default()
}
fn free(w: &State, c: &Validated, base: &str, resource: &str) -> u64 {
    w.regions[region(c, base)]
        .industry
        .other_stocks
        .get(resource)
        .copied()
        .unwrap_or(0)
}
fn mission_unit(c: &Validated, k: &str) -> Option<UnitId> {
    c.extensions()
        .units
        .binary_search_by(|u| u.id.as_str().cmp(k))
        .ok()
        .map(|i| UnitId(i as u32))
}
impl Joint {
    pub(super) fn net_fuel(&self) -> Result<u64> {
        self.drawn
            .checked_sub(self.returned)
            .ok_or("excess fuel returns".into())
    }
    pub(super) fn home_deaths(&self, c: &Validated, counts: &mut [u64]) -> Result<()> {
        let b = c.joint().ok_or("missing crew definition")?;
        for (id, f) in &self.groups {
            let home = &b.forces.get(id).ok_or("unknown crew")?.base;
            let i = region(c, home);
            counts[i] = add(counts[i], f.dead)?;
        }
        Ok(())
    }
    pub(super) fn serving(&self, c: &Validated, owner: Option<GovernmentId>) -> u64 {
        let b = c.joint().unwrap();
        self.groups
            .values()
            .filter(|u| owner.is_none_or(|g| u.owner == g))
            .map(|u| u64::from(u.count) * u64::from(b.platforms[&u.model].crew))
            .sum()
    }
    pub(super) fn installed(&self) -> u128 {
        self.groups.values().map(|u| u128::from(u.count)).sum()
    }
    pub(super) fn new(c: &Validated, regions: &[Region]) -> Option<Self> {
        let b = c.joint()?;
        let groups = b
            .forces
            .iter()
            .map(|(key, u)| {
                (
                    key.clone(),
                    Group {
                        owner: regions[region(c, &u.base)].controller,
                        base: u.base.clone(),
                        model: u.model.clone(),
                        count: u.count,
                        damage: 0,
                        experience_bp: u.experience_bp,
                        active: 0,
                        dead: 0,
                        wounded: 0,
                        lost: 0,
                        detained: 0,
                        refit: None,
                    },
                )
            })
            .collect();
        Some(Self {
            effects: Default::default(),
            groups,
            missions: BTreeMap::new(),
            sequence: 0,
            tracks: vec![],
            reports: vec![],
            destroyed: BTreeMap::new(),
            drawn: 0,
            burned: 0,
            returned: 0,
            history: vec![BTreeMap::new(); c.scenario().countries.len()],
        })
    }
    fn note(&mut self, tick: u64, owner: GovernmentId, event: &str, subject: &str, amount: u64) {
        self.reports.push(Report {
            tick,
            owner,
            event: event.into(),
            subject: subject.into(),
            amount,
        });
    }
    fn busy(&self, key: &str) -> bool {
        self.missions
            .values()
            .any(|m| m.group.iter().any(|u| u.key == key))
    }
    pub(super) fn own_group(&self, g: GovernmentId, key: &str) -> bool {
        self.groups.get(key).is_some_and(|u| u.owner == g)
    }
    pub(super) fn recall_overlaps(&self, id: u64, units: &[String]) -> bool {
        self.missions
            .get(&id)
            .is_some_and(|m| m.group.iter().any(|e| units.contains(&e.key)))
    }
    fn preview(
        &self,
        w: &State,
        c: &Validated,
        g: GovernmentId,
        order: &JointOrder,
    ) -> std::result::Result<Operation, Decision> {
        use Decision::*;
        let JointOrder::Launch {
            units,
            mission,
            hours,
            intensity_bp,
            reserve,
        } = order
        else {
            return Err(InvalidOrder);
        };
        let b = c.joint().unwrap();
        if w.diplomacy.is_none() && (!war(c, w.next_tick) || opponent(c, g).is_none()) {
            return Err(Unauthorized);
        }
        if units.is_empty()
            || *hours == 0
            || *hours > 4096
            || !(1..=10000).contains(intensity_bp)
            || units.iter().collect::<BTreeSet<_>>().len() != units.len()
        {
            return Err(InvalidOrder);
        }
        let target = mission.sector(b).ok_or(UnknownRegion)?;
        if !authorized(w, c, g, mission) {
            return Err(Unauthorized);
        }
        if let Mission::Landing { target, .. } = mission
            && b.bases.get(target).is_some_and(|k| k.berths == 0)
        {
            return Err(NoRoute);
        }
        let base = &self.groups.get(&units[0]).ok_or(InvalidOrder)?.base;
        if !access(w, c, base, g) {
            return Err(Unauthorized);
        }
        let port = &b.bases[base];
        if let Mission::Transport(edge) | Mission::Escort(edge) = mission {
            let link = c
                .extensions()
                .freight
                .as_ref()
                .unwrap()
                .edges
                .iter()
                .find(|e| e.id == *edge)
                .unwrap();
            if &link.from != base {
                return Err(NoRoute);
            }
        }
        let route = b.route(c, &port.sea, target).ok_or(NoRoute)?;
        if !matches!(mission, Mission::Transport(_))
            && w.diplomacy
                .as_ref()
                .is_some_and(|d| route.iter().any(|k| !d.open(k)))
        {
            return Err(Unauthorized);
        }
        let ready = w.next_tick
            + if matches!(mission, Mission::Landing { .. }) {
                u64::from(b.preparation)
            } else {
                0
            };
        let span = 2 * route.len() as u64 + u64::from(*hours);
        if ready + span > u64::from(c.scenario().days) * 24
            || w.diplomacy.is_none() && ready + route.len() as u64 > c.battle().unwrap().end_tick
        {
            return Err(TooLate);
        }
        if w.works
            .as_ref()
            .unwrap()
            .capacity(c, region(c, base))
            .map_err(|_| Capacity)?[1]
            == 0
        {
            return Err(Capacity);
        }
        let mut air_left = port.runway.min(port.ground_crew);
        for m in self.missions.values().filter(|m| m.origin == *base) {
            for u in &m.group {
                if b.platforms[&self.groups[&u.key].model].class.air() {
                    air_left = air_left.saturating_sub(u.launched);
                }
            }
        }
        let mut group = vec![];
        let mut lift = 0u64;
        let mut escort = false;
        let mut air = false;
        let mut burn = 0u64;
        let mut range = 4096;
        let mut keys = units.clone();
        keys.sort();
        let mut available = free(w, c, base, fuel(c));
        for k in keys {
            let f = self.groups.get(&k).ok_or(InvalidOrder)?;
            if f.owner != g {
                return Err(Unauthorized);
            }
            if &f.base != base {
                return Err(NotTogether);
            }
            if !b.platforms[&f.model].class.air() && f.damage > 0 {
                return Err(Busy);
            }
            if self.busy(&k) || f.refit.is_some() {
                return Err(Busy);
            }
            let p = &b.platforms[&f.model];
            if !mission.accepts(p.class) {
                return Err(InvalidOrder);
            }
            if span > u64::from(p.range) {
                return Err(NoRoute);
            }
            range = range.min(p.range);
            let mut n = f.count.saturating_sub(*reserve) * u32::from(*intensity_bp) / 10000;
            if p.class.air() {
                n = n.min(air_left);
            }
            n = n.min((available / (span * u64::from(p.fuel))).min(u64::from(u32::MAX)) as u32);
            if n == 0 {
                return Err(Capacity);
            }
            let duty = if matches!(mission, Mission::Landing { .. }) {
                match p.class {
                    Class::Transport => {
                        lift += u64::from(p.lift) * u64::from(n);
                        mission.clone()
                    }
                    Class::Fighter => {
                        air = true;
                        Mission::Superiority(b.sectors[target].airspace.clone())
                    }
                    Class::Support => {
                        air = true;
                        Mission::Support(mission.land().unwrap().into())
                    }
                    _ => {
                        escort = true;
                        Mission::Control(target.into())
                    }
                }
            } else {
                mission.clone()
            };
            if p.class.air() {
                air_left -= n;
            }
            let rate = u64::from(p.fuel) * u64::from(n);
            burn += rate;
            available -= rate * span;
            group.push(Element {
                key: k,
                launched: n,
                held_back: f.count - n,
                duty,
            });
        }
        let mut passenger = None;
        if let Mission::Landing { unit, .. } = mission {
            if !escort || !air || lift == 0 {
                return Err(MissingSupport);
            }
            let id = mission_unit(c, unit).ok_or(InvalidOrder)?;
            if w.admin.owners[id.0 as usize] != Some(g)
                || w.diplomacy
                    .as_ref()
                    .is_some_and(|d| d.withdrawal(id.0 as usize).is_some())
            {
                return Err(Unauthorized);
            }
            let a = w.army.as_ref().unwrap();
            if !a.can_embark(id, region(c, base))
                || self.missions.values().any(|m| m.passenger == Some(id))
            {
                return Err(Busy);
            }
            if a.load(id) > lift {
                return Err(Capacity);
            }
            passenger = Some(id);
        }
        let extra = (available / burn).min(u64::from(range) - span).min(4);
        Ok(Operation {
            id: self.sequence + 1,
            owner: g,
            mission: mission.clone(),
            group,
            origin: base.clone(),
            zone: None,
            route,
            stage: if ready > w.next_tick {
                Stage::Preparing
            } else {
                Stage::Outbound
            },
            launch: ready,
            remaining: *hours,
            return_base: None,
            fuel: burn * (span + extra),
            burn,
            passenger,
            started: w.next_tick,
        })
    }
    fn issue(&mut self, w: &mut State, c: &Validated, cmd: &SetJoint) -> Decision {
        use Decision::*;
        let g = cmd.government;
        let b = c.joint().unwrap();
        match &cmd.order {
            JointOrder::Launch { .. } => {
                let m = match self.preview(w, c, g, &cmd.order) {
                    Ok(m) => m,
                    Err(d) => return d,
                };
                let Some(total) = self.drawn.checked_add(m.fuel) else {
                    return Capacity;
                };
                *balance(w, c, &m.origin, fuel(c)) -= m.fuel;
                self.drawn = total;
                self.sequence = m.id;
                self.note(w.next_tick, g, "authorized", &m.origin, m.id);
                self.missions.insert(m.id, m);
            }
            JointOrder::Recall(id) => {
                let Some(mut m) = self.missions.remove(id) else {
                    return InvalidOrder;
                };
                if m.owner != g {
                    self.missions.insert(*id, m);
                    return Unauthorized;
                }
                if matches!(m.stage, Stage::Returning | Stage::Stranded) {
                    self.missions.insert(*id, m);
                    return Busy;
                }
                if let Mission::Transport(edge) = &m.mission
                    && w.sea_cargo(c, edge) > 0
                {
                    self.missions.insert(*id, m);
                    return Busy;
                }
                if m.stage == Stage::Preparing {
                    m.remaining = 0;
                    self.missions.insert(*id, m);
                    return Applied;
                }
                self.return_order(c, w, &mut m);
                self.missions.insert(*id, m);
            }
            JointOrder::Refit { unit, model } => {
                let Some(f) = self.groups.get(unit) else {
                    return InvalidOrder;
                };
                if f.owner != g || controller(w, c, &f.base) != g {
                    return Unauthorized;
                }
                if self.busy(unit) || f.refit.is_some() || f.damage != 0 {
                    return Busy;
                }
                if f.count == 0
                    || f.detained > 0
                    || f.model == *model
                    || b.platforms.get(model).is_none_or(|new| {
                        new.class != b.platforms[&f.model].class
                            || new.crew != b.platforms[&f.model].crew
                    })
                {
                    return InvalidOrder;
                }
                let ready =
                    w.next_tick + u64::from(c.technology().unwrap().models[model].training_hours);
                if ready >= 24 * u64::from(c.scenario().days) {
                    return TooLate;
                }
                if free(w, c, &f.base, model) < u64::from(f.count) {
                    return Capacity;
                }
                *balance(w, c, &f.base, model) -= u64::from(f.count);
                self.groups.get_mut(unit).unwrap().refit = Some(Refit {
                    model: model.clone(),
                    ready,
                });
            }
        }
        Applied
    }
}

impl Joint {
    fn fits_base(&self, c: &Validated, op: &Operation, k: &str) -> bool {
        let b = c.joint().unwrap();
        let base = &b.bases[k];
        let mut used = [0u64; 2];
        for (name, f) in &self.groups {
            if f.base == k
                || op.group.iter().any(|v| &v.key == name)
                || self.missions.values().any(|m| {
                    m.return_base.as_deref() == Some(k) && m.group.iter().any(|v| &v.key == name)
                })
            {
                used[usize::from(b.platforms[&f.model].class.air())] += u64::from(f.count);
            }
        }
        used[0] <= u64::from(base.berths) && used[1] <= u64::from(base.stands)
    }
    fn return_order(&self, c: &Validated, w: &State, m: &mut Operation) {
        let b = c.joint().unwrap();
        let mut options = vec![];
        for (k, base) in &b.bases {
            if !access(w, c, k, m.owner) || !self.fits_base(c, m, k) {
                continue;
            }
            let path = if let Some(zone) = &m.zone {
                let Some(path) = b.route(c, zone, &base.sea) else {
                    continue;
                };
                path
            } else if k == &m.origin {
                vec![]
            } else {
                continue;
            };
            if (path.len() as u64) * m.burn <= m.fuel {
                options.push((k != &m.origin, path.len(), k.clone(), path));
            }
        }
        if let Some((_, _, k, path)) = options.into_iter().min() {
            m.stage = Stage::Returning;
            m.return_base = Some(k);
            m.route = path;
        } else {
            m.stage = Stage::Stranded;
            m.route.clear();
            m.return_base = None;
        }
    }
    fn dock(&mut self, c: &Validated, w: &mut State, m: &Operation) -> Result<()> {
        let base = m.return_base.as_ref().unwrap();
        for u in &m.group {
            let f = self.groups.get_mut(&u.key).unwrap();
            if base != &m.origin {
                f.detained += u.held_back;
                f.count -= u.held_back;
            }
            f.base = base.clone();
            f.active = 0;
        }
        if let Some(id) = m.passenger {
            w.army
                .as_mut()
                .unwrap()
                .disembark(id, RegionId(region(c, base) as u32), w.next_tick);
        }
        let q = balance(w, c, base, fuel(c));
        *q = add(*q, m.fuel)?;
        self.returned = add(self.returned, m.fuel)?;
        self.note(w.next_tick, m.owner, "returned", base, m.id);
        Ok(())
    }
    fn boundaries(&mut self, c: &Validated, w: &mut State) -> Result<()> {
        let t = w.next_tick;
        for f in self.groups.values_mut() {
            f.owner.generation = w.governments[f.owner.slot as usize].generation;
            if let Some(x) = f.refit.clone()
                && (x.ready <= t || controller(w, c, &f.base) != f.owner)
            {
                let returned = if controller(w, c, &f.base) == f.owner {
                    std::mem::replace(&mut f.model, x.model)
                } else {
                    x.model
                };
                let q = balance(w, c, &f.base, &returned);
                *q = add(*q, u64::from(f.count))?;
                f.refit = None;
            }
        }
        for m in self.missions.values_mut() {
            if !w.live(m.owner) {
                m.owner.generation = w.governments[m.owner.slot as usize].generation;
                if w.diplomacy.is_none() {
                    m.remaining = 0;
                }
            }
        }
        self.tracks.retain(|x| {
            x.expires > t
                && w.live(x.observer)
                && w.diplomacy
                    .as_ref()
                    .map_or_else(|| war(c, t), |d| d.open(&x.zone))
        });
        Ok(())
    }
    fn arrivals(&mut self, c: &Validated, w: &mut State) -> Result<()> {
        let b = c.joint().unwrap();
        let t = w.next_tick;
        for f in self.groups.values_mut() {
            f.active = 0;
        }
        let ids = self.missions.keys().copied().collect::<Vec<_>>();
        for id in ids {
            let mut m = self.missions.remove(&id).unwrap();
            let valid = authorized(w, c, m.owner, &m.mission)
                && m.remaining > 0
                && access(w, c, &m.origin, m.owner)
                && (matches!(m.mission, Mission::Transport(_))
                    || w.diplomacy
                        .as_ref()
                        .is_none_or(|d| m.route.iter().all(|k| d.open(k))));
            if m.stage == Stage::Preparing {
                let ready = m.passenger.is_some_and(|id| {
                    w.admin.owners[id.0 as usize] == Some(m.owner)
                        && w.army
                            .as_ref()
                            .unwrap()
                            .can_embark(id, region(c, &m.origin))
                });
                if !valid || !ready {
                    let q = balance(w, c, &m.origin, fuel(c));
                    *q = add(*q, m.fuel)?;
                    self.returned = add(self.returned, m.fuel)?;
                    self.note(t, m.owner, "cancelled", &m.origin, m.id);
                    continue;
                }
                if t < m.launch {
                    self.missions.insert(id, m);
                    continue;
                }
                w.army.as_mut().unwrap().embark(m.passenger.unwrap());
                m.stage = Stage::Outbound;
            }
            if m.passenger
                .is_some_and(|u| w.admin.owners[u.0 as usize] != Some(m.owner))
            {
                m.stage = Stage::Stranded;
                m.return_base = None;
                m.route.clear();
                self.missions.insert(id, m);
                continue;
            }
            if !valid && matches!(m.stage, Stage::Outbound | Stage::Station)
                || m.stage == Stage::Stranded
                || m.return_base
                    .as_ref()
                    .is_some_and(|k| !access(w, c, k, m.owner))
            {
                self.return_order(c, w, &mut m);
            }
            if m.stage == Stage::Stranded {
                self.missions.insert(id, m);
                continue;
            }
            if m.stage == Stage::Returning && m.route.is_empty() {
                self.dock(c, w, &m)?;
                continue;
            }
            if m.fuel < m.burn {
                m.stage = Stage::Stranded;
                m.return_base = None;
                m.route.clear();
                self.missions.insert(id, m);
                continue;
            }
            m.fuel -= m.burn;
            self.burned = add(self.burned, m.burn)?;
            if m.stage == Stage::Outbound && m.route.is_empty() {
                m.stage = Stage::Station;
            }
            if matches!(m.stage, Stage::Outbound | Stage::Returning) {
                m.zone = Some(m.route.remove(0));
                if m.stage == Stage::Returning && m.route.is_empty() {
                    self.dock(c, w, &m)?;
                    continue;
                }
            }
            let coverage = b.coverage(m.zone.as_ref().unwrap(), t);
            for u in &m.group {
                let f = self.groups.get_mut(&u.key).unwrap();
                let n = f.count - u.held_back;
                f.active = if b.platforms[&f.model].class.air() {
                    n * u32::from(coverage) / 10000
                } else {
                    n
                };
            }
            self.missions.insert(id, m);
        }
        Ok(())
    }
    pub(super) fn sea_capacity(
        &self,
        c: &Validated,
        edge: &str,
        slot: u32,
        tick: u64,
        required: u32,
    ) -> Option<u64> {
        let b = c.joint().unwrap();
        let zone = b.shipping.get(edge)?;
        let mut lift = 0;
        let mut blocked = false;
        for m in self
            .missions
            .values()
            .filter(|m| m.stage == Stage::Station && m.zone.as_ref() == Some(zone))
        {
            if m.owner.slot == slot
                && matches!(&m.mission,Mission::Transport(id) if id==edge)
                && m.remaining >= required
            {
                for u in &m.group {
                    let f = &self.groups[&u.key];
                    lift += u64::from(f.active) * u64::from(b.platforms[&f.model].lift);
                }
            }
            if m.owner.slot != slot
                && matches!(m.mission, Mission::Blockade(_))
                && self.tracks.iter().any(|t| {
                    t.observer == m.owner
                        && t.zone == *zone
                        && t.expires > tick
                        && self.groups[&t.target].owner.slot == slot
                        && b.platforms[&self.groups[&t.target].model].class == Class::Transport
                })
            {
                blocked = true;
            }
        }
        Some(if blocked { 0 } else { lift })
    }
}
impl State {
    pub(super) fn joint_conflict(&self, seat: SeatId, id: u64) -> bool {
        self.joint
            .as_ref()
            .and_then(|j| j.history.get(seat.0 as usize))
            .is_some_and(|h| h.contains_key(&id))
    }
    pub(super) fn apply_joint(
        &mut self,
        c: &Validated,
        s: SeatId,
        cmd: SetJoint,
    ) -> Result<Receipt> {
        use Decision::*;
        let mut r = Receipt {
            request: cmd.request,
            tick: self.next_tick,
            decision: Unauthorized,
        };
        let i = s.0 as usize;
        let Some(actor) = self.seats.get(i) else {
            return Ok(r);
        };
        if cmd.request == 0 {
            r.decision = InvalidRequest;
            return Ok(r);
        }
        if self.diplomatic_conflict(s, cmd.request)
            || self.other_request(s, cmd.request)
            || self.tech_conflict(s, cmd.request)
            || self.army_conflict(s, cmd.request)
        {
            r.decision = Conflict;
            return Ok(r);
        }
        let mut j = self.joint.take().ok_or("joint operations not enabled")?;
        r.decision = if !self.live(cmd.government) {
            StaleGovernment
        } else if cmd.government != actor.government || !self.admin.choices[i].is_empty() {
            Unauthorized
        } else {
            j.issue(self, c, &cmd)
        };
        j.history[i].insert(cmd.request, (cmd, r));
        self.joint = Some(j);
        Ok(r)
    }
    pub(super) fn joint_phase(
        &mut self,
        c: &Validated,
        p: Phase,
        mode: crate::Execution,
    ) -> Result<()> {
        let Some(mut j) = self.joint.take() else {
            return Ok(());
        };
        match p {
            Phase::Boundary => j.boundaries(c, self)?,
            Phase::Arrivals => j.arrivals(c, self)?,
            Phase::Activity => j.contact(c, self, mode)?,
            Phase::Results => j.finish(c, self)?,
            _ => unreachable!(),
        }
        self.joint = Some(j);
        Ok(())
    }
}
impl Engine {
    pub fn step_joint(&mut self, seat: SeatId, cmd: SetJoint) -> Result<Receipt> {
        self.single(seat, Intent::Joint(cmd))
    }
    pub fn preview_joint(
        &self,
        seat: SeatId,
        order: &JointOrder,
    ) -> std::result::Result<Operation, Decision> {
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
        w.joint
            .as_ref()
            .ok_or(Decision::InvalidOrder)?
            .preview(w, &self.content, g, order)
    }
    pub fn joint_view(&self, seat: SeatId) -> Result<Option<JointView>> {
        let g = self
            .state
            .seats
            .get(seat.0 as usize)
            .ok_or("unknown seat")?
            .government;
        Ok(self.state.joint.as_ref().map(|j| JointView {
            groups: j
                .groups
                .iter()
                .filter(|(_, u)| u.owner == g)
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            missions: j
                .missions
                .values()
                .filter(|v| v.owner == g)
                .cloned()
                .collect(),
            tracks: j
                .tracks
                .iter()
                .filter(|x| x.observer == g && x.expires > self.state.next_tick)
                .cloned()
                .collect(),
            reports: j.reports.iter().filter(|x| x.owner == g).cloned().collect(),
        }))
    }
}
