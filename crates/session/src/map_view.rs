//! Map definitions plus an optional in-process session. Each response replaces every visible field, including
//! immediately after a change of government, date or save.
use crate::storage;
use game_content::{Result, Validated};
use game_sim::hourly::SetArmy;
pub use game_sim::hourly::{
    AiView, ArmyOrder, ArmyView, AutoStop, BattleView, ControlOrder, DiplomacyView,
    DiplomaticOrder, Force, FormationView, JointOrder, JointView, Mandate, March, Mission,
    Operation, Posture, Receipt, RegionId, SetControl, SetDiplomacy, SetJoint, SetTechnology, Site,
    Stage, Task, TechOrder, TechnologyView, UnitId,
    ai::Domain,
    diplomacy::{Clause, Status, Terms},
};
use game_sim::hourly::{Decision, Engine, SeatId, SetRepair};
use std::{collections::BTreeMap, path::Path};

use crate::room::{Command, LocalClock, Ticket};
pub use game_sim::hourly::campaign;
mod worker;
pub use worker::{MapJob, MapOutcome, MapReply, MapWorker};
enum Runtime {
    Snapshot {
        engine: Box<Engine>,
        pending: usize,
        tickets: Vec<Ticket>,
        next: u64,
    },
    Remote,
    Direct(Box<Engine>),
    Clock(Box<LocalClock>),
}
impl Runtime {
    fn local(&self) -> Result<&Engine> {
        match self {
            Self::Direct(e) | Self::Snapshot { engine: e, .. } => Ok(e),
            Self::Clock(c) => Ok(c.engine()),
            Self::Remote => Err("the remote host owns this world".into()),
        }
    }
    fn direct(&mut self) -> Result<&mut Engine> {
        match self {
            Self::Direct(e) => Ok(e),
            Self::Snapshot { .. } | Self::Remote | Self::Clock(_) => {
                Err("use submit on a clocked map".into())
            }
        }
    }
}
pub struct MapHost {
    engine: Runtime,
    content: std::sync::Arc<Validated>,
    seat: SeatId,
}
pub use game_protocol::{Area, MapView};
impl MapHost {
    /// Remote clients hold only definitions until a filtered frame arrives.
    pub fn remote(content: Validated) -> Self {
        Self {
            engine: Runtime::Remote,
            content: content.into(),
            seat: SeatId(0),
        }
    }
    pub fn new(content: Validated) -> Result<Self> {
        if content.geography().is_none() {
            return Err("missing map topology".into());
        }
        Self::for_strategy(content)
    }
    /// Also accepts scenarios without geography. Their display grid has no simulation edges.
    pub fn for_strategy(content: Validated) -> Result<Self> {
        Ok(Self {
            engine: Runtime::Direct(Box::new(Engine::new(content.clone())?)),
            seat: SeatId(
                content
                    .scenario()
                    .countries
                    .iter()
                    .position(|k| !content.computer(k))
                    .ok_or("no playable seat")? as u32,
            ),
            content: content.into(),
        })
    }
    pub fn switch(&mut self, key: &str) -> Result<()> {
        if matches!(self.engine, Runtime::Remote | Runtime::Snapshot { .. }) {
            return Err("remote seat is assigned by the room".into());
        }
        if self.content.computer(key) {
            return Err("computer seat is reserved".into());
        }
        if let Runtime::Clock(c) = &mut self.engine {
            c.switch(key)?;
        }
        self.seat = SeatId(
            self.content
                .scenario()
                .countries
                .iter()
                .position(|k| k == key)
                .ok_or("unknown seat")? as u32,
        );
        Ok(())
    }
    pub fn cycle(&mut self) {
        if matches!(self.engine, Runtime::Remote | Runtime::Snapshot { .. }) {
            return;
        }
        loop {
            self.seat.0 = (self.seat.0 + 1) % self.content.scenario().countries.len() as u32;
            if !self
                .content
                .computer(&self.content.scenario().countries[self.seat.0 as usize])
            {
                if let Runtime::Clock(c) = &mut self.engine {
                    c.switch(&self.content.scenario().countries[self.seat.0 as usize])
                        .expect("playable local seat");
                }
                break;
            }
        }
    }
    pub fn report(
        &self,
        frequency: Option<campaign::Frequency>,
    ) -> Result<Option<campaign::Report>> {
        self.engine.local()?.campaign_report(self.seat, frequency)
    }
    pub fn view(&self) -> Result<MapView> {
        let request = match &self.engine {
            Runtime::Snapshot { next, .. } => *next,
            Runtime::Remote => return Ok(MapView::waiting(&self.content)),
            Runtime::Clock(clock) => clock.next_request()?,
            Runtime::Direct(engine) => engine.next_request(self.seat)?,
        };
        MapView::project(
            &self.content,
            self.domestic()?,
            self.engine.local()?.army_view(self.seat)?,
            self.diplomacy()?,
            request,
            |id| self.engine.local()?.controller_country(id),
        )
    }
    pub fn clocked(&self) -> bool {
        matches!(self.engine, Runtime::Clock(_) | Runtime::Snapshot { .. })
    }
    pub fn open_campaign(content: Validated, country: &str, path: Option<&Path>) -> Result<Self> {
        let seat = crate::seat_for(&content, country)?;
        let mut host = Self {
            content: content.into(),
            seat,
            engine: Runtime::Remote,
        };
        host.engine = host.read_clock(path)?;
        Ok(host)
    }
    fn read_clock(&self, path: Option<&Path>) -> Result<Runtime> {
        let json = path
            .map(|p| std::fs::read_to_string(p).map_err(|e| e.to_string()))
            .transpose()?;
        let seats: Vec<_> = self.content.playable().cloned().collect();
        let current = &self.content.scenario().countries[self.seat.0 as usize];
        let mut clock = if let Some(raw) = json.as_deref().filter(|s| storage::checkpoint(s)) {
            LocalClock::restore(self.content.as_ref().clone(), current, raw.as_bytes())?
        } else {
            LocalClock::new(self.content.as_ref().clone(), seats, json.as_deref())?
        };
        for name in self.content.playable() {
            clock.switch(name)?;
        }
        clock.switch(current)?;
        Ok(Runtime::Clock(Box::new(clock)))
    }
    pub fn submit(&mut self, order: StrategyOrder) -> Result<Option<Ticket>> {
        let Runtime::Clock(c) = &mut self.engine else {
            return Err("no map clock".into());
        };
        c.command(c.prepare(order)?, 0)
    }
    pub fn tickets(&self) -> Vec<&Ticket> {
        match &self.engine {
            Runtime::Snapshot { tickets, .. } => tickets.iter().collect(),
            Runtime::Clock(c) => c.tickets().rev().collect(),
            _ => vec![],
        }
    }
    pub fn pending(&self) -> usize {
        match &self.engine {
            Runtime::Snapshot { pending, .. } => *pending,
            Runtime::Clock(c) => c.pending(),
            _ => 0,
        }
    }
    pub fn pulse(&mut self, speed: u8, now: u64) -> Result<()> {
        let Runtime::Clock(c) = &mut self.engine else {
            return Err("no map clock".into());
        };
        if c.speed() != speed {
            c.command(Command::Speed(speed), now)?;
        }
        if c.due(now) {
            c.blocked()?;
            c.pulse(now)?;
        }
        Ok(())
    }
    pub fn tick(&self) -> u64 {
        self.engine.local().map_or(0, Engine::next_tick)
    }
    pub fn step(&mut self, hours: u32) -> Result<()> {
        let v = self.engine.local()?.view(self.seat)?;
        if u64::from(hours) > v.end_tick - v.next_tick {
            return Err("past campaign end".into());
        }
        if let Runtime::Clock(c) = &mut self.engine {
            if c.speed() != 0 {
                c.command(Command::Speed(0), 0)?;
            }
            for _ in 0..hours {
                c.command(Command::Step, 0)?;
            }
            return Ok(());
        }
        for _ in 0..hours {
            self.engine.direct()?.step(&[], None)?;
        }
        Ok(())
    }
    pub fn region(&self, key: &str) -> Option<RegionId> {
        self.content
            .geography()?
            .land
            .binary_search_by(|id| id.as_str().cmp(key))
            .ok()
            .map(|i| RegionId(i as u32))
    }
    pub fn region_key(&self, id: RegionId) -> &str {
        &self.content.scenario().regions[id.0 as usize].id
    }
    pub fn templates(&self) -> Option<&BTreeMap<String, game_content::army::Template>> {
        Some(&self.content.army()?.templates)
    }
    pub fn preview(&self, force: Force, to: RegionId) -> std::result::Result<March, Decision> {
        self.engine
            .local()
            .map_err(|_| Decision::Unauthorized)?
            .preview_march(self.seat, force, to)
    }
    pub fn issue(&mut self, order: ArmyOrder) -> Result<Decision> {
        let cmd = SetArmy {
            order,
            request: self.engine.local()?.next_request(self.seat)?,
            government: self.engine.local()?.view(self.seat)?.government,
        };
        Ok(self.engine.direct()?.step_army(self.seat, cmd)?.decision)
    }
    pub fn control_receipts(&self) -> Result<Vec<(ControlOrder, Receipt)>> {
        self.engine.local()?.control_receipts(self.seat)
    }
    pub fn ai(&self) -> Result<AiView> {
        self.engine.local()?.ai_view(self.seat)
    }
    pub fn control(&mut self, order: ControlOrder) -> Result<Decision> {
        let cmd = game_sim::hourly::SetControl {
            request: self.engine.local()?.next_request(self.seat)?,
            government: self.engine.local()?.view(self.seat)?.government,
            order,
        };
        Ok(self.engine.direct()?.step_control(self.seat, cmd)?.decision)
    }
    pub fn auto_advance(&mut self, hours: u64) -> Result<AutoStop> {
        if self.clocked() {
            for _ in 0..hours {
                if let Runtime::Clock(c) = &self.engine
                    && c.blocked().is_err()
                {
                    let stop = self.engine.local()?.auto_stop(self.seat)?;
                    if stop == AutoStop::Limit {
                        c.blocked()?;
                    }
                    return Ok(stop);
                }
                self.step(1)?;
            }
            return self.engine.local()?.auto_stop(self.seat);
        }
        self.engine
            .direct()?
            .auto_advance(self.seat, hours, game_sim::Execution::Serial)
    }
    pub fn diplomacy(&self) -> Result<Option<DiplomacyView>> {
        self.engine.local()?.diplomacy_view(self.seat)
    }
    pub fn preview_diplomacy(&self, order: DiplomaticOrder) -> Result<Decision> {
        self.engine.local()?.preview_diplomacy(self.seat, order)
    }
    pub fn negotiate(&mut self, order: DiplomaticOrder) -> Result<Decision> {
        let cmd = SetDiplomacy {
            request: self.engine.local()?.next_request(self.seat)?,
            government: self.engine.local()?.view(self.seat)?.government,
            order,
        };
        Ok(self
            .engine
            .direct()?
            .step_diplomacy(self.seat, cmd)?
            .decision)
    }
    pub fn joint(&self) -> Result<Option<JointView>> {
        self.engine.local()?.joint_view(self.seat)
    }
    pub fn preview_joint(&self, order: &JointOrder) -> std::result::Result<Operation, Decision> {
        self.engine
            .local()
            .map_err(|_| Decision::Unauthorized)?
            .preview_joint(self.seat, order)
    }
    pub fn operate(&mut self, order: JointOrder) -> Result<Decision> {
        let cmd = SetJoint {
            request: self.engine.local()?.next_request(self.seat)?,
            government: self.engine.local()?.view(self.seat)?.government,
            order,
        };
        Ok(self.engine.direct()?.step_joint(self.seat, cmd)?.decision)
    }
    pub fn technology(&self) -> Result<Option<TechnologyView>> {
        self.engine.local()?.technology_view(self.seat)
    }
    pub fn research(&mut self, order: TechOrder) -> Result<Decision> {
        let cmd = SetTechnology {
            request: self.engine.local()?.next_request(self.seat)?,
            government: self.engine.local()?.view(self.seat)?.government,
            order,
        };
        Ok(self
            .engine
            .direct()?
            .step_technology(self.seat, cmd)?
            .decision)
    }
    pub fn repair(&mut self, key: &str, bp: u16) -> Result<()> {
        let v = self.engine.local()?.view(self.seat)?;
        let r = v
            .regions
            .iter()
            .find(|r| r.name == key && r.industry.is_some())
            .ok_or("expected a controlled land region")?;
        let cmd = SetRepair {
            request: self.engine.local()?.next_request(self.seat)?,
            government: v.government,
            region: r.id,
            value_bp: bp,
        };
        if self
            .engine
            .direct()?
            .step(&[(self.seat, cmd)], None)?
            .last()
            .is_some_and(|r| r.decision == Decision::Applied)
        {
            Ok(())
        } else {
            Err("repair rejected".into())
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        if matches!(self.engine, Runtime::Snapshot { .. }) {
            return Err("send storage requests to the map worker".into());
        }
        if let Runtime::Clock(c) = &self.engine
            && c.pending() > 0
        {
            return storage::save_bytes(path, &c.checkpoint()?);
        }
        storage::save(self.engine.local()?, path)
    }
    pub fn load(&mut self, path: &Path) -> Result<()> {
        if matches!(self.engine, Runtime::Snapshot { .. }) {
            return Err("send storage requests to the map worker".into());
        }
        self.engine.local()?;
        self.engine = if self.clocked() {
            self.read_clock(Some(path))?
        } else {
            Runtime::Direct(Box::new(storage::load(&self.content, path)?))
        };
        Ok(())
    }
}

#[test]
fn north_sea_host_replaces_seat_and_snapshot_without_replaying_history() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea/map.json");
    let build = |d| game_content::map::compile_file(&path, d, 128, None).unwrap();
    let early = build("1939-09-01");
    let late = build("1940-07-01");
    assert_eq!(
        early.atlas.signature.interaction,
        late.atlas.signature.interaction
    );
    assert_eq!(early.atlas.places.len(), 23);
    assert_eq!(late.opening.scenario().regions.len(), 50);
    assert!(late.atlas.places.iter().any(|p| p.matches("Bruxelles")));
    let mut h = MapHost::new(late.opening).unwrap();
    h.switch("ns:deu").unwrap();
    let v = h.view().unwrap();
    let r = &v.regions["ns:r_calais"];
    assert_eq!(r.owner, "ns:fra");
    assert_eq!(r.controller, "ns:deu");
    assert!(r.stock.is_some());
    assert!(h.repair("ns:sea", 2000).is_err());
    h.repair("ns:r_calais", 2000).unwrap();
    h.step(23).unwrap();
    let save = h.engine.local().unwrap().save_json().unwrap();
    h.switch("ns:fra").unwrap();
    assert!(
        h.view()
            .unwrap()
            .regions
            .values()
            .all(|r| r.stock.is_none())
    );
    assert!(h.repair("ns:r_calais", 2000).is_err());
    h.engine = Runtime::Direct(Box::new(
        Engine::restore_json(h.content.as_ref().clone(), &save).unwrap(),
    ));
    h.switch("ns:deu").unwrap();
    assert_eq!(h.view().unwrap().regions["ns:r_calais"].repair, Some(2000));
    assert!(Engine::restore_json(early.opening.clone(), &save).is_err());
    let mut other = MapHost::new(early.opening).unwrap();
    other.step(48).unwrap();
    assert_eq!(
        other.view().unwrap().regions["ns:r_calais"].controller,
        "ns:fra"
    );
}

