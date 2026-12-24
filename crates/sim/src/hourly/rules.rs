//! Frozen-stage predicates and atomic, deterministic typed effects.
use super::{Decision, Engine, GovernmentId, Receipt, SeatId, State, add};
use game_content::{
    Comparison, Condition, ProjectAction, RegionState, ResolvedEffects, Result, Rule, RuleEffect,
    RuleHook, RuleKind, RuleQuery, Validated,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChooseEvent {
    pub request: u64,
    pub government: GovernmentId,
    pub instance: u64,
    pub option: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionValue {
    pub query: RuleQuery,
    pub value: i128,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventOptionView {
    pub index: u32,
    pub key: String,
    pub title: String,
    pub available: bool,
    pub reason: Option<String>,
    pub effects: Vec<RuleEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<RuleSource>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEventView {
    pub instance: u64,
    pub key: String,
    pub root: String,
    pub title: String,
    pub kind: RuleKind,
    pub opened: u64,
    pub expires: u64,
    pub last_reminder: bool,
    pub options: Vec<EventOptionView>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleRecord {
    pub event: String,
    pub title: String,
    pub instance: Option<u64>,
    pub tick: u64,
    pub government: GovernmentId,
    pub outcome: String,
    pub option: Option<u32>,
    pub values: Vec<ConditionValue>,
    pub effects: Vec<RuleEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<RuleSource>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleSource {
    pub pack: String,
    pub file: Option<String>,
    pub option: Option<String>,
    /// One outer-to-inner call path per settled effect. Empty means inline.
    pub paths: Vec<Vec<String>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionSource {
    pub event: String,
    pub instance: u64,
    pub effect_index: usize,
    pub option: Option<String>,
    pub path: Vec<String>,
    pub region: String,
    pub resource: String,
    pub start: u64,
    pub end: u64,
    pub basis_points: i64,
    pub cap: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleView {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub region_state: RegionState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub production: Vec<ProductionSource>,
    pub pending: Vec<RuleEventView>,
    pub recent: Vec<RuleRecord>,
    pub narrative_used: u32,
    pub narrative_limit: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    instance: u64,
    event: usize,
    owner: GovernmentId,
    opened: u64,
    expires: u64,
    last_reminder: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleState {
    fires: u32,
    last: Option<u64>,
    last_evaluated: Option<u64>,
    reason: Option<String>,
    values: Vec<ConditionValue>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delayed {
    event: usize,
    owner: GovernmentId,
    due: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Modifier {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin: Option<(u64, usize)>,
    event: usize,
    owner: GovernmentId,
    region: usize,
    resource: String,
    start: u64,
    end: u64,
    bp: i64,
    cap: Option<u64>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Narrative {
    used: u32,
    last: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rules {
    states: Vec<RuleState>,
    variables: BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    region_state: RegionState,
    pending: Vec<Pending>,
    queue: Vec<Delayed>,
    modifiers: Vec<Modifier>,
    records: Vec<RuleRecord>,
    next_instance: u64,
    narrative: Vec<Narrative>,
    pub history: Vec<BTreeMap<u64, (ChooseEvent, Receipt)>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleDiagnostic {
    pub key: String,
    pub fires: u32,
    pub last_evaluated: Option<u64>,
    pub reason: Option<String>,
    pub values: Vec<ConditionValue>,
}
fn book(c: &Validated) -> &game_content::RuleBook {
    c.extensions().rules.as_ref().unwrap()
}
fn initial_state(c: &Validated) -> RegionState {
    book(c)
        .library
        .as_ref()
        .map(|l| l.region_state.clone())
        .unwrap_or_default()
}

fn update_state(state: &mut RegionState, effect: &RuleEffect) -> Result<()> {
    let (key, region) = match effect {
        RuleEffect::AddState { key, region, .. } | RuleEffect::SetState { key, region, .. } => {
            (key, region)
        }
        _ => return Ok(()),
    };
    let n = state
        .get_mut(key)
        .and_then(|m| m.get_mut(region))
        .ok_or("unknown rule state")?;
    *n = match effect {
        RuleEffect::AddState { delta, .. } => n
            .checked_add(*delta)
            .ok_or("regional rule state overflow")?,
        RuleEffect::SetState { value, .. } => *value,
        _ => unreachable!(),
    };
    Ok(())
}

fn source(
    c: &Validated,
    event: usize,
    option: Option<u32>,
    paths: Vec<Vec<String>>,
) -> Option<RuleSource> {
    book(c).library.as_ref()?;
    let rule = &book(c).events[event];
    let pack = namespace(&rule.id).to_owned();
    Some(RuleSource {
        file: c
            .profile()
            .sources
            .get(&format!("extensions/{pack}"))
            .cloned(),
        pack,
        option: option.map(|i| rule.options[i as usize].id.clone()),
        paths,
    })
}

fn region(c: &Validated, key: &str) -> usize {
    c.scenario()
        .regions
        .binary_search_by(|r| r.id.as_str().cmp(key))
        .unwrap()
}
fn namespace(key: &str) -> &str {
    key.split_once(':').unwrap().0
}
fn draw(c: &Validated, tick: u64, key: &str, path: u32) -> u16 {
    for n in 0u64.. {
        let hash = blake3::hash(
            format!("events-7/{}/{tick}/{key}/{path}/{n}", c.scenario().seed).as_bytes(),
        );
        let value = u64::from_le_bytes(hash.as_bytes()[..8].try_into().unwrap());
        let limit = u64::MAX - u64::MAX % 10000;
        if value < limit {
            return (value % 10000) as u16;
        }
    }
    unreachable!()
}
impl Modifier {
    fn active(&self, region: usize, resource: &str, tick: u64) -> bool {
        self.region == region && self.resource == resource && self.start <= tick && tick < self.end
    }
}
impl Rules {
    pub(super) fn new(c: &Validated) -> Self {
        Self {
            states: vec![RuleState::default(); book(c).events.len()],
            variables: book(c).variables.clone(),
            region_state: initial_state(c),
            pending: vec![],
            queue: vec![],
            modifiers: vec![],
            records: vec![],
            next_instance: 1,
            narrative: vec![Narrative::default(); c.scenario().countries.len()],
            history: vec![BTreeMap::new(); c.scenario().countries.len()],
        }
    }
    pub(super) fn effects_since(&self, tick: u64) -> impl Iterator<Item = &RuleEffect> {
        self.records[self.records.partition_point(|r| r.tick < tick)..]
            .iter()
            .flat_map(|r| &r.effects)
    }
    pub(super) fn origins(&self, region: usize, resource: &str, tick: u64) -> Vec<(u64, usize)> {
        self.modifiers
            .iter()
            .filter(|m| m.active(region, resource, tick))
            .filter_map(|m| m.origin)
            .collect()
    }
    pub(super) fn expire(&mut self, tick: u64) {
        self.modifiers.retain(|m| m.end > tick);
    }
    pub(super) fn transition(&mut self, c: &Validated, state: &State) {
        self.narrative
            .resize_with(state.governments.len(), Narrative::default);
        for p in &mut self.pending {
            p.owner.generation = state.governments[p.owner.slot as usize].generation;
        }
        for d in &mut self.queue {
            d.owner.generation = state.governments[d.owner.slot as usize].generation;
        }
        for m in &mut self.modifiers {
            m.owner.generation = state.governments[m.owner.slot as usize].generation;
        }
        let _ = c;
    }
    pub(super) fn output(&self, region: usize, key: &str, tick: u64) -> Result<(i128, u64)> {
        self.modifiers
            .iter()
            .filter(|m| m.active(region, key, tick))
            .try_fold((0i128, u64::MAX), |(n, cap), m| {
                Ok((
                    n.checked_add(i128::from(m.bp))
                        .ok_or("rule modifier overflow")?,
                    cap.min(m.cap.unwrap_or(u64::MAX)),
                ))
            })
    }
}
impl State {
    #[allow(clippy::too_many_arguments)]
    fn rule_record(
        &mut self,
        c: &Validated,
        event: usize,
        instance: Option<u64>,
        owner: GovernmentId,
        outcome: &str,
        option: Option<u32>,
        values: Vec<ConditionValue>,
        resolved: ResolvedEffects,
    ) {
        self.rules.as_mut().unwrap().records.push(RuleRecord {
            event: book(c).events[event].id.clone(),
            title: book(c).events[event].title.clone(),
            instance,
            tick: self.next_tick,
            government: owner,
            outcome: outcome.into(),
            option,
            values,
            source: source(c, event, option, resolved.paths),
            effects: resolved.effects,
        });
    }
    fn refresh_rules(&mut self, c: &Validated, hook: RuleHook) -> Result<()> {
        let pending = self.rules.as_ref().unwrap().pending.clone();
        let mut close = BTreeSet::new();
        for p in pending {
            let event = &book(c).events[p.event];
            let (met, values, reason) =
                self.check_rule_condition(c, p.owner, &event.id, &event.valid_while);
            let outcome = if self.regions[region(c, &event.region)].controller != p.owner {
                Some("controller changed".to_owned())
            } else if self.next_tick >= p.expires {
                Some(
                    if event.kind == RuleKind::Alert {
                        "alert expired"
                    } else {
                        "expired, status quo retained"
                    }
                    .into(),
                )
            } else if !met {
                Some(reason.unwrap_or_else(|| "condition invalidated".into()))
            } else {
                None
            };
            if let Some(reason) = outcome {
                close.insert(p.instance);
                self.rule_record(
                    c,
                    p.event,
                    Some(p.instance),
                    p.owner,
                    &reason,
                    None,
                    values,
                    ResolvedEffects::default(),
                );
            } else if hook == RuleHook::DayStart
                && p.expires.saturating_sub(self.next_tick) <= 24
                && !p.last_reminder
                && matches!(event.kind, RuleKind::Agenda | RuleKind::Crisis)
            {
                self.rules
                    .as_mut()
                    .unwrap()
                    .pending
                    .iter_mut()
                    .find(|v| v.instance == p.instance)
                    .unwrap()
                    .last_reminder = true;
                self.rule_record(
                    c,
                    p.event,
                    Some(p.instance),
                    p.owner,
                    "last day reminder",
                    None,
                    values,
                    ResolvedEffects::default(),
                );
            }
        }
        self.rules
            .as_mut()
            .unwrap()
            .pending
            .retain(|p| !close.contains(&p.instance));
        self.rules.as_mut().unwrap().expire(self.next_tick);
        Ok(())
    }
    pub(super) fn run_rules(
        &mut self,
        c: &Validated,
        hook: RuleHook,
        execution: crate::Execution,
    ) -> Result<()> {
        if self.rules.is_none() {
            return Ok(());
        }
        self.refresh_rules(c, hook)?;
        let tick = self.next_tick;
        let day = (tick / 24 + 1) as u32;
        let expired = self
            .rules
            .as_ref()
            .unwrap()
            .queue
            .iter()
            .filter(|task| {
                let event = &book(c).events[task.event];
                event.hook == hook
                    && (self.rules.as_ref().unwrap().states[task.event].fires >= event.max_fires
                        || day > event.days[1])
            })
            .map(|task| {
                let event = &book(c).events[task.event];
                (
                    task.event,
                    task.owner,
                    if self.rules.as_ref().unwrap().states[task.event].fires >= event.max_fires {
                        "scheduled task discarded, firing limit reached"
                    } else {
                        "scheduled task discarded, event window ended"
                    },
                )
            })
            .collect::<Vec<_>>();
        if !expired.is_empty() {
            let expired_keys = expired
                .iter()
                .map(|(event, owner, _)| (*event, owner.slot))
                .collect::<BTreeSet<_>>();
            self.rules.as_mut().unwrap().queue.retain(|task| {
                !(expired_keys.contains(&(task.event, task.owner.slot))
                    && book(c).events[task.event].hook == hook)
            });
            for (event, owner, outcome) in expired {
                self.rule_record(
                    c,
                    event,
                    None,
                    owner,
                    outcome,
                    None,
                    vec![],
                    ResolvedEffects::default(),
                );
            }
        }
        let snapshot = self.clone();
        type Evaluation = (
            usize,
            GovernmentId,
            bool,
            Vec<ConditionValue>,
            Option<String>,
            bool,
        );
        let evaluate = |(i, event): (usize, &Rule)| -> Option<Evaluation> {
            if event.hook != hook {
                return None;
            }
            let state = &snapshot.rules.as_ref().unwrap().states[i];
            let owner = snapshot.regions[region(c, &event.region)].controller;
            let due = snapshot
                .rules
                .as_ref()
                .unwrap()
                .queue
                .iter()
                .any(|d| d.event == i && d.due <= tick);
            if state.fires >= event.max_fires
                || day < event.days[0]
                || day > event.days[1]
                || state.last_evaluated == Some(tick)
            {
                return None;
            }
            if !due
                && (event.scheduled_only || !(day - event.days[0]).is_multiple_of(event.every_days))
            {
                return None;
            }
            if state
                .last
                .is_some_and(|last| tick < last + u64::from(event.cooldown_days) * 24)
            {
                return None;
            }
            let scheduled = snapshot
                .rules
                .as_ref()
                .unwrap()
                .queue
                .iter()
                .find(|d| d.event == i && d.due <= tick);
            if scheduled.is_some_and(|d| d.owner != owner) {
                return Some((
                    i,
                    owner,
                    false,
                    vec![],
                    Some("scheduled owner lost control".into()),
                    due,
                ));
            }
            let (mut met, mut values, mut reason) =
                snapshot.check_rule_condition(c, owner, &event.id, &event.when);
            if met {
                let (valid, mut more, why) =
                    snapshot.check_rule_condition(c, owner, &event.id, &event.valid_while);
                met = valid;
                values.append(&mut more);
                if !valid {
                    reason = why;
                }
            }
            Some((i, owner, met, values, reason, due))
        };
        let mut evaluated: Vec<_> = match execution {
            crate::Execution::Serial => book(c)
                .events
                .iter()
                .enumerate()
                .filter_map(evaluate)
                .collect(),
            crate::Execution::Parallel => book(c)
                .events
                .par_iter()
                .enumerate()
                .filter_map(evaluate)
                .collect(),
        };
        evaluated.sort_by_key(|(i, ..)| (std::cmp::Reverse(book(c).events[*i].priority), *i));
        let mut effects_snapshot = self.clone();
        for (i, owner, met, values, reason, due) in evaluated {
            {
                let runtime = self.rules.as_mut().unwrap();
                let state = &mut runtime.states[i];
                state.last_evaluated = Some(tick);
                state.reason = reason.clone();
                state.values = values.clone();
                if due {
                    runtime.queue.retain(|d| !(d.event == i && d.due <= tick));
                }
            }
            if !met {
                continue;
            }
            let event = &book(c).events[i];
            if self
                .rules
                .as_ref()
                .unwrap()
                .pending
                .iter()
                .any(|p| p.owner == owner && book(c).events[p.event].root == event.root)
            {
                self.rules.as_mut().unwrap().states[i].reason =
                    Some("root already has a pending item".into());
                continue;
            }
            if event.kind == RuleKind::Agenda {
                let (used, last) = self.narrative_budget(owner);
                if used >= book(c).narrative_limit
                    || last.is_some_and(|last| {
                        tick < last + u64::from(book(c).narrative_gap_days) * 24
                    })
                {
                    self.rules.as_mut().unwrap().states[i].reason = Some("narrative budget".into());
                    continue;
                }
            }
            let options = snapshot.option_views(c, i, owner);
            if matches!(event.kind, RuleKind::Agenda | RuleKind::Crisis) && {
                let viable: Vec<_> = options.iter().filter(|o| o.available).collect();
                viable.len() < 2 || viable.iter().all(|o| o.effects == viable[0].effects)
            } {
                self.rules.as_mut().unwrap().states[i].reason =
                    Some("fewer than two feasible options".into());
                continue;
            }
            if self.rules.as_ref().unwrap().pending.len() >= 1024 {
                return Err("too many pending rule items".into());
            }
            let instance = self.rules.as_ref().unwrap().next_instance;
            let resolved = book(c).resolve(&event.id, &event.effects)?;
            let outcome = if event.kind == RuleKind::Automatic {
                let mut budget_candidate = effects_snapshot.clone();
                let mut candidate = self.clone();
                match budget_candidate
                    .reserve_rule_costs(c, owner, &resolved.effects)
                    .and_then(|_| candidate.rule_effects(c, i, owner, instance, &resolved.effects))
                {
                    Ok(()) => {
                        effects_snapshot = budget_candidate;
                        *self = candidate;
                        "applied"
                    }
                    Err(reason) => {
                        self.rule_record(
                            c,
                            i,
                            None,
                            owner,
                            &format!("rejected, {reason}"),
                            None,
                            values.clone(),
                            ResolvedEffects::default(),
                        );
                        self.rules.as_mut().unwrap().states[i].reason = Some(reason);
                        continue;
                    }
                }
            } else {
                if event.kind != RuleKind::Notice {
                    let expires = add((tick / 24) * 24, u64::from(event.lifetime_days) * 24)?
                        .min(u64::from(c.scenario().days) * 24);
                    self.rules.as_mut().unwrap().pending.push(Pending {
                        instance,
                        event: i,
                        owner,
                        opened: tick,
                        expires,
                        last_reminder: false,
                    });
                }
                if event.kind == RuleKind::Agenda {
                    let narrative =
                        &mut self.rules.as_mut().unwrap().narrative[owner.slot as usize];
                    narrative.used = narrative
                        .used
                        .checked_add(1)
                        .ok_or("narrative count overflow")?;
                    narrative.last = Some(tick);
                }
                "opened"
            };
            let runtime = self.rules.as_mut().unwrap();
            runtime.next_instance = add(instance, 1)?;
            let state = &mut runtime.states[i];
            state.fires += 1;
            state.last = Some(tick);
            state.reason = Some(outcome.into());
            self.rule_record(c, i, Some(instance), owner, outcome, None, values, resolved);
        }
        Ok(())
    }
    pub(super) fn apply_event(
        &mut self,
        c: &Validated,
        seat: SeatId,
        cmd: ChooseEvent,
    ) -> Result<Receipt> {
        let tick = self.next_tick;
        let reply = |decision| Receipt {
            request: cmd.request,
            tick,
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
            || actor.history.contains_key(&cmd.request)
            || self.people_conflict(seat, cmd.request)
            || self.engineering_conflict(seat, cmd.request)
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
        let runtime = self.rules.as_ref().ok_or("no declarative rules module")?;
        if let Some((old, r)) = runtime.history[seat.0 as usize].get(&cmd.request) {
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
            Decision::Applied
        };
        let mut result = decision;
        if result == Decision::Applied {
            if let Some(p) = runtime
                .pending
                .iter()
                .find(|p| p.instance == cmd.instance)
                .cloned()
            {
                let event = &book(c).events[p.event];
                if p.owner != cmd.government
                    || self.regions[region(c, &event.region)].controller != cmd.government
                {
                    result = Decision::Unauthorized;
                } else if self.next_tick >= p.expires
                    || !self
                        .check_rule_condition(c, p.owner, &event.id, &event.valid_while)
                        .0
                {
                    result = Decision::InvalidRequest;
                } else if let Some(option) = event.options.get(cmd.option as usize) {
                    let (met, values, _) = self.check_rule_condition(
                        c,
                        p.owner,
                        &format!("{}/{}", event.id, option.id),
                        &option.when,
                    );
                    if !met {
                        result = Decision::InvalidRequest;
                    } else {
                        let mut candidate = self.clone();
                        let resolved = book(c).resolve(&event.id, &option.effects)?;
                        if candidate
                            .rule_effects(c, p.event, p.owner, p.instance, &resolved.effects)
                            .is_err()
                        {
                            result = Decision::InvalidRequest;
                        } else {
                            candidate
                                .rules
                                .as_mut()
                                .unwrap()
                                .pending
                                .retain(|v| v.instance != p.instance);
                            candidate.rule_record(
                                c,
                                p.event,
                                Some(p.instance),
                                p.owner,
                                "selected",
                                Some(cmd.option),
                                values,
                                resolved,
                            );
                            *self = candidate;
                        }
                    }
                } else {
                    result = Decision::InvalidRequest;
                }
            } else {
                result = Decision::InvalidRequest;
            }
        }
        let receipt = reply(result);
        self.rules.as_mut().unwrap().history[seat.0 as usize].insert(cmd.request, (cmd, receipt));
        Ok(receipt)
    }
}
impl Engine {
    pub fn rule_diagnostics(&self) -> Vec<RuleDiagnostic> {
        self.state.rules.as_ref().map_or_else(Vec::new, |r| {
            r.states
                .iter()
                .zip(&book(&self.content).events)
                .map(|(s, e)| RuleDiagnostic {
                    key: e.id.clone(),
                    fires: s.fires,
                    last_evaluated: s.last_evaluated,
                    reason: s.reason.clone(),
                    values: s.values.clone(),
                })
                .collect()
        })
    }
    pub fn rule_records(&self) -> &[RuleRecord] {
        self.state.rules.as_ref().map_or(&[], |r| &r.records)
    }
}
impl State {
    pub(super) fn validate_rules(&self, c: &Validated) -> Result<()> {
        let (r, b) = match (&self.rules, &c.extensions().rules) {
            (None, None) => return Ok(()),
            (Some(r), Some(b)) => (r, b),
            _ => return Err("declarative rules state mismatch".into()),
        };
        if r.states.len() != b.events.len()
            || r.variables.keys().ne(b.variables.keys())
            || r.history.len() != self.seats.len()
            || r.narrative.len() != self.governments.len()
            || r.next_instance == 0
            || r.pending.len() > 1024
            || r.queue.len() > 1024
        {
            return Err("invalid rule state dimensions".into());
        }
        let valid_owner = |g: GovernmentId| {
            (g.slot as usize) < self.governments.len()
                && g.generation > 0
                && g.generation <= self.governments[g.slot as usize].generation
        };
        let mut ids = BTreeSet::new();
        let mut roots = BTreeSet::new();
        for p in &r.pending {
            let e = b.events.get(p.event).ok_or("unknown pending event")?;
            if !ids.insert(p.instance)
                || !roots.insert((p.owner.slot, e.root.clone()))
                || p.instance == 0
                || p.instance >= r.next_instance
                || !self.live(p.owner)
                || p.opened >= self.next_tick
                || p.expires <= p.opened
                || p.expires > u64::from(c.scenario().days) * 24
                || p.expires
                    != ((p.opened / 24) * 24 + u64::from(e.lifetime_days) * 24)
                        .min(u64::from(c.scenario().days) * 24)
                || e.kind == RuleKind::Automatic
                || e.kind == RuleKind::Notice
                || p.last_reminder && p.expires.saturating_sub(self.next_tick) > 24
            {
                return Err("invalid pending event lifecycle".into());
            }
        }
        let mut queued = BTreeSet::new();
        for d in &r.queue {
            if d.event >= b.events.len()
                || !self.live(d.owner)
                || d.due >= u64::from(c.scenario().days) * 24
                || r.states[d.event]
                    .last_evaluated
                    .is_some_and(|tick| tick >= d.due)
                || !queued.insert((d.event, d.owner.slot))
            {
                return Err("invalid delayed event queue".into());
            }
            if !r.records.iter().any(|record| {
                record.government.slot == d.owner.slot && record.effects.iter().any(|effect| {
                    matches!(effect, RuleEffect::Schedule {event,hours}
                        if event == &b.events[d.event].id && record.tick.checked_add(u64::from(*hours)) == Some(d.due))
                })
            }) {
                return Err("delayed event has no scheduling history".into());
            }
        }
        let mut active = r.modifiers.iter();
        let settlement = (self.next_tick / 24 * 24).checked_sub(1);
        let mut settled = BTreeMap::new();
        let mut regional = initial_state(c);
        let mut selections = BTreeMap::new();
        let mut variables = b.variables.clone();
        let mut counts = vec![0u32; b.events.len()];
        let mut instances = BTreeSet::new();
        let mut opened = BTreeMap::new();
        let mut closed = BTreeSet::new();
        let mut narratives = vec![Narrative::default(); self.governments.len()];
        let mut last_tick = 0;
        for record in &r.records {
            let i = b
                .events
                .binary_search_by(|e| e.id.cmp(&record.event))
                .map_err(|_| "unknown event log source")?;
            if record.title != b.events[i].title
                || record.tick >= self.next_tick
                || record.tick < last_tick
                || !valid_owner(record.government)
                || record.values.len() > 256
            {
                return Err("invalid event record time or authority".into());
            }
            last_tick = record.tick;
            if matches!(record.outcome.as_str(), "applied" | "opened") {
                let instance = record.instance.ok_or("missing fired instance")?;
                if instance == 0 || instance >= r.next_instance || !instances.insert(instance) {
                    return Err("duplicate event instance".into());
                }
                counts[i] = counts[i].checked_add(1).ok_or("event count overflow")?;
                if (record.outcome == "applied") != (b.events[i].kind == RuleKind::Automatic) {
                    return Err("event mode disagrees with outcome".into());
                }
                opened.insert(instance, (i, record.government.slot, record.tick));
                if record.outcome == "opened" && b.events[i].kind == RuleKind::Agenda {
                    let n = &mut narratives[record.government.slot as usize];
                    n.used += 1;
                    n.last = Some(record.tick);
                }
            } else if let Some(instance) = record.instance
                && (opened.get(&instance).is_none_or(|(event, owner, tick)| {
                    *event != i || *owner != record.government.slot || *tick > record.tick
                }) || record.outcome != "last day reminder" && !closed.insert(instance))
            {
                return Err("invalid closed event history".into());
            }
            let expected = if record.outcome == "applied" {
                b.events[i].effects.as_slice()
            } else if record.outcome == "selected" {
                b.events[i]
                    .options
                    .get(record.option.ok_or("missing event option")? as usize)
                    .ok_or("unknown selected option")?
                    .effects
                    .as_slice()
            } else {
                &[]
            };
            if record.outcome == "selected" {
                let instance = record.instance.ok_or("missing selected instance")?;
                selections.insert(
                    instance,
                    (record.government, record.tick, record.option.unwrap()),
                );
            } else if record.option.is_some() {
                return Err("unexpected selected option".into());
            }
            let expected = b.resolve(&record.event, expected)?;
            if record.effects != expected.effects
                || record.source != source(c, i, record.option, expected.paths)
            {
                return Err("saved effects disagree with event definition or source".into());
            }
            for (index, effect) in record.effects.iter().enumerate() {
                update_state(&mut regional, effect)?;
                if let RuleEffect::Production {
                    region: key,
                    resource,
                    basis_points,
                    days,
                    cap,
                } = effect
                {
                    let end = record.tick + u64::from(*days) * 24;
                    if b.library.is_some()
                        && self.accounts.is_some()
                        && let Some(tick) = settlement
                        && record.tick <= tick
                        && tick < end
                        && !(record.tick == tick
                            && record.outcome == "applied"
                            && b.events[i].hook == RuleHook::DayEnd)
                    {
                        let (sources, bp, limit) = settled
                            .entry((region(c, key), resource))
                            .or_insert((Vec::new(), 0i128, u64::MAX));
                        sources.push((record.instance.unwrap(), index));
                        *bp += i128::from(*basis_points);
                        *limit = (*limit).min(cap.unwrap_or(u64::MAX));
                    }
                    let matches = active.as_slice().first().is_some_and(|m| {
                        m.event == i
                            && self.live(m.owner)
                            && m.owner.slot == record.government.slot
                            && m.start == record.tick
                            && m.end == end
                            && m.region == region(c, key)
                            && m.resource == *resource
                            && m.bp == *basis_points
                            && m.cap == *cap
                            && m.origin
                                == b.library
                                    .as_ref()
                                    .map(|_| (record.instance.unwrap(), index))
                    });
                    // Legacy saves purged expired entries at the next hook.
                    if end <= self.next_tick && (b.library.is_some() || !matches) {
                        continue;
                    }
                    if matches {
                        active.next();
                    } else {
                        return Err("production modifier has no matching effect history".into());
                    }
                }
                if let RuleEffect::Variable { key, delta } = effect {
                    let value = variables
                        .get_mut(key)
                        .ok_or("unknown saved rule variable")?;
                    *value = value.checked_add(*delta).ok_or("saved variable overflow")?;
                }
            }
        }
        if let Some(accounts) = &self.accounts {
            for (i, site) in accounts.sites.iter().enumerate() {
                if let Some(day) = &site.last {
                    for (key, flow) in &day.flows {
                        if let Some(trace) = &flow.rule_output {
                            let expected =
                                settled.remove(&(i, key)).ok_or("orphan production trace")?;
                            trace.check(expected, flow.produced)?;
                        }
                    }
                }
            }
        }
        if !settled.is_empty() {
            return Err("missing production trace".into());
        }
        if active.next().is_some() || regional != r.region_state {
            return Err("rule modifier or regional history imbalance".into());
        }
        if variables != r.variables {
            return Err("rule variable history imbalance".into());
        }
        if instances.len() as u64 + 1 != r.next_instance
            || narratives
                .iter()
                .zip(&r.narrative)
                .any(|(a, b)| a.used != b.used || a.last != b.last)
        {
            return Err("event instance or narrative budget history mismatch".into());
        }
        for (i, s) in r.states.iter().enumerate() {
            if s.fires != counts[i]
                || s.fires > b.events[i].max_fires
                || s.values.len() > 256
                || s.last_evaluated.is_some_and(|t| t >= self.next_tick)
                || s.last > s.last_evaluated
                || s.last
                    != r.records
                        .iter()
                        .rev()
                        .find(|entry| {
                            entry.event == b.events[i].id
                                && matches!(entry.outcome.as_str(), "applied" | "opened")
                        })
                        .map(|entry| entry.tick)
            {
                return Err("rule firing history mismatch".into());
            }
        }
        for (instance, (event, owner, tick)) in &opened {
            if matches!(
                b.events[*event].kind,
                RuleKind::Agenda | RuleKind::Alert | RuleKind::Crisis
            ) && !closed.contains(instance)
                && !r.pending.iter().any(|p| {
                    p.instance == *instance
                        && p.owner.slot == *owner
                        && p.event == *event
                        && p.opened == *tick
                })
            {
                return Err("missing pending event".into());
            }
        }
        for p in &r.pending {
            if !r.records.iter().any(|entry| {
                entry.instance == Some(p.instance)
                    && entry.event == b.events[p.event].id
                    && entry.tick == p.opened
                    && entry.outcome == "opened"
            }) || r.records.iter().any(|entry| {
                entry.instance == Some(p.instance)
                    && entry.outcome != "opened"
                    && entry.outcome != "last day reminder"
            }) {
                return Err("pending event has no open history".into());
            }
        }
        for (seat, h) in r.history.iter().enumerate() {
            for (id, (cmd, reply)) in h {
                if reply.decision == Decision::Applied
                    && selections.remove(&cmd.instance)
                        != Some((cmd.government, reply.tick, cmd.option))
                {
                    return Err("event receipt has no selection".into());
                }
                if *id == 0
                    || cmd.request != *id
                    || reply.request != *id
                    || reply.tick >= self.next_tick
                    || self.seats[seat].history.contains_key(id)
                    || self
                        .accounts
                        .as_ref()
                        .is_some_and(|a| a.policies[seat].contains_key(id))
                    || self
                        .people
                        .as_ref()
                        .is_some_and(|p| p.history[seat].contains_key(id))
                    || self
                        .works
                        .as_ref()
                        .is_some_and(|w| w.history[seat].contains_key(id))
                    || self
                        .admin
                        .queued
                        .values()
                        .flatten()
                        .any(|(s, v)| s.0 as usize == seat && v.request == *id)
                {
                    return Err("invalid event command history".into());
                }
            }
        }
        if !selections.is_empty() {
            return Err("missing event receipt".into());
        }
        Ok(())
    }
}
impl State {
    fn rule_query(&self, c: &Validated, g: GovernmentId, q: &RuleQuery) -> Result<i128> {
        let local = |key: &str| -> Result<usize> {
            let i = region(c, key);
            if self.regions[i].controller != g {
                Err("query target is not controlled".into())
            } else {
                Ok(i)
            }
        };
        let value = match q {
            RuleQuery::RegionState { key, region } => {
                local(region)?;
                i128::from(self.rules.as_ref().unwrap().region_state[key][region])
            }
            RuleQuery::ProductionBp { region, resource } => {
                self.rule_output(local(region)?, resource)?.0
            }
            RuleQuery::Produced { region, resource } => {
                let last = self.accounts.as_ref().unwrap().sites[local(region)?]
                    .last
                    .as_ref();
                if last.is_some_and(|d| d.government != g) {
                    return Err("production report is not visible".into());
                }
                i128::from(last.map_or(0, |d| d.flows[resource].produced))
            }
            RuleQuery::LawLevel { group } => i128::from(
                self.admin.laws[g.slot as usize]
                    .iter()
                    .find(|l| l.group == *group)
                    .ok_or("no active law")?
                    .level,
            ),
            RuleQuery::Day => i128::from(self.next_tick / 24 + 1),
            RuleQuery::Tick => i128::from(self.next_tick),
            RuleQuery::Stock {
                region: key,
                resource,
            } => {
                let i = local(key)?;
                let stock = &self.regions[i].industry;
                i128::from(
                    if c.extensions()
                        .economy
                        .as_ref()
                        .map_or(&c.scenario().resources[0], |e| &e.primary)
                        == resource
                    {
                        stock.stock
                    } else {
                        stock.other_stocks.get(resource).copied().unwrap_or(0)
                    },
                )
            }
            RuleQuery::Cash { region: key } => {
                local(key)?;
                i128::from(self.admin.cash[g.slot as usize])
            }
            RuleQuery::Population { region: key, age } => {
                i128::from(self.people.as_ref().unwrap().regions[local(key)?].ages[*age as usize])
            }
            RuleQuery::Workers {
                region: key,
                sector,
            } => i128::from(
                self.people
                    .as_ref()
                    .unwrap()
                    .jobs(local(key)?, *sector as usize),
            ),
            RuleQuery::Satisfaction {
                region: key,
                resource,
            } => self
                .people
                .as_ref()
                .unwrap()
                .view(c, local(key)?)
                .needs
                .get(resource)
                .map(|n| i128::from(n.satisfaction_bp))
                .ok_or("no civilian report yet")?,
            RuleQuery::ProjectProgress { project } | RuleQuery::ProjectDone { project } => {
                let cfg = c.extensions().engineering.as_ref().unwrap();
                let i = cfg
                    .projects
                    .binary_search_by(|p| p.id.cmp(project))
                    .unwrap();
                local(&cfg.projects[i].region)?;
                let view = self.engineering_view(c, g).unwrap();
                let p = view
                    .projects
                    .iter()
                    .find(|p| p.key == *project)
                    .ok_or("project is not controlled")?;
                if matches!(q, RuleQuery::ProjectDone { .. }) {
                    i128::from(p.stage == super::ProjectStage::Done)
                } else {
                    i128::from(p.progress)
                }
            }
            RuleQuery::Delivered { contract } | RuleQuery::Outstanding { contract } => {
                let o = self
                    .freight_view(c, g)
                    .into_iter()
                    .find(|o| o.id == *contract)
                    .ok_or("contract is not visible")?;
                i128::from(if matches!(q, RuleQuery::Delivered { .. }) {
                    o.accepted
                } else {
                    o.requested
                        .saturating_sub(o.accepted + o.lost + o.seized + o.returned)
                })
            }
            RuleQuery::Variable { key } => i128::from(self.rules.as_ref().unwrap().variables[key]),
            RuleQuery::Fired { event } => {
                let index = book(c)
                    .events
                    .binary_search_by(|r| r.id.cmp(event))
                    .unwrap();
                let target = &book(c).events[index];
                if self.regions[region(c, &target.region)].controller != g {
                    return Err("event count is not visible".into());
                }
                i128::from(self.rules.as_ref().unwrap().states[index].fires)
            }
        };
        Ok(value)
    }
    fn condition(
        &self,
        c: &Validated,
        g: GovernmentId,
        key: &str,
        condition: &Condition,
        values: &mut Vec<ConditionValue>,
        path: &mut u32,
    ) -> Result<bool> {
        *path += 1;
        Ok(match condition {
            Condition::Always => true,
            Condition::Named { key: name } => self.condition(
                c,
                g,
                key,
                &book(c).library.as_ref().unwrap().conditions[name],
                values,
                path,
            )?,
            Condition::All { terms } => {
                let mut result = true;
                for term in terms {
                    result &= self.condition(c, g, key, term, values, path)?;
                }
                result
            }
            Condition::Any { terms } => {
                let mut result = false;
                for term in terms {
                    result |= self.condition(c, g, key, term, values, path)?;
                }
                result
            }
            Condition::Not { term } => !self.condition(c, g, key, term, values, path)?,
            Condition::Controller {
                region: key,
                country,
            } => {
                self.governments[self.regions[region(c, key)].controller.slot as usize].country
                    == super::country(c, country)
            }
            Condition::Chance { basis_points } => {
                draw(c, self.next_tick, key, *path) < *basis_points
            }
            Condition::Compare { query, op, value } => {
                let actual = self.rule_query(c, g, query)?;
                values.push(ConditionValue {
                    query: query.clone(),
                    value: actual,
                });
                let expected = i128::from(*value);
                match op {
                    Comparison::Eq => actual == expected,
                    Comparison::Ne => actual != expected,
                    Comparison::Lt => actual < expected,
                    Comparison::Le => actual <= expected,
                    Comparison::Gt => actual > expected,
                    Comparison::Ge => actual >= expected,
                }
            }
        })
    }
    fn check_rule_condition(
        &self,
        c: &Validated,
        g: GovernmentId,
        key: &str,
        condition: &Condition,
    ) -> (bool, Vec<ConditionValue>, Option<String>) {
        let mut values = vec![];
        match self.condition(c, g, key, condition, &mut values, &mut 0) {
            Ok(true) => (true, values, None),
            Ok(false) => (false, values, Some("conditions not met".into())),
            Err(e) => (false, values, Some(e)),
        }
    }
    fn rule_effects(
        &mut self,
        c: &Validated,
        event: usize,
        g: GovernmentId,
        instance: u64,
        effects: &[RuleEffect],
    ) -> Result<()> {
        let support_transfers = effects
            .iter()
            .filter_map(|effect| match effect {
                RuleEffect::SupportTransfer {
                    region: key,
                    from,
                    to,
                    amount,
                    source,
                } => Some((region(c, key), from.clone(), to.clone(), *amount, *source)),
                _ => None,
            })
            .collect::<Vec<_>>();
        for (region, ..) in &support_transfers {
            if self.regions[*region].controller != g {
                return Err("support transfer target is not controlled".into());
            }
        }
        self.admin.transfer_support_batch(
            c,
            self.next_tick,
            &book(c).events[event].id,
            &support_transfers,
        )?;
        let local = |state: &State, key: &str| -> Result<usize> {
            let i = region(c, key);
            if state.regions[i].controller != g {
                Err("effect target is not controlled".into())
            } else {
                Ok(i)
            }
        };
        for (index, effect) in effects.iter().enumerate() {
            match effect {
                RuleEffect::Invoke { .. } => return Err("unresolved rule group".into()),
                RuleEffect::AddState { region, .. } | RuleEffect::SetState { region, .. } => {
                    local(self, region)?;
                    update_state(&mut self.rules.as_mut().unwrap().region_state, effect)?;
                }
                RuleEffect::Variable { key, delta } => {
                    let value = self.rules.as_mut().unwrap().variables.get_mut(key).unwrap();
                    *value = value.checked_add(*delta).ok_or("rule variable overflow")?;
                }
                RuleEffect::Resource {
                    region: key,
                    resource,
                    delta,
                } => {
                    let i = local(self, key)?;
                    let primary = c
                        .extensions()
                        .economy
                        .as_ref()
                        .map_or(&c.scenario().resources[0], |e| &e.primary);
                    let inventory = &mut self.regions[i].industry;
                    let quantity = if resource == primary {
                        &mut inventory.stock
                    } else {
                        inventory.other_stocks.entry(resource.clone()).or_default()
                    };
                    *quantity = if *delta >= 0 {
                        add(*quantity, *delta as u64)?
                    } else {
                        quantity
                            .checked_sub(delta.unsigned_abs())
                            .ok_or("insufficient event materials")?
                    };
                    let closing = *quantity;
                    if let Some(d) = self
                        .accounts
                        .as_mut()
                        .and_then(|a| a.sites[i].last.as_mut())
                        .filter(|d| u64::from(d.day) == self.next_tick / 24 + 1)
                    {
                        let flow = d.flows.get_mut(resource).unwrap();
                        if *delta > 0 {
                            flow.rule_added = add(flow.rule_added, *delta as u64)?;
                        } else {
                            flow.rule_removed = add(flow.rule_removed, delta.unsigned_abs())?;
                        }
                        flow.closing = closing;
                    }
                }
                RuleEffect::Cash { region: key, delta } => {
                    local(self, key)?;
                    let slot = g.slot as usize;
                    let cash = &mut self.admin.cash[slot];
                    *cash = if *delta >= 0 {
                        add(*cash, *delta as u64)?
                    } else {
                        cash.checked_sub(delta.unsigned_abs())
                            .ok_or("insufficient event cash")?
                    };
                    let a = self.accounts.as_mut().unwrap();
                    let balance = &mut a.country_cash[self.governments[slot].country.0 as usize];
                    *balance = if *delta >= 0 {
                        balance.checked_add(*delta as u128)
                    } else {
                        balance.checked_sub(u128::from(delta.unsigned_abs()))
                    }
                    .ok_or("event cash account overflow")?;
                    if let Some(f) = a.fiscal[slot]
                        .last
                        .as_mut()
                        .filter(|d| u64::from(d.day) == self.next_tick / 24 + 1)
                    {
                        if *delta > 0 {
                            f.rule_added = add(f.rule_added, *delta as u64)?;
                        } else {
                            f.rule_removed = add(f.rule_removed, delta.unsigned_abs())?;
                        }
                        f.closing = *cash;
                    }
                }
                RuleEffect::Production {
                    region: key,
                    resource,
                    basis_points,
                    days,
                    cap,
                } => {
                    let i = local(self, key)?;
                    let end = add(self.next_tick, u64::from(*days) * 24)?;
                    self.rules.as_mut().unwrap().modifiers.push(Modifier {
                        origin: book(c).library.as_ref().map(|_| (instance, index)),
                        event,
                        owner: g,
                        region: i,
                        resource: resource.clone(),
                        start: self.next_tick,
                        end,
                        bp: *basis_points,
                        cap: *cap,
                    });
                }
                RuleEffect::RepairRatio {
                    region: key,
                    basis_points,
                } => {
                    let i = local(self, key)?;
                    self.regions[i].industry.repair_bp = *basis_points;
                }
                RuleEffect::Project { project, action } => {
                    let i = c
                        .extensions()
                        .engineering
                        .as_ref()
                        .unwrap()
                        .projects
                        .binary_search_by(|p| p.id.cmp(project))
                        .unwrap();
                    let order = match action {
                        ProjectAction::Start => {
                            super::EngineeringOrder::Start(super::ProjectId(i as u32))
                        }
                        ProjectAction::Pause | ProjectAction::Resume => {
                            super::EngineeringOrder::Pause {
                                project: super::ProjectId(i as u32),
                                paused: *action == ProjectAction::Pause,
                            }
                        }
                        ProjectAction::Cancel => {
                            super::EngineeringOrder::Cancel(super::ProjectId(i as u32))
                        }
                    };
                    let before: Vec<_> = self.regions.iter().map(|r| r.industry.clone()).collect();
                    self.engineering_order(c, g, order)?;
                    if let Some(accounts) = &mut self.accounts {
                        let e = c.extensions().economy.as_ref().unwrap();
                        for (i, old) in before.iter().enumerate() {
                            if let Some(d) = accounts.sites[i]
                                .last
                                .as_mut()
                                .filter(|d| u64::from(d.day) == self.next_tick / 24 + 1)
                            {
                                for (key, flow) in &mut d.flows {
                                    let old = old.quantity(e, key);
                                    let new = self.regions[i].industry.quantity(e, key);
                                    if new > old {
                                        flow.project_returns =
                                            add(flow.project_returns, new - old)?;
                                    }
                                    if new < old {
                                        flow.projects = add(flow.projects, old - new)?;
                                    }
                                    flow.closing = new;
                                }
                            }
                        }
                    }
                }
                RuleEffect::SupportTransfer { .. } => {}
                RuleEffect::Appoint { role, person } => {
                    self.admin
                        .schedule_appointment(g, *role, person.clone(), self.next_tick)?;
                }
                RuleEffect::RenewLaw {
                    group,
                    duration_days,
                } => {
                    self.admin.schedule_law_renewal(
                        c,
                        g,
                        *group,
                        self.next_tick,
                        *duration_days,
                    )?;
                }
                RuleEffect::Law {
                    group,
                    level,
                    duration_days,
                } => {
                    self.admin.schedule_law(
                        c,
                        g,
                        *group,
                        *level,
                        self.next_tick,
                        *duration_days,
                    )?;
                }
                RuleEffect::Schedule { event: key, hours } => {
                    let runtime = self.rules.as_mut().unwrap();
                    if runtime.queue.len() >= 1024 {
                        return Err("delayed event queue is full".into());
                    }
                    let event = book(c).events.binary_search_by(|r| r.id.cmp(key)).unwrap();
                    let due = add(self.next_tick, u64::from(*hours))?;
                    if due >= u64::from(c.scenario().days) * 24 {
                        return Err("delayed event is outside campaign".into());
                    }
                    if runtime
                        .queue
                        .iter()
                        .any(|d| d.event == event && d.owner == g)
                    {
                        return Err("event is already scheduled".into());
                    }
                    runtime.queue.push(Delayed {
                        event,
                        owner: g,
                        due,
                    });
                    runtime
                        .queue
                        .sort_by_key(|d| (d.due, d.event, d.owner.slot));
                }
            }
        }
        Ok(())
    }
    fn reserve_rule_costs(
        &mut self,
        c: &Validated,
        g: GovernmentId,
        effects: &[RuleEffect],
    ) -> Result<()> {
        for e in effects {
            match e {
                RuleEffect::Cash { delta, .. } if *delta < 0 => {
                    self.admin.cash[g.slot as usize] = self.admin.cash[g.slot as usize]
                        .checked_sub(delta.unsigned_abs())
                        .ok_or("stage cash exhausted")?;
                }
                RuleEffect::Resource {
                    region: key,
                    resource,
                    delta,
                } if *delta < 0 => {
                    let i = region(c, key);
                    let inventory = &mut self.regions[i].industry;
                    let primary = c
                        .extensions()
                        .economy
                        .as_ref()
                        .map_or(&c.scenario().resources[0], |e| &e.primary);
                    let n = if resource == primary {
                        &mut inventory.stock
                    } else {
                        inventory.other_stocks.entry(resource.clone()).or_default()
                    };
                    *n = n
                        .checked_sub(delta.unsigned_abs())
                        .ok_or("stage stock exhausted")?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn feasible(
        &self,
        c: &Validated,
        event: usize,
        g: GovernmentId,
        effects: &[RuleEffect],
    ) -> Result<()> {
        let mut candidate = self.clone();
        candidate.rule_effects(c, event, g, 0, effects)
    }
    fn option_views(&self, c: &Validated, index: usize, g: GovernmentId) -> Vec<EventOptionView> {
        let event = &book(c).events[index];
        event
            .options
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let (met, _, reason) =
                    self.check_rule_condition(c, g, &format!("{}/{}", event.id, o.id), &o.when);
                let resolved = book(c)
                    .resolve(&event.id, &o.effects)
                    .expect("validated option");
                let error = if met {
                    self.feasible(c, index, g, &resolved.effects).err()
                } else {
                    reason
                };
                EventOptionView {
                    index: i as u32,
                    key: o.id.clone(),
                    title: o.title.clone(),
                    available: met && error.is_none(),
                    reason: error,
                    source: source(c, index, Some(i as u32), resolved.paths),
                    effects: resolved.effects,
                }
            })
            .collect()
    }
    fn narrative_budget(&self, g: GovernmentId) -> (u32, Option<u64>) {
        let nation = self.governments[g.slot as usize].country;
        let mut used = 0u32;
        let mut last = None;
        for (i, n) in self.rules.as_ref().unwrap().narrative.iter().enumerate() {
            if self.governments[i].country == nation {
                used = used.saturating_add(n.used);
                last = last.max(n.last);
            }
        }
        (used, last)
    }
    pub(super) fn rules_conflict(&self, seat: SeatId, id: u64) -> bool {
        self.rules
            .as_ref()
            .is_some_and(|r| r.history[seat.0 as usize].contains_key(&id))
    }
    pub(super) fn rule_output(&self, i: usize, key: &str) -> Result<(i128, u64)> {
        self.rules
            .as_ref()
            .map_or(Ok((0, u64::MAX)), |r| r.output(i, key, self.next_tick))
    }
    pub(super) fn rule_view(&self, c: &Validated, g: GovernmentId) -> Option<RuleView> {
        self.rules.as_ref().map(|r| {
            let pending = r
                .pending
                .iter()
                .filter(|p| {
                    p.owner == g
                        && self.next_tick < p.expires
                        && self.regions[region(c, &book(c).events[p.event].region)].controller == g
                })
                .map(|p| {
                    let e = &book(c).events[p.event];
                    RuleEventView {
                        instance: p.instance,
                        key: e.id.clone(),
                        root: e.root.clone(),
                        title: e.title.clone(),
                        kind: e.kind,
                        opened: p.opened,
                        expires: p.expires,
                        last_reminder: p.last_reminder,
                        options: self.option_views(c, p.event, g),
                    }
                })
                .collect();
            let controlled = |i: usize| self.regions[i].controller == g;
            let region_state = r
                .region_state
                .iter()
                .filter_map(|(key, map)| {
                    let visible: BTreeMap<_, _> = map
                        .iter()
                        .filter(|(k, _)| controlled(region(c, k)))
                        .map(|(k, n)| (k.clone(), *n))
                        .collect();
                    (!visible.is_empty()).then(|| (key.clone(), visible))
                })
                .collect();
            let production = r
                .modifiers
                .iter()
                .filter_map(|m| {
                    let (instance, effect_index) = m.origin?;
                    if m.owner != g || !controlled(m.region) || self.next_tick >= m.end {
                        return None;
                    }
                    let src = r
                        .records
                        .iter()
                        .rev()
                        .find(|entry| {
                            entry.instance == Some(instance)
                                && matches!(entry.outcome.as_str(), "selected" | "applied")
                        })?
                        .source
                        .as_ref()?;
                    Some(ProductionSource {
                        event: book(c).events[m.event].id.clone(),
                        instance,
                        effect_index,
                        option: src.option.clone(),
                        path: src.paths[effect_index].clone(),
                        region: c.scenario().regions[m.region].id.clone(),
                        resource: m.resource.clone(),
                        start: m.start,
                        end: m.end,
                        basis_points: m.bp,
                        cap: m.cap,
                    })
                })
                .collect();
            RuleView {
                region_state,
                production,
                pending,
                recent: r
                    .records
                    .iter()
                    .filter(|record| {
                        record.government == g
                            && self.regions[region(
                                c,
                                &book(c).events[book(c)
                                    .events
                                    .binary_search_by(|e| e.id.cmp(&record.event))
                                    .unwrap()]
                                .region,
                            )]
                            .controller
                                == g
                    })
                    .rev()
                    .take(12)
                    .cloned()
                    .collect(),
                narrative_used: self.narrative_budget(g).0,
                narrative_limit: book(c).narrative_limit,
            }
        })
    }
}
