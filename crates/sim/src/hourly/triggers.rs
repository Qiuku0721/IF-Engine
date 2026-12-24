use super::{
    Engine, GovernmentId, RegionId, State, Transition, UnitId, government::Administration,
};
use game_content::{Effect, Result, Validated};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRecord {
    pub id: String,
    pub tick: u64,
    pub outcome: String,
    pub quantity: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bonus {
    source: String,
    region: usize,
    start: u32,
    end: u32,
    bp: i64,
    cap: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Crisis {
    pub(super) organization: u16,
    pub(super) grievance: u16,
    pub(super) preparation: Option<u16>,
    pub(super) cooldown: u32,
    pub(super) resolved: bool,
}
impl Crisis {
    pub(super) fn new(organization: u16, grievance: u16) -> Self {
        Self {
            organization,
            grievance,
            preparation: None,
            cooldown: 0,
            resolved: false,
        }
    }
    pub(super) fn alert(&self) -> bool {
        !self.resolved
            && (self.preparation.is_some() || (self.organization >= 30 && self.grievance >= 40))
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Runtime {
    pub(super) crises: Vec<Crisis>,
    records: Vec<EventRecord>,
    bonuses: Vec<Bonus>,
    planned: Vec<Transition>,
}

impl Runtime {
    pub(super) fn with_crises(crises: Vec<Crisis>) -> Self {
        Self {
            crises,
            ..Self::default()
        }
    }
    pub(super) fn validate(&self, content: &Validated, tick: u64) -> Result<()> {
        let x = content.extensions();
        if self.crises.len() != x.parties.len()
            || self.crises.iter().any(|c| {
                c.grievance > 100
                    || c.organization > 100
                    || c.preparation.is_some_and(|p| p > 100)
                    || c.cooldown > content.scenario().days.saturating_add(31)
            })
            || self.records.iter().any(|e| {
                e.tick >= tick
                    || (!x.triggers.iter().any(|t| t.id == e.id)
                        && !x.parties.iter().any(|p| p.id == e.id))
            })
            || self.bonuses.iter().any(|b| {
                b.region >= content.scenario().regions.len()
                    || b.start >= b.end
                    || !x.triggers.iter().any(|t| t.id == b.source)
            })
            || (!self.planned.is_empty() && tick.is_multiple_of(24))
        {
            return Err("invalid saved event state".into());
        }
        Ok(())
    }
}

impl Administration {
    pub(super) fn modifiers_at(&self, i: usize, day: u32) -> Vec<(String, i64, Option<u64>)> {
        self.runtime
            .bonuses
            .iter()
            .filter(|b| b.region == i && b.start <= day && day < b.end)
            .map(|b| (b.source.clone(), b.bp, b.cap))
            .collect()
    }
    pub(super) fn output(&self, i: usize, day: u32) -> Result<(i128, u64)> {
        self.runtime
            .bonuses
            .iter()
            .filter(|b| b.region == i && b.start <= day && day < b.end)
            .try_fold((0i128, u64::MAX), |(bp, cap), b| {
                Ok((
                    bp.checked_add(i128::from(b.bp))
                        .ok_or("modifier overflow")?,
                    cap.min(b.cap.unwrap_or(u64::MAX)),
                ))
            })
    }
}

impl Engine {
    /// Host audit log. Private evaluation details never enter a seat view.
    pub fn events_log(&self) -> &[EventRecord] {
        &self.state.admin.runtime.records
    }
}

fn region(content: &Validated, id: &str) -> usize {
    content
        .scenario()
        .regions
        .binary_search_by(|r| r.id.as_str().cmp(id))
        .expect("validated region")
}

impl State {
    pub(super) fn events(&mut self, content: &Validated) -> Result<()> {
        let day = (self.next_tick / 24 + 1) as u32;
        let x = content.extensions();
        self.admin.runtime.bonuses.retain(|b| b.end >= day);
        self.admin
            .expire_laws(content, day, self.next_tick, &self.governments);
        let mut requests = BTreeMap::<usize, Vec<(usize, usize, u64)>>::new();
        let start = x.triggers.partition_point(|t| t.day < day);
        for t in x.triggers[start..].iter().take_while(|t| t.day == day) {
            let from = region(content, &t.region);
            let g = self.regions[from].controller;
            let mut entry = EventRecord {
                id: t.id.clone(),
                tick: self.next_tick,
                outcome: "applied".into(),
                quantity: 0,
            };
            if t.after.as_ref().is_some_and(|id| {
                !self
                    .admin
                    .runtime
                    .records
                    .iter()
                    .any(|record| &record.id == id && record.outcome == "applied")
            }) {
                entry.outcome = "prerequisite not fulfilled".into();
            } else if self.regions[from].industry.stock < t.min_stock {
                entry.outcome = "below minimum stock".into();
            } else if t.controller.as_ref().is_some_and(|name| {
                self.governments[g.slot as usize].country != super::country(content, name)
            }) {
                entry.outcome = "controller changed".into();
            } else if matches!(t.effect, Effect::Succession | Effect::Split { .. })
                && self
                    .admin
                    .runtime
                    .planned
                    .iter()
                    .any(|change| change.subject() == g)
            {
                return Err(format!(
                    "competing government changes on day {day}, including {}",
                    t.id
                ));
            } else {
                match &t.effect {
                    Effect::Transfer { to, amount } => {
                        let target = region(content, to);
                        if self.regions[target].controller != g {
                            entry.outcome = "foreign destination".into();
                        } else {
                            requests.entry(from).or_default().push((
                                self.admin.runtime.records.len(),
                                target,
                                *amount,
                            ));
                        }
                    }
                    Effect::Production {
                        basis_points,
                        days,
                        cap,
                    } => {
                        self.admin.runtime.bonuses.push(Bonus {
                            source: t.id.clone(),
                            region: from,
                            start: day,
                            end: day + days,
                            bp: *basis_points,
                            cap: *cap,
                        });
                    }
                    Effect::Succession => self.admin.runtime.planned.push(Transition::Succeed(g)),
                    Effect::Split { regions, units } => {
                        let change = Transition::Partition {
                            from: g,
                            regions: regions
                                .iter()
                                .map(|id| RegionId(region(content, id) as u32))
                                .collect(),
                            units: units
                                .iter()
                                .map(|id| {
                                    UnitId(
                                        x.units.binary_search_by(|u| u.id.cmp(id)).unwrap() as u32
                                    )
                                })
                                .collect(),
                        };
                        if self.check_change(&change).is_err() {
                            entry.outcome = "invalid partition".into();
                        } else {
                            self.admin.runtime.planned.push(change);
                        }
                    }
                }
            }
            self.admin.runtime.records.push(entry);
        }
        // Incoming stock cannot fund transfers at the same boundary.
        let mut incoming = vec![0u64; self.regions.len()];
        for (from, group) in requests {
            let stock = &mut self.regions[from].industry.stock;
            let shares = crate::allocate(*stock, &group.iter().map(|r| r.2).collect::<Vec<_>>())?;
            for ((index, to, asked), q) in group.into_iter().zip(shares) {
                *stock -= q;
                incoming[to] = super::add(incoming[to], q)?;
                let entry = &mut self.admin.runtime.records[index];
                entry.quantity = q;
                if q < asked {
                    entry.outcome = "rationed".into();
                }
            }
        }
        for (r, n) in self.regions.iter_mut().zip(incoming) {
            r.industry.stock = super::add(r.industry.stock, n)?;
        }
        Ok(())
    }

    pub(super) fn politics(&mut self, content: &Validated, host: Option<Transition>) -> Result<()> {
        let mut planned = std::mem::take(&mut self.admin.runtime.planned);
        if let Some(request) = host {
            if planned
                .iter()
                .any(|change| change.subject() == request.subject())
            {
                return Err("host and pack proposed simultaneous government changes".into());
            }
            planned.push(request);
        }
        let day = (self.next_tick / 24 + 1) as u32;
        let x = content.extensions();
        self.admin.recover_interest_groups();
        self.admin
            .apply_person_effects(self.next_tick, content, &self.regions)?;
        for (index, party) in x.parties.iter().enumerate() {
            let crisis = &mut self.admin.runtime.crises[index];
            if crisis.resolved || crisis.cooldown > day {
                continue;
            }
            crisis.organization = (crisis.organization + 1).min(100);
            if day.is_multiple_of(7) {
                crisis.grievance = crisis.grievance.saturating_sub(2);
            }
            if crisis.grievance < 30 {
                crisis.preparation = None;
            }
            if !crisis.alert() {
                continue;
            }
            let extra = crisis.grievance.saturating_sub(40);
            let sample = |kind| draw(content.scenario().seed, self.next_tick, &party.id, kind);
            let Some(ready) = &mut crisis.preparation else {
                if sample("prepare") < (20 * extra + 10 * crisis.organization).min(2000) {
                    crisis.preparation = Some(0);
                }
                continue;
            };
            *ready = ready.saturating_add((crisis.organization / 20).max(1));
            if *ready < 20 || day == content.scenario().days {
                continue;
            }
            let slot = super::country(content, &party.country).0;
            let g = GovernmentId {
                slot,
                generation: self.governments[slot as usize].generation,
            };
            if planned.iter().any(|change| change.subject() == g) {
                continue;
            }
            let mut loyal = Vec::new();
            let mut resistance = false;
            let mut capital = false;
            for (i, u) in x.units.iter().enumerate() {
                if self.army.as_ref().map_or_else(
                    || self.people.as_ref().map_or(u.personnel, |p| p.personnel[i]),
                    |a| a.counts(i).0,
                ) == 0
                    || self.admin.owners[i] != Some(g)
                    || u.loyalty.as_deref() == Some("neutral")
                {
                    continue;
                }
                if u.loyalty.as_ref() == Some(&party.id) {
                    loyal.push(UnitId(i as u32));
                    capital |= self.army.as_ref().map_or(&u.region, |a| {
                        &content.scenario().regions[a.position(i).0 as usize].id
                    }) == &party.capital;
                } else {
                    resistance = true;
                }
            }
            let support = if loyal.is_empty() {
                0
            } else {
                party.armed_backing
            };
            if sample("act") >= (25 * extra + 15 * support).min(3500) {
                continue;
            }
            let territories: Vec<_> = party
                .regions
                .iter()
                .map(|id| RegionId(region(content, id) as u32))
                .filter(|id| self.regions[id.0 as usize].controller == g)
                .collect();
            let outcome = if capital
                && !resistance
                && territories.contains(&RegionId(region(content, &party.capital) as u32))
            {
                planned.push(Transition::Succeed(g));
                "succession"
            } else if !loyal.is_empty()
                && resistance
                && !territories.is_empty()
                && territories.len() < self.regions.iter().filter(|r| r.controller == g).count()
            {
                planned.push(Transition::Partition {
                    from: g,
                    regions: territories,
                    units: loyal,
                });
                "partition"
            } else {
                "failed"
            };
            crisis.resolved = outcome != "failed";
            crisis.cooldown = day + 31;
            crisis.preparation = None;
            self.admin.runtime.records.push(EventRecord {
                id: party.id.clone(),
                tick: self.next_tick,
                outcome: outcome.into(),
                quantity: 0,
            });
        }
        planned.sort_by_key(|change| change.subject().slot);
        let mut iter = planned.into_iter();
        self.pending = iter.next();
        self.additional = iter.collect();
        Ok(())
    }
}

// Domain-separated reproducible draw with rejection of the incomplete tail.
fn draw(seed: u64, tick: u64, party: &str, kind: &str) -> u16 {
    for sequence in 0u64.. {
        let hash =
            blake3::hash(format!("rules-v1.0/{seed}/{tick}/{party}/{kind}/{sequence}").as_bytes());
        let n = u32::from_le_bytes(hash.as_bytes()[..4].try_into().unwrap());
        if n < 4_294_960_000 {
            return (n % 10000) as u16;
        }
    }
    unreachable!()
}
