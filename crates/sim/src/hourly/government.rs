use super::{
    CountryId, Engine, Government, GovernmentId, Region, RegionId, SeatId, SetRepair, State,
    Transition, UnitId, country,
    triggers::{Crisis, Runtime},
};
use game_content::{CabinetRole, LawGroup, Result, SupportSource, Validated};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Holding {
    pub contract: String,
    pub supplier: GovernmentId,
    pub recipient: GovernmentId,
    pub escrow: u64,
    pub in_transit: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoliticalSupportView {
    pub shares: BTreeMap<String, u32>,
    pub unaffiliated: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NationalSupportView {
    pub shares: BTreeMap<String, u32>,
    pub unaffiliated: u32,
    pub adult_population: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitView {
    pub id: UnitId,
    pub key: String,
    pub personnel: u64,
    pub equipment: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GovernmentView {
    pub country: CountryId,
    pub generation: u64,
    pub available: u64,
    pub units: Vec<UnitView>,
    pub holdings: Vec<Holding>,
    pub choices: Vec<GovernmentId>,
    pub warnings: Vec<String>,
    pub national_support: Option<NationalSupportView>,
    pub laws: Vec<LawView>,
    pub cabinet: Vec<AppointmentView>,
    pub interest_groups: Vec<InterestView>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SupportQuota {
    pub day: u32,
    pub region: usize,
    pub source: SupportSource,
    pub used: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LawState {
    pub group: LawGroup,
    pub level: u8,
    pub since_day: u32,
    pub expires_day: Option<u32>,
    pub renewed_day: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AppointmentState {
    pub role: CabinetRole,
    pub person: Option<String>,
    pub last_effect_day: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct InterestState {
    pub id: String,
    pub grievance: u16,
    pub organization: u16,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterestView {
    pub id: String,
    pub name: String,
    pub grievance: u16,
    pub organization: u16,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PendingAppointment {
    pub government: GovernmentId,
    pub role: CabinetRole,
    pub person: String,
    pub effective_tick: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppointmentView {
    pub role: CabinetRole,
    pub person: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PendingLaw {
    pub government: GovernmentId,
    pub group: LawGroup,
    pub level: u8,
    pub effective_tick: u64,
    pub duration_days: u32,
    pub renew: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawRecord {
    pub tick: u64,
    pub government: GovernmentId,
    pub group: LawGroup,
    pub previous: u8,
    pub current: u8,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawView {
    pub group: LawGroup,
    pub title: String,
    pub levels: [String; 3],
    pub level: u8,
    pub since_day: u32,
    pub expires_day: Option<u32>,
    pub renewal_due: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupportRecord {
    pub event: String,
    pub tick: u64,
    pub region: RegionId,
    pub source: SupportSource,
    pub from: Option<String>,
    pub to: Option<String>,
    pub requested: u32,
    pub transferred: u32,
}

type SupportTransfer = (usize, Option<String>, Option<String>, u32, SupportSource);

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Administration {
    pub(super) cash: Vec<u64>,
    pub(super) owners: Vec<Option<GovernmentId>>,
    pub(super) holdings: Vec<Holding>,
    pub(super) choices: Vec<Vec<GovernmentId>>,
    pub(super) revisions: Vec<u64>,
    pub(super) runtime: Runtime,
    pub(super) queued: BTreeMap<u64, Vec<(SeatId, SetRepair)>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) political_support: Vec<BTreeMap<String, u32>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) political_unaffiliated: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) support_quotas: Vec<SupportQuota>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) support_history: Vec<SupportRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) laws: Vec<Vec<LawState>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) cabinet: Vec<Vec<AppointmentState>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) interest_groups: Vec<Vec<InterestState>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) pending_appointments: Vec<PendingAppointment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) pending_laws: Vec<PendingLaw>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) law_history: Vec<LawRecord>,
}

impl Administration {
    pub(super) fn warnings<'a>(
        &'a self,
        c: &'a Validated,
        country: CountryId,
    ) -> impl Iterator<Item = String> + 'a {
        c.extensions()
            .parties
            .iter()
            .zip(&self.runtime.crises)
            .filter(move |(p, crisis)| {
                crisis.alert() && c.scenario().countries[country.0 as usize] == p.country
            })
            .map(|(p, _)| p.id.clone())
    }
    pub(super) fn is_empty(&self) -> bool {
        self.cash.is_empty()
    }

    pub(super) fn transfer_support_batch(
        &mut self,
        content: &Validated,
        tick: u64,
        event: &str,
        transfers: &[SupportTransfer],
    ) -> Result<()> {
        if transfers.is_empty() {
            return Ok(());
        }
        let day = (tick / 24 + 1) as u32;
        let caps = |source: SupportSource| match source {
            SupportSource::Person => 200u32,
            SupportSource::Policy => 500u32,
            SupportSource::ScarcityOrCrisis => 1000u32,
        };
        let mut allowed: Vec<u32> = transfers.iter().map(|t| t.3).collect();
        let mut by_cap = BTreeMap::<(usize, SupportSource), Vec<usize>>::new();
        for (i, t) in transfers.iter().enumerate() {
            by_cap.entry((t.0, t.4)).or_default().push(i);
        }
        for ((region, source), indexes) in by_cap {
            let already = self
                .support_quotas
                .iter()
                .find(|q| q.day == day && q.region == region && q.source == source)
                .map_or(0, |q| q.used);
            let limit = caps(source).saturating_sub(already);
            scale_indexes(&mut allowed, &indexes, limit);
        }
        let mut by_donor = BTreeMap::<(usize, Option<String>), Vec<usize>>::new();
        for (i, t) in transfers.iter().enumerate() {
            by_donor.entry((t.0, t.1.clone())).or_default().push(i);
        }
        for ((region, donor), indexes) in by_donor {
            let available = if let Some(id) = donor {
                self.political_support
                    .get(region)
                    .and_then(|row| row.get(&id))
                    .copied()
                    .unwrap_or(0)
            } else {
                self.political_unaffiliated
                    .get(region)
                    .copied()
                    .unwrap_or(0)
            };
            scale_indexes(&mut allowed, &indexes, available);
        }
        let mut deltas = BTreeMap::<(usize, Option<String>), i64>::new();
        let mut quota_used = BTreeMap::<(usize, SupportSource), u32>::new();
        for (i, t) in transfers.iter().enumerate() {
            let moved = allowed[i];
            if moved == 0 {
                continue;
            }
            *deltas.entry((t.0, t.1.clone())).or_default() -= i64::from(moved);
            *deltas.entry((t.0, t.2.clone())).or_default() += i64::from(moved);
            *quota_used.entry((t.0, t.4)).or_default() = quota_used
                .get(&(t.0, t.4))
                .copied()
                .unwrap_or(0)
                .saturating_add(moved);
            self.support_history.push(SupportRecord {
                event: event.to_owned(),
                tick,
                region: RegionId(t.0 as u32),
                source: t.4,
                from: t.1.clone(),
                to: t.2.clone(),
                requested: t.3,
                transferred: moved,
            });
        }
        for ((region, id), delta) in deltas {
            let cell = if let Some(id) = id {
                self.political_support[region]
                    .get_mut(&id)
                    .ok_or("unknown support recipient")?
            } else {
                self.political_unaffiliated
                    .get_mut(region)
                    .ok_or("missing unaffiliated support")?
            };
            *cell = u32::try_from(
                i64::from(*cell)
                    .checked_add(delta)
                    .ok_or("support transfer overflow")?,
            )
            .map_err(|_| "support transfer underflow")?;
        }
        for ((region, source), used) in quota_used {
            if let Some(q) = self
                .support_quotas
                .iter_mut()
                .find(|q| q.day == day && q.region == region && q.source == source)
            {
                q.used = q.used.checked_add(used).ok_or("support quota overflow")?;
            } else {
                self.support_quotas.push(SupportQuota {
                    day,
                    region,
                    source,
                    used,
                });
            }
        }
        self.support_quotas
            .sort_by_key(|q| (q.day, q.region, q.source as u8));
        self.support_history
            .sort_by_key(|r| (r.tick, r.event.clone(), r.region.0));
        let _ = content;
        Ok(())
    }

    pub(super) fn interest_views(
        &self,
        content: &Validated,
        government: GovernmentId,
    ) -> Vec<InterestView> {
        let Some(defs) = content
            .extensions()
            .politics
            .as_ref()
            .map(|p| &p.interest_groups)
        else {
            return Vec::new();
        };
        self.interest_groups
            .get(government.slot as usize)
            .into_iter()
            .flatten()
            .filter_map(|state| {
                defs.iter()
                    .find(|d| d.id == state.id)
                    .map(|d| InterestView {
                        id: d.id.clone(),
                        name: d.name.clone(),
                        grievance: state.grievance,
                        organization: state.organization,
                    })
            })
            .collect()
    }
    pub(super) fn cabinet_views(&self, government: GovernmentId) -> Vec<AppointmentView> {
        self.cabinet
            .get(government.slot as usize)
            .map(|v| {
                v.iter()
                    .map(|a| AppointmentView {
                        role: a.role,
                        person: a.person.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    pub(super) fn schedule_appointment(
        &mut self,
        government: GovernmentId,
        role: CabinetRole,
        person: String,
        tick: u64,
    ) -> Result<()> {
        let et = tick.checked_add(1).ok_or("appointment tick overflow")?;
        self.pending_appointments
            .retain(|p| !(p.government == government && p.role == role && p.effective_tick == et));
        self.pending_appointments.push(PendingAppointment {
            government,
            role,
            person,
            effective_tick: et,
        });
        self.pending_appointments
            .sort_by_key(|p| (p.effective_tick, p.government.slot, p.role));
        Ok(())
    }
    pub(super) fn apply_appointments(
        &mut self,
        tick: u64,
        content: &Validated,
        governments: &[Government],
    ) -> Result<()> {
        let pending = std::mem::take(&mut self.pending_appointments);
        let mut later = Vec::new();
        let day = (tick / 24 + 1) as u32;
        for p in pending {
            if p.effective_tick > tick {
                later.push(p);
                continue;
            }
            let country = governments
                .get(p.government.slot as usize)
                .ok_or("unknown appointment government")?
                .country;
            let def = content
                .extensions()
                .politics
                .as_ref()
                .and_then(|x| x.persons.iter().find(|x| x.id == p.person))
                .ok_or("unknown political person")?;
            if def.country != content.scenario().countries[country.0 as usize]
                || !def.roles.contains(&p.role)
                || day < def.active_days[0]
                || day > def.active_days[1]
            {
                return Err("political person is not eligible for this appointment".into());
            }
            let cabinet = self
                .cabinet
                .get_mut(p.government.slot as usize)
                .ok_or("missing cabinet")?;
            if cabinet
                .iter()
                .any(|a| a.person.as_deref() == Some(&p.person) && a.role != p.role)
            {
                return Err("political person already holds another cabinet role".into());
            }
            let slot = cabinet
                .iter_mut()
                .find(|a| a.role == p.role)
                .ok_or("unknown cabinet role")?;
            slot.person = Some(p.person);
            slot.last_effect_day = day.saturating_sub(1);
        }
        self.pending_appointments = later;
        Ok(())
    }
    pub(super) fn recover_interest_groups(&mut self) {
        for groups in &mut self.interest_groups {
            for group in groups {
                group.organization = group.organization.saturating_add(1).min(100);
            }
        }
    }

    pub(super) fn apply_person_effects(
        &mut self,
        tick: u64,
        content: &Validated,
        regions: &[Region],
    ) -> Result<()> {
        let day = (tick / 24 + 1) as u32;
        let Some(politics) = content.extensions().politics.as_ref() else {
            return Ok(());
        };
        let mut batches = Vec::<(
            String,
            Vec<(usize, Option<String>, Option<String>, u32, SupportSource)>,
        )>::new();
        for (slot, cabinet) in self.cabinet.iter_mut().enumerate() {
            for appointment in cabinet {
                if appointment.last_effect_day >= day {
                    continue;
                }
                appointment.last_effect_day = day;
                let Some(id) = &appointment.person else {
                    continue;
                };
                let Some(person) = politics.persons.iter().find(|p| &p.id == id) else {
                    continue;
                };
                let Some(target) = &person.support_party else {
                    continue;
                };
                if day < person.active_days[0]
                    || day > person.active_days[1]
                    || person.daily_support == 0
                {
                    continue;
                }
                let effects = content
                    .scenario()
                    .regions
                    .iter()
                    .enumerate()
                    .filter(|(i, def)| {
                        regions
                            .get(*i)
                            .is_some_and(|r| r.controller.slot as usize == slot)
                            && def.owner == person.country
                    })
                    .map(|(i, _)| {
                        (
                            i,
                            None,
                            Some(target.clone()),
                            u32::from(person.daily_support),
                            SupportSource::Person,
                        )
                    })
                    .collect::<Vec<_>>();
                batches.push((id.clone(), effects));
            }
        }
        for (person, effects) in batches {
            self.transfer_support_batch(content, tick, &format!("appointment:{person}"), &effects)?;
        }
        Ok(())
    }

    pub(super) fn law_views(
        &self,
        content: &Validated,
        government: GovernmentId,
        tick: u64,
    ) -> Vec<LawView> {
        let Some(politics) = content.extensions().politics.as_ref() else {
            return Vec::new();
        };
        let day_now = (tick / 24 + 1) as u32;
        let Some(states) = self.laws.get(government.slot as usize) else {
            return Vec::new();
        };
        politics
            .laws
            .iter()
            .filter_map(|definition| {
                let state = states.iter().find(|law| law.group == definition.group)?;
                Some(LawView {
                    group: state.group,
                    title: definition.title.clone(),
                    levels: definition.levels.clone(),
                    level: state.level,
                    since_day: state.since_day,
                    expires_day: state.expires_day,
                    renewal_due: state.expires_day.is_some_and(|d| {
                        d.saturating_sub(day_now) <= definition.renewal_window_days
                    }),
                })
            })
            .collect()
    }

    pub(super) fn schedule_law(
        &mut self,
        content: &Validated,
        government: GovernmentId,
        group: LawGroup,
        level: u8,
        tick: u64,
        duration_days: u32,
    ) -> Result<()> {
        if level > 2 || duration_days > 36500 || self.laws.get(government.slot as usize).is_none() {
            return Err("invalid law change".into());
        }
        let law = content
            .extensions()
            .politics
            .as_ref()
            .and_then(|p| p.laws.iter().find(|law| law.group == group))
            .ok_or("unknown law group")?;
        let cabinet = self
            .cabinet
            .get(government.slot as usize)
            .ok_or("missing cabinet")?;
        if law.required_roles.iter().any(|role| {
            cabinet
                .iter()
                .find(|seat| seat.role == *role)
                .is_none_or(|seat| seat.person.is_none())
        }) {
            return Err("law lacks required cabinet authorization".into());
        }
        let effective_tick = tick.checked_add(1).ok_or("law effective tick overflow")?;
        self.pending_laws.retain(|p| {
            !(p.government == government && p.group == group && p.effective_tick == effective_tick)
        });
        self.pending_laws.push(PendingLaw {
            government,
            group,
            level,
            effective_tick,
            duration_days,
            renew: false,
        });
        self.pending_laws
            .sort_by_key(|p| (p.effective_tick, p.government.slot, p.group));
        Ok(())
    }

    pub(super) fn schedule_law_renewal(
        &mut self,
        content: &Validated,
        government: GovernmentId,
        group: LawGroup,
        tick: u64,
        duration_days: u32,
    ) -> Result<()> {
        let day = (tick / 24 + 1) as u32;
        let definition = content
            .extensions()
            .politics
            .as_ref()
            .and_then(|p| p.laws.iter().find(|l| l.group == group))
            .ok_or("unknown law group")?;
        let state = self
            .laws
            .get(government.slot as usize)
            .and_then(|v| v.iter().find(|l| l.group == group))
            .ok_or("unknown law state")?;
        if duration_days == 0
            || duration_days > 36500
            || definition.renewal_window_days == 0
            || state
                .expires_day
                .is_none_or(|x| x <= day || x.saturating_sub(day) > definition.renewal_window_days)
            || state.renewed_day == Some(day)
        {
            return Err("law is not renewable in the current window".into());
        }
        let effective_tick = tick.checked_add(1).ok_or("law renewal tick overflow")?;
        self.pending_laws.retain(|p| {
            !(p.government == government && p.group == group && p.effective_tick == effective_tick)
        });
        self.pending_laws.push(PendingLaw {
            government,
            group,
            level: state.level,
            effective_tick,
            duration_days,
            renew: true,
        });
        self.pending_laws
            .sort_by_key(|p| (p.effective_tick, p.government.slot, p.group));
        Ok(())
    }

    pub(super) fn apply_pending_laws(
        &mut self,
        tick: u64,
        content: &Validated,
        governments: &[Government],
    ) -> Result<()> {
        let pending = std::mem::take(&mut self.pending_laws);
        let mut later = Vec::new();
        for change in pending {
            if change.effective_tick > tick {
                later.push(change);
                continue;
            }
            let Some(states) = self.laws.get_mut(change.government.slot as usize) else {
                continue;
            };
            let state = states
                .iter_mut()
                .find(|law| law.group == change.group)
                .ok_or("unknown law group")?;
            let previous = state.level;
            let day = (tick / 24 + 1) as u32;
            if change.renew {
                if state.level != change.level || state.renewed_day.is_some() {
                    return Err("law renewal state changed before application".into());
                }
                let expiry = state.expires_day.ok_or("law has no expiry to renew")?;
                state.expires_day = Some(
                    expiry
                        .checked_add(change.duration_days)
                        .ok_or("law renewal expiry overflow")?,
                );
                state.renewed_day = Some(day);
            } else {
                state.level = change.level;
                state.since_day = day;
                state.expires_day = if change.duration_days == 0 {
                    None
                } else {
                    Some(
                        day.checked_add(change.duration_days)
                            .ok_or("law expiry overflow")?,
                    )
                };
                state.renewed_day = None;
            }
            let reason = if change.renew {
                "law renewed"
            } else if change.level > previous {
                "approved political event"
            } else {
                "approved concession"
            };
            let country = governments
                .get(change.government.slot as usize)
                .ok_or("unknown law government")?
                .country;
            for (index, party) in
                content
                    .extensions()
                    .parties
                    .iter()
                    .enumerate()
                    .filter(|(_, party)| {
                        party.country == content.scenario().countries[country.0 as usize]
                    })
            {
                let crisis = self
                    .runtime
                    .crises
                    .get_mut(index)
                    .ok_or("missing political organization state")?;
                if change.renew {
                    continue;
                }
                let adjustment = if party.core_laws.contains(&change.group)
                    && change.level > previous
                {
                    15i32
                } else if party.ordinary_laws.contains(&change.group) && change.level > previous {
                    5i32
                } else if change.level < previous {
                    -10i32
                } else {
                    0i32
                };
                crisis.grievance = (i32::from(crisis.grievance) + adjustment).clamp(0, 100) as u16;
            }
            if !change.renew
                && let Some(defs) = content.extensions().politics.as_ref()
            {
                for group in defs.interest_groups.iter().filter(|group| {
                    group.country == content.scenario().countries[country.0 as usize]
                }) {
                    let Some(state) = self
                        .interest_groups
                        .get_mut(change.government.slot as usize)
                        .and_then(|states| states.iter_mut().find(|state| state.id == group.id))
                    else {
                        continue;
                    };
                    let delta = if change.level > previous
                        && group.core_laws.contains(&change.group)
                    {
                        15i32
                    } else if change.level > previous && group.ordinary_laws.contains(&change.group)
                    {
                        5
                    } else if change.level < previous
                        && (group.core_laws.contains(&change.group)
                            || group.ordinary_laws.contains(&change.group))
                    {
                        -10
                    } else {
                        0
                    };
                    state.grievance = (i32::from(state.grievance) + delta).clamp(0, 100) as u16;
                }
            }
            self.law_history.push(LawRecord {
                tick,
                government: change.government,
                group: change.group,
                previous,
                current: change.level,
                reason: reason.into(),
            });
        }
        self.pending_laws = later;
        let day = (tick / 24 + 1) as u32;
        self.support_quotas.retain(|quota| quota.day >= day);
        Ok(())
    }

    pub(super) fn expire_laws(
        &mut self,
        content: &Validated,
        day: u32,
        tick: u64,
        governments: &[Government],
    ) {
        let Some(politics) = content.extensions().politics.as_ref() else {
            return;
        };
        for (slot, states) in self.laws.iter_mut().enumerate() {
            let gov = governments.get(slot).map(|g| GovernmentId {
                slot: slot as u32,
                generation: g.generation,
            });
            for state in states {
                if state.expires_day.is_some_and(|expires| expires <= day)
                    && state.renewed_day != Some(day)
                {
                    let previous = state.level;
                    if let Some(def) = politics.laws.iter().find(|l| l.group == state.group) {
                        state.level = def.initial_level;
                    }
                    state.since_day = day;
                    state.expires_day = None;
                    if let Some(government) = gov {
                        self.law_history.push(LawRecord {
                            tick,
                            government,
                            group: state.group,
                            previous,
                            current: state.level,
                            reason: "authorization expired".into(),
                        });
                    }
                }
            }
        }
    }

    pub(super) fn political_support_view(
        &self,
        region: usize,
        controller: GovernmentId,
        government: GovernmentId,
    ) -> Option<PoliticalSupportView> {
        if self.political_support.len() <= region || self.political_unaffiliated.len() <= region {
            return None;
        }
        if controller != government {
            return None;
        }
        Some(PoliticalSupportView {
            shares: self.political_support[region].clone(),
            unaffiliated: self.political_unaffiliated[region],
        })
    }

    pub(super) fn national_support_view(
        &self,
        content: &Validated,
        country: usize,
        government: GovernmentId,
        regions: &[Region],
        current_adults: Option<&[u64]>,
    ) -> Option<NationalSupportView> {
        content.extensions().politics.as_ref()?;
        let scenario = content.scenario();
        let mut adults_total = 0u128;
        let mut weighted = BTreeMap::<String, u128>::new();
        let mut unaffiliated = 0u128;
        for (i, region) in scenario.regions.iter().enumerate().filter(|(i, r)| {
            scenario.countries.iter().position(|c| c == &r.owner) == Some(country)
                && regions
                    .get(*i)
                    .is_some_and(|state| state.controller == government)
        }) {
            let adults = current_adults
                .and_then(|values| values.get(i).copied())
                .or_else(|| {
                    content
                        .extensions()
                        .population
                        .as_ref()
                        .and_then(|p| p.regions.get(&region.id))
                        .map(|r| r.ages[1])
                        .or_else(|| content.extensions().adults.get(&region.id).copied())
                })
                .unwrap_or(0);
            if adults == 0 {
                continue;
            }
            let shares = self.political_support.get(i)?;
            adults_total += u128::from(adults);
            for (party, share) in shares {
                *weighted.entry(party.clone()).or_default() +=
                    u128::from(adults) * u128::from(*share);
            }
            unaffiliated += u128::from(adults) * u128::from(*self.political_unaffiliated.get(i)?);
        }
        if adults_total == 0 {
            return None;
        }
        let mut all = weighted
            .into_iter()
            .map(|(id, n)| (id, n / adults_total, n % adults_total))
            .collect::<Vec<_>>();
        all.push((
            "__unaffiliated__".into(),
            unaffiliated / adults_total,
            unaffiliated % adults_total,
        ));
        let floor_sum: u128 = all.iter().map(|(_, n, _)| *n).sum();
        let mut remaining = 1_000_000u128.saturating_sub(floor_sum);
        all.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        for row in &mut all {
            if remaining == 0 {
                break;
            }
            row.1 += 1;
            remaining -= 1;
        }
        let mut shares = BTreeMap::new();
        let mut unaffiliated = 0;
        for (id, amount, _) in all {
            if id == "__unaffiliated__" {
                unaffiliated = amount as u32;
            } else {
                shares.insert(id, amount as u32);
            }
        }
        Some(NationalSupportView {
            shares,
            unaffiliated,
            adult_population: adults_total as u64,
        })
    }
    pub(super) fn new(content: &Validated, regions: &[Region]) -> Self {
        let s = content.scenario();
        let x = content.extensions();
        let n = s.countries.len();
        let gov = |key: &str| GovernmentId {
            slot: country(content, key).0,
            generation: 1,
        };
        let holdings = s
            .contracts
            .iter()
            .map(|c| {
                let data = x.obligations.iter().find(|o| o.contract == c.id);
                Holding {
                    contract: c.id.clone(),
                    supplier: gov(&c.supplier),
                    recipient: gov(&c.recipient),
                    escrow: data.map_or(0, |o| o.escrow),
                    in_transit: data.map_or(0, |o| o.in_transit),
                }
            })
            .collect();
        Self {
            cash: s
                .countries
                .iter()
                .map(|c| x.funds.get(c).copied().unwrap_or(0))
                .collect(),
            owners: x
                .units
                .iter()
                .map(|u| {
                    Some(
                        regions[s.regions.binary_search_by(|r| r.id.cmp(&u.region)).unwrap()]
                            .controller,
                    )
                })
                .collect(),
            holdings,
            choices: vec![vec![]; n],
            revisions: vec![1; n],
            runtime: Runtime::with_crises(
                x.parties
                    .iter()
                    .map(|p| Crisis::new(p.organization, p.grievance))
                    .collect(),
            ),
            queued: BTreeMap::new(),
            support_quotas: Vec::new(),
            support_history: Vec::new(),
            laws: x.politics.as_ref().map_or_else(Vec::new, |p| {
                (0..n)
                    .map(|_| {
                        p.laws
                            .iter()
                            .map(|law| LawState {
                                group: law.group,
                                level: law.initial_level,
                                since_day: 1,
                                expires_day: None,
                                renewed_day: None,
                            })
                            .collect()
                    })
                    .collect()
            }),
            pending_laws: Vec::new(),
            cabinet: x.politics.as_ref().map_or_else(Vec::new, |p| {
                (0..n)
                    .map(|slot| {
                        [
                            CabinetRole::GovernmentCoordination,
                            CabinetRole::EconomyIndustry,
                            CabinetRole::ForeignAffairs,
                            CabinetRole::Military,
                        ]
                        .into_iter()
                        .map(|role| AppointmentState {
                            role,
                            person: p
                                .appointments
                                .iter()
                                .find(|a| {
                                    country(content, &a.country).0 as usize == slot
                                        && a.role == role
                                })
                                .map(|a| a.person.clone()),
                            last_effect_day: 0,
                        })
                        .collect()
                    })
                    .collect()
            }),
            pending_appointments: Vec::new(),
            interest_groups: x.politics.as_ref().map_or_else(Vec::new, |p| {
                (0..n)
                    .map(|slot| {
                        p.interest_groups
                            .iter()
                            .filter(|g| g.country == s.countries[slot])
                            .map(|g| InterestState {
                                id: g.id.clone(),
                                grievance: 0,
                                organization: g.organization,
                            })
                            .collect()
                    })
                    .collect()
            }),
            law_history: Vec::new(),
            political_support: x.politics.as_ref().map_or_else(Vec::new, |p| {
                regions
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        let key = &s.regions[i].id;
                        p.regions
                            .iter()
                            .find(|r| &r.region == key)
                            .map(|r| r.shares.clone())
                            .unwrap_or_default()
                    })
                    .collect()
            }),
            political_unaffiliated: x.politics.as_ref().map_or_else(Vec::new, |p| {
                regions
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        let key = &s.regions[i].id;
                        p.regions
                            .iter()
                            .find(|r| &r.region == key)
                            .map_or(1_000_000, |r| r.unaffiliated)
                    })
                    .collect()
            }),
        }
    }
}

impl Engine {
    /// Host audit of political support transfers.
    pub fn support_log(&self) -> &[SupportRecord] {
        &self.state.admin.support_history
    }
}

/// Host-only conservation totals. Escrow is a separate held balance and is
/// never part of the free treasury used for partition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audit {
    pub free_cash: u128,
    pub escrow: u128,
    pub adults: u128,
    pub personnel: u128,
    pub equipment: u128,
    pub neutral_units: usize,
    pub stock: u128,
    pub resources: BTreeMap<String, u128>,
    pub cargo: BTreeMap<String, u128>,
    pub project_resources_centi: BTreeMap<String, u128>,
    pub in_transit: u128,
}

fn scale_indexes(values: &mut [u32], indexes: &[usize], limit: u32) {
    let total: u64 = indexes.iter().map(|i| u64::from(values[*i])).sum();
    if total <= u64::from(limit) || total == 0 {
        return;
    }
    let mut fractions = Vec::with_capacity(indexes.len());
    let mut assigned = 0u32;
    for &i in indexes {
        let product = u64::from(values[i]) * u64::from(limit);
        let whole = (product / total) as u32;
        assigned += whole;
        fractions.push((i, product % total));
        values[i] = whole;
    }
    fractions.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (i, _) in fractions.into_iter().take((limit - assigned) as usize) {
        values[i] += 1;
    }
}

impl Engine {
    pub fn audit(&self) -> Audit {
        let x = self.content.extensions();
        let a = &self.state.admin;
        let primary = x
            .economy
            .as_ref()
            .map_or(&self.content.scenario().resources[0], |e| &e.primary);
        let mut resources: BTreeMap<String, u128> = self
            .content
            .scenario()
            .resources
            .iter()
            .map(|k| (k.clone(), 0))
            .collect();
        for region in &self.state.regions {
            *resources.get_mut(primary).unwrap() += u128::from(region.industry.stock);
            for (key, q) in &region.industry.other_stocks {
                *resources.get_mut(key).unwrap() += u128::from(*q);
            }
        }
        let mut cargo = BTreeMap::new();
        for (h, c) in a.holdings.iter().zip(&self.content.scenario().contracts) {
            *cargo.entry(c.resource.clone()).or_default() += u128::from(h.in_transit);
        }
        Audit {
            project_resources_centi: self
                .state
                .works
                .as_ref()
                .map(|w| w.held(&self.content).expect("validated project assets"))
                .unwrap_or_default(),
            cargo,
            resources,
            free_cash: a.cash.iter().map(|&n| u128::from(n)).sum(),
            escrow: a.holdings.iter().map(|h| u128::from(h.escrow)).sum(),
            adults: self.state.people.as_ref().map_or_else(
                || x.adults.values().map(|&n| u128::from(n)).sum(),
                |p| p.regions.iter().map(|r| u128::from(r.ages[1])).sum(),
            ),
            personnel: x
                .units
                .iter()
                .enumerate()
                .map(|(i, _)| u128::from(self.state.unit_personnel(&self.content, i)))
                .sum::<u128>()
                + self
                    .state
                    .joint
                    .as_ref()
                    .map_or(0, |j| u128::from(j.serving(&self.content, None))),
            equipment: x
                .units
                .iter()
                .enumerate()
                .map(|(i, u)| {
                    u128::from(
                        self.state
                            .army
                            .as_ref()
                            .map_or(u.equipment, |a| a.counts(i).1),
                    )
                })
                .sum::<u128>()
                + self.state.joint.as_ref().map_or(0, |j| j.installed()),
            neutral_units: a.owners.iter().filter(|o| o.is_none()).count(),
            stock: self
                .state
                .regions
                .iter()
                .map(|r| u128::from(r.industry.stock))
                .sum(),
            in_transit: a.holdings.iter().map(|h| u128::from(h.in_transit)).sum(),
        }
    }

    pub(super) fn authority(&self, seat: SeatId, g: GovernmentId) -> GovernmentView {
        let a = &self.state.admin;
        let x = self.content.extensions();
        let country = self.state.governments[g.slot as usize].country;
        let units = x
            .units
            .iter()
            .enumerate()
            .filter(|(i, _)| a.owners[*i] == Some(g))
            .map(|(i, u)| UnitView {
                id: UnitId(i as u32),
                key: u.id.clone(),
                personnel: self.state.unit_personnel(&self.content, i),
                equipment: self
                    .state
                    .army
                    .as_ref()
                    .map_or(u.equipment, |a| a.counts(i).1),
            })
            .collect();
        let warnings = a.warnings(&self.content, country).collect();
        let current_adults = self.state.people.as_ref().map(|people| {
            people
                .regions
                .iter()
                .map(|region| region.ages[1])
                .collect::<Vec<_>>()
        });
        GovernmentView {
            country,
            units,
            warnings,
            generation: a.revisions[seat.0 as usize],
            available: a.cash[g.slot as usize],
            holdings: a
                .holdings
                .iter()
                .filter(|h| h.supplier == g || h.recipient == g)
                .cloned()
                .collect(),
            choices: a.choices[seat.0 as usize].clone(),
            national_support: a.national_support_view(
                &self.content,
                country.0 as usize,
                g,
                &self.state.regions,
                current_adults.as_deref(),
            ),
            laws: a.law_views(&self.content, g, self.state.next_tick),
            cabinet: a.cabinet_views(g),
            interest_groups: a.interest_views(&self.content, g),
        }
    }

    /// A one-time seat decision after a split. The current government is the
    /// implicit default. A consumed choice cannot be used to return or spy.
    pub fn choose_side(&mut self, seat: SeatId, target: GovernmentId) -> Result<()> {
        let i = seat.0 as usize;
        let mut w = self.state.clone();
        if !w.live(target)
            || w.admin
                .choices
                .get(i)
                .is_none_or(|options| !options.contains(&target))
            || w.seats
                .iter()
                .enumerate()
                .any(|(j, s)| j != i && s.government == target)
        {
            return Err("government not available for this seat".into());
        }
        w.seats[i].government = target;
        w.admin.choices[i].clear();
        w.admin.revisions[i] = super::add(w.admin.revisions[i], 1)?;
        w.validate(&self.content)?;
        self.state = w;
        Ok(())
    }
}

impl State {
    pub(super) fn check_change(&self, change: &Transition) -> Result<()> {
        match change {
            Transition::Succeed(g) if self.live(*g) && g.generation < u32::MAX => Ok(()),
            Transition::Split { from, region } => self.check_partition(*from, &[*region], &[]),
            Transition::Partition {
                from,
                regions,
                units,
            } => self.check_partition(*from, regions, units),
            _ => Err("invalid or stale government".into()),
        }
    }

    fn check_partition(
        &self,
        g: GovernmentId,
        regions: &[RegionId],
        units: &[UnitId],
    ) -> Result<()> {
        if !self.live(g)
            || regions.is_empty()
            || regions.len() >= self.regions.iter().filter(|r| r.controller == g).count()
            || regions.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != regions.len()
            || units.iter().map(|u| u.0).collect::<BTreeSet<_>>().len() != units.len()
            || regions.iter().any(|r| {
                self.regions
                    .get(r.0 as usize)
                    .is_none_or(|r| r.controller != g)
            })
            || units
                .iter()
                .any(|u| self.admin.owners.get(u.0 as usize) != Some(&Some(g)))
        {
            return Err("invalid partition: duplicate, foreign or missing assets, or no remaining territory".into());
        }
        Ok(())
    }

    pub(super) fn transition(&mut self, change: Transition, content: &Validated) -> Result<()> {
        self.check_change(&change)?;
        match change {
            Transition::Succeed(old) => {
                let new = GovernmentId {
                    generation: old.generation + 1,
                    ..old
                };
                self.governments[old.slot as usize].generation = new.generation;
                let replace = |g: &mut GovernmentId| {
                    if *g == old {
                        *g = new
                    }
                };
                for r in &mut self.regions {
                    replace(&mut r.controller);
                }
                for g in self.admin.owners.iter_mut().flatten() {
                    replace(g);
                }
                for h in &mut self.admin.holdings {
                    replace(&mut h.supplier);
                    replace(&mut h.recipient);
                }
                for law in &mut self.admin.pending_laws {
                    replace(&mut law.government);
                }
                for appointment in &mut self.admin.pending_appointments {
                    replace(&mut appointment.government);
                }
                for (i, s) in self.seats.iter_mut().enumerate() {
                    if s.government == old {
                        s.government = new;
                        self.admin.revisions[i] = super::add(self.admin.revisions[i], 1)?;
                    }
                    for g in &mut self.admin.choices[i] {
                        replace(g);
                    }
                }
            }
            Transition::Split { from, region } => self.partition(from, &[region], &[], content)?,
            Transition::Partition {
                from,
                regions,
                units,
            } => self.partition(from, &regions, &units, content)?,
        }
        Ok(())
    }

    fn partition(
        &mut self,
        from: GovernmentId,
        regions: &[RegionId],
        units: &[UnitId],
        content: &Validated,
    ) -> Result<()> {
        let slot =
            u32::try_from(self.governments.len()).map_err(|_| "government slots exhausted")?;
        let new = GovernmentId {
            slot,
            generation: 1,
        };
        let index = from.slot as usize;
        self.governments.push(Government {
            country: self.governments[index].country,
            generation: 1,
        });
        if !self.admin.laws.is_empty() {
            self.admin.laws.push(self.admin.laws[index].clone());
        }
        if !self.admin.cabinet.is_empty() {
            self.admin.cabinet.push(self.admin.cabinet[index].clone());
        }
        if !self.admin.interest_groups.is_empty() {
            self.admin
                .interest_groups
                .push(self.admin.interest_groups[index].clone());
        }
        // Keep regional stocks, population and facilities in place. Contract
        // claims, in-transit goods and escrow remain with their legal holders.
        for id in regions {
            self.regions[id.0 as usize].controller = new;
        }
        for (i, unit) in self.admin.owners.iter_mut().enumerate() {
            if *unit == Some(from)
                && content.extensions().units[i].loyalty.as_deref() == Some("neutral")
            {
                *unit = None;
            }
        }
        for id in units {
            let unit = &mut self.admin.owners[id.0 as usize];
            if unit.is_none() {
                return Err("neutral unit cannot be assigned".into());
            }
            *unit = Some(new);
        }
        let mut weights = [0u64; 2];
        for (r, def) in self.regions.iter().zip(&content.scenario().regions) {
            if r.controller == new || r.controller == from {
                let i = usize::from(r.controller == new);
                weights[i] = super::add(
                    weights[i],
                    self.people.as_ref().map_or_else(
                        || {
                            content
                                .extensions()
                                .adults
                                .get(&def.id)
                                .copied()
                                .unwrap_or(0)
                        },
                        |p| {
                            p.regions[content
                                .scenario()
                                .regions
                                .binary_search_by(|r| r.id.cmp(&def.id))
                                .unwrap()]
                            .ages[1]
                        },
                    ),
                )?;
            }
        }
        let cash = self.admin.cash[index];
        let total = u128::from(weights[0]) + u128::from(weights[1]);
        // Largest remainder, founding government first on an exact tie.
        let moved = if total == 0 {
            0
        } else {
            let product = u128::from(cash) * u128::from(weights[1]);
            (product / total + u128::from((product % total) * 2 > total)) as u64
        };
        self.admin.cash[index] -= moved;
        self.admin.cash.push(moved);
        if let Some(t) = &mut self.technology {
            t.split(index);
        }
        if let Some(a) = &mut self.accounts {
            a.fiscal.push(Default::default());
        }
        for (i, s) in self.seats.iter().enumerate() {
            if s.government == from {
                self.admin.choices[i] = vec![from, new];
                self.admin.revisions[i] = super::add(self.admin.revisions[i], 1)?;
            }
        }
        Ok(())
    }

    pub(super) fn validate_admin(&self, content: &Validated) -> Result<()> {
        let a = &self.admin;
        let x = content.extensions();
        let s = content.scenario();
        if a.cash.len() != self.governments.len()
            || a.owners.len() != x.units.len()
            || a.choices.len() != self.seats.len()
            || a.revisions.len() != self.seats.len()
            || a.revisions.contains(&0)
            || a.holdings.len() != s.contracts.len()
            || (x.politics.is_some() && a.laws.len() != self.governments.len())
            || (x.politics.is_some() && a.cabinet.len() != self.governments.len())
            || (x.politics.is_some() && a.interest_groups.len() != self.governments.len())
            || (x.politics.is_none()
                && (!a.laws.is_empty()
                    || !a.pending_laws.is_empty()
                    || !a.cabinet.is_empty()
                    || !a.interest_groups.is_empty()
                    || !a.pending_appointments.is_empty()))
            || self.governments.len() < s.countries.len()
            || a.owners.iter().flatten().any(|g| !self.live(*g))
        {
            return Err("government ledger dimensions or identities invalid".into());
        }
        if let Some(politics) = &x.politics {
            for (slot, laws) in a.laws.iter().enumerate() {
                if laws.len() != politics.laws.len()
                    || laws.iter().any(|state| {
                        state.level > 2
                            || !politics.laws.iter().any(|law| law.group == state.group)
                            || state.expires_day.is_some_and(|day| day < state.since_day)
                    })
                {
                    return Err("invalid saved law state".into());
                }
                let cabinet = a.cabinet.get(slot).ok_or("missing cabinet state")?;
                let roles: BTreeSet<_> = cabinet.iter().map(|seat| seat.role).collect();
                if cabinet.len() != 4
                    || roles.len() != 4
                    || cabinet.iter().any(|seat| {
                        seat.person.as_ref().is_some_and(|id| {
                            !politics.persons.iter().any(|person| {
                                &person.id == id
                                    && person.country
                                        == s.countries[self.governments[slot].country.0 as usize]
                                    && person.roles.contains(&seat.role)
                            })
                        })
                    })
                {
                    return Err("invalid saved cabinet".into());
                }
            }
            for (slot, states) in a.interest_groups.iter().enumerate() {
                let country_key = &s.countries[self.governments[slot].country.0 as usize];
                let expected_count = politics
                    .interest_groups
                    .iter()
                    .filter(|g| &g.country == country_key)
                    .count();
                if states.len() != expected_count
                    || states.iter().any(|state| {
                        state.grievance > 100
                            || state.organization > 100
                            || !politics.interest_groups.iter().any(|d| {
                                d.id == state.id
                                    && d.country
                                        == s.countries[self.governments[slot].country.0 as usize]
                            })
                    })
                {
                    return Err("invalid interest group state".into());
                }
            }
            for pending in &a.pending_appointments {
                if !self.live(pending.government)
                    || pending.effective_tick < self.next_tick
                    || !politics.persons.iter().any(|person| {
                        person.id == pending.person
                            && person.roles.contains(&pending.role)
                            && person.country
                                == s.countries[self.governments[pending.government.slot as usize]
                                    .country
                                    .0 as usize]
                    })
                {
                    return Err("invalid pending appointment".into());
                }
            }
            for pending in &a.pending_laws {
                if !self.live(pending.government)
                    || pending.effective_tick < self.next_tick
                    || pending.level > 2
                    || !politics.laws.iter().any(|law| law.group == pending.group)
                {
                    return Err("invalid pending law".into());
                }
            }
        }
        if a.support_quotas.iter().any(|q| {
            q.region >= self.regions.len()
                || q.used > 1000
                || u64::from(q.day) > self.next_tick / 24 + 1
        }) || a.support_history.iter().any(|r| {
            r.region.0 as usize >= self.regions.len()
                || r.tick >= self.next_tick
                || r.transferred > r.requested
        }) {
            return Err("invalid political support audit".into());
        }
        let mut controlled = vec![false; self.governments.len()];
        for (i, (r, def)) in self.regions.iter().zip(&s.regions).enumerate() {
            let slot = r.controller.slot as usize;
            let expected = self
                .army
                .as_ref()
                .and_then(|a| a.changed_controller(i))
                .map_or(country(content, &def.controller), |g| {
                    self.governments
                        .get(g.slot as usize)
                        .map_or(CountryId(u32::MAX), |v| v.country)
                });
            if self.governments[slot].country != expected {
                return Err(format!("unrecorded transfer of {}", def.id));
            }
            controlled[slot] = true;
        }
        if controlled[s.countries.len()..].contains(&false) {
            return Err("partition has no territory".into());
        }
        let mut totals = vec![0u128; s.countries.len()];
        for (i, (g, cash)) in self.governments.iter().zip(&a.cash).enumerate() {
            if i < s.countries.len() && g.country.0 as usize != i {
                return Err("founding government country mismatch".into());
            }
            totals[g.country.0 as usize] += u128::from(*cash);
        }
        for (i, c) in s.countries.iter().enumerate() {
            let expected = if let Some(a) = &self.accounts {
                a.country_cash
                    .get(i)
                    .copied()
                    .ok_or("missing fiscal account")?
            } else {
                u128::from(x.funds.get(c).copied().unwrap_or(0))
            };
            if totals[i] != expected {
                return Err(format!("treasury imbalance in {c}"));
            }
            let options = &a.choices[i];
            if !options.is_empty()
                && (options.len() != 2
                    || options[0] != self.seats[i].government
                    || options[0] == options[1]
                    || options.iter().any(|g| {
                        !self.live(*g)
                            || self.governments[g.slot as usize].country.0 as usize != i
                            || !self.regions.iter().any(|r| r.controller == *g)
                    }))
            {
                return Err("invalid side selection".into());
            }
        }
        for (unit, owner) in x.units.iter().zip(&a.owners) {
            let r = s
                .regions
                .binary_search_by(|r| r.id.cmp(&unit.region))
                .map_err(|_| "unit origin missing")?;
            if owner.is_none() && unit.loyalty.as_deref() != Some("neutral")
                || owner.is_some_and(|g| {
                    self.governments[g.slot as usize].country
                        != country(content, &s.regions[r].controller)
                })
            {
                return Err("unit assignment mismatch".into());
            }
        }
        for (h, c) in a.holdings.iter().zip(&s.contracts) {
            let initial = x.obligations.iter().find(|o| o.contract == c.id);
            if c.id != h.contract
                || !self.live(h.supplier)
                || !self.live(h.recipient)
                || h.supplier.slot
                    != self
                        .diplomacy
                        .as_ref()
                        .map_or(country(content, &c.supplier).0, |d| {
                            d.holder(&c.id, country(content, &c.supplier).0, true)
                        })
                || h.recipient.slot
                    != self
                        .diplomacy
                        .as_ref()
                        .map_or(country(content, &c.recipient).0, |d| {
                            d.holder(&c.id, country(content, &c.recipient).0, false)
                        })
                || (x
                    .freight
                    .as_ref()
                    .is_none_or(|n| !n.terms.contains_key(&c.id))
                    && (h.escrow != initial.map_or(0, |o| o.escrow)
                        || h.in_transit != initial.map_or(0, |o| o.in_transit)))
            {
                return Err(format!("invalid obligation {}", h.contract));
            }
        }
        let mut requests = BTreeSet::new();
        for (&tick, batch) in &a.queued {
            if tick < self.next_tick || tick >= u64::from(s.days) * 24 || batch.is_empty() {
                return Err("invalid queued time".into());
            }
            for (id, cmd) in batch {
                if cmd.request == 0
                    || self
                        .seats
                        .get(id.0 as usize)
                        .is_none_or(|seat| seat.history.contains_key(&cmd.request))
                    || !requests.insert((id.0, cmd.request))
                {
                    return Err("invalid queued request".into());
                }
            }
        }
        a.runtime.validate(content, self.next_tick)
    }
}