#[test]
fn map_relocates_only_the_participants_and_removes_other_seats_markers() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea");
    for day in ["1939-09-01", "1940-07-01"] {
        let scenario = game_content::map::compile_file(&path.join("map.json"), day, 512, None)
            .unwrap()
            .with_army(game_content::army::ArmyPack::load(&path.join("army.json")).unwrap())
            .unwrap();
        let mut h = MapHost::new(scenario.opening).unwrap();
        h.switch("ns:gbr").unwrap();
        let target = h.region("ns:r_dover").unwrap();
        let cmd = ArmyOrder::March {
            force: Force::Command("ns:first".into()),
            to: target,
            garrison: true,
        };
        assert_eq!(h.issue(cmd).unwrap(), Decision::Applied);
        h.step(26).unwrap();
        assert_eq!(h.view().unwrap().regions["ns:r_dover"].units, 1);
        h.step(1).unwrap();
        let v = h.view().unwrap();
        assert_eq!(v.regions["ns:r_dover"].units, 3);
        assert_eq!(v.regions["ns:r_london"].units, 1);
        let a = v.army.unwrap();
        assert_eq!(a.garrisons.len(), 1);
        assert_eq!(a.garrisons[0].personnel, 7680);
        h.switch("ns:fra").unwrap();
        let other = h.view().unwrap();
        assert_eq!(other.regions["ns:r_dover"].units, 0);
        assert!(other.army.unwrap().garrisons.is_empty());
        assert_eq!(h.region("ns:sea"), None);
    }
}

#[test]
fn controller_view_follows_seat_and_manual_takeover() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.joint/map.json");
    let mut host = MapHost::new(
        game_content::map::compile_file(&path, "1939-09-01", 4, None)
            .unwrap()
            .opening,
    )
    .unwrap();
    let order = ControlOrder::National(Mandate {
        stock_target: Some(2),
        repair_max_bp: 500,
        ..Default::default()
    });
    assert_eq!(host.control(order).unwrap(), Decision::Applied);
    assert_eq!(host.auto_advance(24).unwrap(), AutoStop::Limit);
    assert!(host.ai().unwrap().active.is_some());
    host.switch("demo:b").unwrap();
    assert!(host.ai().unwrap().plan.is_none());
    host.switch("demo:a").unwrap();
    assert_eq!(
        host.control(ControlOrder::Manual).unwrap(),
        Decision::Applied
    );
    host.step(1).unwrap();
    assert!(host.ai().unwrap().active.is_none());
}

#[path = "domestic.rs"]
mod domestic;
pub use domestic::{StrategyOrder, StrategyOrder as DomesticOrder};
