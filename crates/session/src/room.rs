//! Transport-independent authoritative room. Time is supplied in monotonic
//! milliseconds. A connection can never nominate the sender of an order.
use game_content::{Result, Validated};
use game_sim::hourly::*;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

mod sync;
pub use game_protocol::{Cache, Command, Frame, Manifest, PROTOCOL, Records, Stamp, Ticket};
mod checkpoint;
mod local;
pub use local::LocalClock;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub grace_ms: u64,
    pub caretaker: bool,
    pub shared_clock: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            grace_ms: 30_000,
            caretaker: false,
            shared_clock: false,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    name: String,
    seat: SeatId,
    proof: String,
}
pub fn proof(key: &str) -> String {
    blake3::hash(key.as_bytes()).to_hex().to_string()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    automatic: bool,
    actor: Option<usize>,
    command: Command,
}
#[derive(Clone)]
struct Order {
    actor: usize,
    intent: Intent,
    ticket: Ticket,
}

#[derive(Clone, Default)]
struct Link {
    connection: Option<u64>,
    ready: bool,
    away_since: u64,
}
#[derive(Clone)]
pub struct Room {
    local: bool,
    execution: game_sim::Execution,
    manifest: Manifest,
    settings: Settings,
    members: Vec<Member>,
    links: Vec<Link>,
    epoch: String,
    version: u64,
    speed: u8,
    started: bool,
    last_ms: u64,
    engine: Engine,
    origin: std::sync::Arc<String>,
    journal: Vec<Entry>,
    orders: Vec<Order>,
    pending: usize,
}
fn answers(intent: &Intent, stop: AutoStop) -> bool {
    match (intent, stop) {
        (Intent::Event(c), AutoStop::Event(id)) => c.instance == id,
        (Intent::Diplomacy(c), AutoStop::Treaty(id)) => match c.order {
            DiplomaticOrder::Approve { revision, .. }
            | DiplomaticOrder::Reject { revision }
            | DiplomaticOrder::Revise { revision, .. } => revision == id,
            _ => false,
        },
        _ => false,
    }
}
fn limited() -> ControlOrder {
    ControlOrder::Delegate(Mandate {
        stock_target: Some(100),
        repair_max_bp: 1500,
        ..Default::default()
    })
}
impl Room {
    /// The first invited country owns the clock. Only digests of independent
    /// random invitations are retained. A new boot always needs a new epoch.
    pub fn new(
        content: Validated,
        invites: Vec<(String, String)>,
        settings: Settings,
        epoch: String,
        save: Option<&str>,
    ) -> Result<Self> {
        Self::build(content, invites, settings, epoch, save, false)
    }
    fn build(
        content: Validated,
        invites: Vec<(String, String)>,
        settings: Settings,
        epoch: String,
        save: Option<&str>,
        local: bool,
    ) -> Result<Self> {
        let mut members = vec![];
        for (name, hash) in invites {
            if content.computer(&name) {
                return Err("computer seat is reserved".into());
            }
            let index = content
                .scenario()
                .countries
                .iter()
                .position(|x| x == &name)
                .ok_or("unknown country")?;
            if members
                .iter()
                .any(|m: &Member| m.name == name || (!local && m.proof == hash))
                || (if local {
                    !hash.is_empty()
                } else {
                    blake3::Hash::from_hex(&hash).is_err()
                })
            {
                return Err("duplicate or invalid invitation".into());
            }
            members.push(Member {
                name,
                seat: SeatId(index as u32),
                proof: hash,
            });
        }
        if members.is_empty()
            || (!local && !(2..=4).contains(&members.len()))
            || epoch.is_empty()
            || settings.grace_ms > 3_600_000
        {
            return Err("expected 2-4 invitations, an epoch and grace <= 1 hour".into());
        }
        let manifest = Manifest::new(&content);
        let engine = if let Some(json) = save {
            Engine::restore_json(content, json)?
        } else {
            Engine::new(content)?
        };
        let origin = std::sync::Arc::new(engine.save_json()?);
        Ok(Self {
            local,
            execution: game_sim::Execution::Serial,
            manifest,
            settings,
            links: vec![Link::default(); members.len()],
            members,
            epoch,
            version: 1,
            speed: 0,
            started: false,
            last_ms: 0,
            engine,
            origin,
            journal: vec![],
            orders: vec![],
            pending: 0,
        })
    }
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn epoch(&self) -> &str {
        &self.epoch
    }
    pub fn version(&self) -> u64 {
        self.version
    }
    pub fn world(&self) -> Result<String> {
        self.engine.save_json()
    }
    pub fn tick(&self) -> u64 {
        self.engine.next_tick()
    }
    fn actor(&self, id: u64) -> Result<usize> {
        self.links
            .iter()
            .position(|l| l.connection == Some(id))
            .ok_or("join first".into())
    }
    fn away_ai(&self, i: usize, now: u64) -> bool {
        let l = &self.links[i];
        self.started
            && self.settings.caretaker
            && l.connection.is_none()
            && now.saturating_sub(l.away_since) >= self.settings.grace_ms
    }
    pub fn lobby(&self, now: u64) -> serde_json::Value {
        let seats: Vec<_> = self
            .members
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let l = &self.links[i];
                serde_json::json!({"country":m.name,"host":i==0,"online":l.connection.is_some(),
            "ready":l.ready,"caretaker":self.away_ai(i,now)})
            })
            .collect();
        serde_json::json!({"seats":seats,"settings":self.settings,"started":self.started,
            "speed":self.speed,"tick":self.tick(),"paused":self.speed==0 || self.blocked(now).is_err()})
    }
    pub fn join(
        &mut self,
        id: u64,
        name: &str,
        key: &str,
        client: &Manifest,
        now: u64,
    ) -> Result<()> {
        self.manifest.check(client)?;
        let i = self
            .members
            .iter()
            .position(|m| m.name == name && m.proof == proof(key))
            .ok_or("invalid invitation")?;
        if self.actor(id).is_ok() || self.links[i].connection.is_some() {
            return Err("already connected".into());
        }
        // Only relinquish the temporary mandate created by this room. A player's
        // existing or pending delegation remains theirs across a lost connection.
        if self.started
            && self.temporary(i)?
            && !self.orders[self.pending..]
                .iter()
                .any(|o| o.actor == i && matches!(o.intent, Intent::Control(_)))
            && self.engine.auto_stop(self.members[i].seat)? != AutoStop::Finished
        {
            self.control(i, ControlOrder::Manual)?;
        }
        self.links[i] = Link {
            connection: Some(id),
            ready: self.started,
            away_since: 0,
        };
        self.last_ms = now;
        self.version += 1;
        Ok(())
    }
    pub fn leave(&mut self, id: u64, now: u64) {
        if let Ok(i) = self.actor(id) {
            self.links[i] = Link {
                away_since: now,
                ..Default::default()
            };
            self.last_ms = now;
            self.version += 1;
        }
    }
    fn temporary(&self, i: usize) -> Result<bool> {
        let v = self.engine.ai_view(self.members[i].seat)?;
        Ok(v.pending.or(v.active).is_some_and(|c| {
            !matches!(c.order, ControlOrder::Manual)
                && self
                    .orders
                    .iter()
                    .rev()
                    .any(|o| o.actor == i && o.ticket.automatic && o.ticket.request == c.request)
        }))
    }
    fn next(&self, i: usize) -> Result<u64> {
        let n = self.engine.next_request(self.members[i].seat)?;
        Ok(self
            .orders
            .iter()
            .rev()
            .find(|o| o.actor == i)
            .map_or(n, |o| n.max(o.ticket.request + 1)))
    }
    fn control(&mut self, i: usize, order: ControlOrder) -> Result<()> {
        let v = self.engine.ai_view(self.members[i].seat)?;
        let intent = Intent::Control(SetControl {
            government: v.government,
            request: self.next(i)?,
            order,
        });
        self.enqueue(i, v.tick, intent, true)?;
        Ok(())
    }
    fn enqueue(&mut self, i: usize, tick: u64, intent: Intent, automatic: bool) -> Result<Ticket> {
        let request = intent.request();
        if let Some(o) = self
            .orders
            .iter()
            .rev()
            .find(|o| o.actor == i && o.ticket.request == request)
        {
            return if !automatic
                && !o.ticket.automatic
                && o.intent == intent
                && o.ticket.tick == tick
            {
                Ok(o.ticket.clone())
            } else {
                Err("request conflict".into())
            };
        }
        if !self.started || tick != self.tick() {
            return Err("stale hour or lobby".into());
        }
        let seat = self.members[i].seat;
        let view = self.engine.view(seat)?;
        if tick >= view.end_tick || !view.authority.choices.is_empty() {
            return Err("finished or awaiting side".into());
        }
        if intent.government() != view.government {
            return Err("stale government".into());
        }
        if request != self.next(i)? || request == u64::MAX {
            return Err("stale or unexpected request".into());
        }
        let answering = self
            .engine
            .decisions(seat)?
            .into_iter()
            .any(|stop| answers(&intent, stop));
        if !automatic && !answering && self.orders.len() - self.pending >= 128 {
            return Err("hour queue full".into());
        }
        // Reject unavailable modules and transaction errors before publishing
        // acceptance. Ordinary game refusals still settle as ordered receipts.
        let mut trial = self.batch();
        trial.push((seat, intent.clone()));
        let receipts = self
            .engine
            .clone()
            .step_batch(&trial, self.execution)
            .map_err(|_| "invalid hour batch")?;
        if answering
            && receipts
                .last()
                .is_none_or(|r| r.decision != Decision::Applied)
        {
            return Err("invalid decision".into());
        }
        let ticket = Ticket {
            sequence: self.journal.len() as u64 + 1,
            tick,
            request,
            automatic,
            receipt: None,
        };
        self.record(
            Some(i),
            Command::Submit {
                tick,
                intent: Box::new(intent.clone()),
            },
        );
        self.journal.last_mut().unwrap().automatic = automatic;
        self.orders.push(Order {
            actor: i,
            intent,
            ticket: ticket.clone(),
        });
        Ok(ticket)
    }
    fn batch(&self) -> Vec<(SeatId, Intent)> {
        self.orders[self.pending..]
            .iter()
            .map(|o| (self.members[o.actor].seat, o.intent.clone()))
            .collect()
    }
    fn record(&mut self, actor: Option<usize>, command: Command) {
        self.journal.push(Entry {
            actor,
            command,
            automatic: false,
        });
        self.version += 1;
    }
    fn blocked(&self, now: u64) -> Result<()> {
        if !self.started {
            return Err("lobby".into());
        }
        for (i, m) in self.members.iter().enumerate() {
            if self.links[i].connection.is_none() && !self.away_ai(i, now) {
                return Err("waiting for reconnect".into());
            }
            for stop in self.engine.decisions(m.seat)? {
                if !self.orders[self.pending..]
                    .iter()
                    .any(|o| o.actor == i && answers(&o.intent, stop))
                {
                    return Err("decision required or campaign finished".into());
                }
            }
        }
        Ok(())
    }
    fn step(&mut self, actor: Option<usize>, now: u64) -> Result<()> {
        self.blocked(now)?;
        for i in 0..self.members.len() {
            if !self.away_ai(i, now) {
                continue;
            }
            let seat = self.members[i].seat;
            let ai = self.engine.ai_view(seat)?;
            if ai.active.is_none()
                && ai.pending.is_none()
                && ai.tick + 1 < self.engine.view(seat)?.end_tick
                && !self.orders[self.pending..]
                    .iter()
                    .any(|o| o.actor == i && matches!(o.intent, Intent::Control(_)))
            {
                self.control(i, limited())?;
            }
        }
        self.settle(actor)?;
        self.last_ms = now;
        Ok(())
    }
    fn settle(&mut self, actor: Option<usize>) -> Result<()> {
        let receipts = self.engine.step_batch(&self.batch(), self.execution)?;
        for (order, receipt) in self.orders[self.pending..].iter_mut().zip(receipts) {
            order.ticket.receipt = Some(receipt);
        }
        self.pending = self.orders.len();
        self.record(actor, Command::Step);
        Ok(())
    }
    pub fn due(&self, now: u64) -> bool {
        self.speed > 0 && now.saturating_sub(self.last_ms) >= 1000 / u64::from(self.speed)
    }
    pub fn pause_on_error(&mut self) {
        self.speed = 0;
        self.version += 1;
    }
    pub fn pulse(&mut self, now: u64) -> Result<()> {
        if self.speed == 0 || self.blocked(now).is_err() {
            self.last_ms = now;
            return Ok(());
        }
        if now.saturating_sub(self.last_ms) >= 1000 / u64::from(self.speed) {
            self.step(None, now)?
        }
        Ok(())
    }
    pub fn command(
        &mut self,
        id: u64,
        version: u64,
        cmd: Command,
        now: u64,
    ) -> Result<Option<Ticket>> {
        let i = self.actor(id)?;
        if let Command::Submit { tick, intent } = cmd {
            return self.enqueue(i, tick, *intent, false).map(Some);
        }
        // A running clock can outrun polling. An authorized pause is safe
        // against an older view because it never advances simulation time.
        if version != self.version && cmd != Command::Speed(0) {
            return Err("stale room version, sync first".into());
        }
        let clock = i == 0 || self.settings.shared_clock;
        match cmd {
            Command::Ready(value) if !self.started => self.links[i].ready = value,
            Command::Start if i == 0 && !self.started && self.links.iter().all(|l| l.ready) => {
                self.started = true
            }
            Command::Speed(value @ (0 | 1 | 2 | 4)) if self.started && clock => self.speed = value,
            Command::Step if clock && self.speed == 0 => {
                self.step(Some(i), now)?;
                return Ok(None);
            }
            Command::Side(g) if self.started => self.engine.choose_side(self.members[i].seat, g)?,
            _ => return Err("permission, readiness or clock state denied".into()),
        }
        self.last_ms = now;
        self.record(Some(i), cmd);
        Ok(None)
    }
}
