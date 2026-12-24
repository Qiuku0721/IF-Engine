//! Seat-facing contracts shared by local and remote sessions. No sockets or UI.
mod map;
use game_content::{LockedPack, Result, Validated, check_lock};
use game_sim::hourly::*;
pub use game_sim::hourly::{
    ArmyOrder, ControlOrder, Decision, DiplomaticOrder, Force, GovernmentId, Mandate, Posture,
    campaign,
    diplomacy::{Clause, DiplomacyView, Status, Terms},
    relief,
};
pub use map::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
pub const PROTOCOL: u32 = 1;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub protocol: u32,
    pub game: String,
    pub rules: String,
    pub api: u32,
    pub packs: Vec<LockedPack>,
    pub digest: String,
}
impl Manifest {
    pub fn new(c: &Validated) -> Self {
        Self {
            protocol: PROTOCOL,
            game: env!("CARGO_PKG_VERSION").into(),
            rules: Engine::rules_capability(c).into(),
            api: 1,
            packs: c.profile().packs.clone(),
            digest: c.digest(),
        }
    }
    pub fn check(&self, other: &Self) -> Result<()> {
        if self.protocol != other.protocol {
            return Err(format!("expected protocol {}", self.protocol));
        }
        if self.game != other.game {
            return Err(format!("expected game {}", self.game));
        }
        if self.rules != other.rules {
            return Err(format!("expected rules {}", self.rules));
        }
        if self.api != other.api {
            return Err(format!("expected content API {}", self.api));
        }
        check_lock(&self.packs, &other.packs)?;
        if self.digest != other.digest {
            return Err(format!(
                "scenario digest mismatch, import original content {}",
                self.digest
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Ready(bool),
    Start,
    Speed(u8),
    Step,
    Side(GovernmentId),
    Submit { tick: u64, intent: Box<Intent> },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub sequence: u64,
    pub tick: u64,
    pub request: u64,
    pub automatic: bool,
    pub receipt: Option<Receipt>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invitation {
    pub country: String,
    pub key: String,
}

pub type Records = BTreeMap<String, Value>;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Stamp {
    pub epoch: String,
    pub connection: u64,
    pub seat: SeatId,
    pub government: GovernmentId,
    pub revision: u64,
    pub version: u64,
    pub as_of_ms: u64,
    pub digest: String,
}
impl Stamp {
    pub fn same_stream(&self, b: &Self) -> bool {
        self.epoch == b.epoch
            && self.connection == b.connection
            && self.seat == b.seat
            && self.government == b.government
            && self.revision == b.revision
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Frame {
    pub base: Option<Stamp>,
    pub target: Stamp,
    pub changed: Records,
    pub removed: Vec<String>,
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Cache {
    pub stamp: Option<Stamp>,
    pub data: Records,
}
pub fn digest(data: &Records) -> Result<String> {
    Ok(
        blake3::hash(&serde_json::to_vec(data).map_err(|e| e.to_string())?)
            .to_hex()
            .to_string(),
    )
}
impl Cache {
    /// Reset the cache on a new connection. Within a connection reject late
    /// snapshots, gaps and mismatched bases without partially updating the UI.
    pub fn apply(&mut self, frame: Frame) -> Result<()> {
        if self.stamp.as_ref().is_some_and(|s| {
            s.connection != frame.target.connection
                || s.epoch != frame.target.epoch
                || s.seat != frame.target.seat
                || s.version > frame.target.version
                || s.as_of_ms > frame.target.as_of_ms
        }) {
            return Err("stale snapshot or wrong session".into());
        }
        let mut data = if let Some(base) = frame.base {
            if self.stamp.as_ref() != Some(&base) || !base.same_stream(&frame.target) {
                return Err("missing base, request full snapshot".into());
            }
            self.data.clone()
        } else {
            Records::new()
        };
        for k in frame.removed {
            data.remove(&k);
        }
        data.extend(frame.changed);
        if digest(&data)? != frame.target.digest {
            return Err("view digest mismatch".into());
        }
        self.data = data;
        self.stamp = Some(frame.target);
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub enum StrategyOrder {
    Locate(String),
    OpenWorks,
    OpenDiplomacy,
    Diplomacy(DiplomaticOrder),
    Control(ControlOrder),
    Army(ArmyOrder),
    Joint(JointOrder),
    Budget(Policy),
    People(PeopleOrder),
    Works(EngineeringOrder),
    Event(u64, u32),
    Repair(RegionId, u16),
    Research(TechOrder),
    Side(usize),
}

impl StrategyOrder {
    pub fn intent(
        self,
        government: game_sim::hourly::GovernmentId,
        request: u64,
    ) -> Result<Intent> {
        Ok(match self {
            StrategyOrder::Diplomacy(order) => Intent::Diplomacy(SetDiplomacy {
                request,
                government,
                order,
            }),
            StrategyOrder::Control(order) => Intent::Control(SetControl {
                request,
                government,
                order,
            }),
            StrategyOrder::Army(order) => Intent::Army(SetArmy {
                request,
                government,
                order,
            }),
            StrategyOrder::Joint(order) => Intent::Joint(SetJoint {
                request,
                government,
                order,
            }),
            StrategyOrder::Budget(policy) => Intent::Budget(SetBudget {
                request,
                government,
                policy,
            }),
            StrategyOrder::People(order) => Intent::People(SetPeople {
                request,
                government,
                order,
            }),
            StrategyOrder::Works(order) => Intent::Engineering(SetEngineering {
                request,
                government,
                order,
            }),
            StrategyOrder::Event(instance, option) => Intent::Event(ChooseEvent {
                request,
                government,
                instance,
                option,
            }),
            StrategyOrder::Repair(region, value_bp) => Intent::Repair(SetRepair {
                request,
                government,
                region,
                value_bp,
            }),
            StrategyOrder::Research(order) => Intent::Technology(SetTechnology {
                request,
                government,
                order,
            }),
            StrategyOrder::Side(_) => return Err("side selection is a clock command".into()),
            StrategyOrder::Locate(_) | StrategyOrder::OpenWorks | StrategyOrder::OpenDiplomacy => {
                return Err("navigation is local to the map".into());
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandContext {
    pub tick: u64,
    pub government: GovernmentId,
    pub next_request: u64,
    pub choices: Vec<GovernmentId>,
}
impl CommandContext {
    pub fn prepare(&self, action: StrategyOrder) -> Result<Command> {
        if let StrategyOrder::Side(i) = action {
            return Ok(Command::Side(
                *self.choices.get(i).ok_or("unknown government")?,
            ));
        }
        Ok(Command::Submit {
            tick: self.tick,
            intent: Box::new(action.intent(self.government, self.next_request)?),
        })
    }
}
