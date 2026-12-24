//! Deterministic legacy-v1 regression simulator. No renderer or network dependency.
use game_content::{DayResult, Result, Validated, date_at};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod hourly;
pub mod rules;

#[derive(Clone, Copy)]
pub enum Execution {
    Serial,
    Parallel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shipment {
    contract: usize,
    amount: u64,
    arrive_day: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    next_tick: u64,
    stocks: Vec<u64>,
    repairs: Vec<u16>,
    points: Vec<u64>,
    received: Vec<u64>,
    shipments: Vec<Shipment>,
}

#[derive(Clone)]
pub struct Simulation {
    content: Validated,
    world: World,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    format: u32,
    rules: String,
    digest: String,
    content: Validated,
    world: World,
    checksum: String,
}

fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or("quantity overflow".into())
}
fn production(base: u64, repair_bp: u16, modifier: i128) -> Result<u64> {
    let factor = modifier
        .checked_add(10000)
        .ok_or("modifier overflow")?
        .max(0);
    let product = u128::from(base)
        .checked_mul(u128::from(10000 - repair_bp))
        .and_then(|x| x.checked_mul(factor as u128))
        .ok_or("production overflow")?;
    u64::try_from(product / 100000000).map_err(|_| "production range overflow".into())
}
fn sum(values: impl IntoIterator<Item = u64>) -> Result<u64> {
    values.into_iter().try_fold(0, add)
}

/// Proportional integer allocation, stable input order resolves equal remainders.
pub fn allocate(available: u64, requests: &[u64]) -> Result<Vec<u64>> {
    let total = requests.iter().try_fold(0u128, |s, &n| {
        s.checked_add(n.into()).ok_or("request sum overflow")
    })?;
    if total <= u128::from(available) {
        return Ok(requests.to_vec());
    }
    let mut out = Vec::with_capacity(requests.len());
    let mut remainders = Vec::new();
    for (i, &q) in requests.iter().enumerate() {
        let product = u128::from(q) * u128::from(available);
        out.push((product / total) as u64);
        remainders.push((product % total, i));
    }
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let left = available - sum(out.iter().copied())?;
    for &(_, i) in remainders.iter().take(left as usize) {
        out[i] += 1;
    }
    Ok(out)
}

impl Simulation {
    pub fn new(content: Validated) -> Result<Self> {
        if content.scenario().resources.len() != 1 || !content.extensions().is_empty() {
            return Err("this profile requires the hourly engine".into());
        }
        let content = content.revalidate()?;
        let s = content.scenario();
        let mut stocks = vec![0; s.regions.len()];
        for c in &s.cells {
            let i = s
                .regions
                .binary_search_by(|r| r.id.cmp(&c.region))
                .map_err(|_| "cell region missing")?;
            stocks[i] = c.opening;
        }
        let world = World {
            next_tick: 0,
            stocks,
            repairs: s.regions.iter().map(|r| r.repair_bp).collect(),
            points: vec![0; s.regions.len()],
            received: vec![0; s.contracts.len()],
            shipments: Vec::new(),
        };
        Ok(Self { content, world })
    }
    pub fn next_tick(&self) -> u64 {
        self.world.next_tick
    }
    pub fn content_digest(&self) -> String {
        self.content.digest()
    }
    pub fn state_digest(&self) -> String {
        let data =
            serde_json::to_vec(&(&self.content, &self.world)).expect("integer state serializes");
        blake3::hash(&data).to_hex().to_string()
    }
    fn validate_world(&self) -> Result<()> {
        let s = self.content.scenario();
        let w = &self.world;
        if w.next_tick > u64::from(s.days) * 24
            || w.stocks.len() != s.regions.len()
            || w.repairs.len() != w.stocks.len()
            || w.points.len() != w.stocks.len()
            || w.received.len() != s.contracts.len()
            || w.repairs.iter().any(|&x| x > 10000)
        {
            return Err("invalid snapshot dimensions or clock".into());
        }
        let mut transit = vec![0; s.contracts.len()];
        for x in &w.shipments {
            if x.contract >= transit.len()
                || x.amount == 0
                || u64::from(x.arrive_day) * 24 <= w.next_tick
            {
                return Err("invalid in-transit shipment".into());
            }
            transit[x.contract] = add(transit[x.contract], x.amount)?;
        }
        for (i, c) in s.contracts.iter().enumerate() {
            if add(w.received[i], transit[i])? > c.quantity {
                return Err("contract overdelivery".into());
            }
        }
        Ok(())
    }
    pub fn save_json(&self) -> Result<String> {
        self.validate_world()?;
        let save = Save {
            format: 1,
            rules: "legacy-v1".into(),
            digest: self.content.digest(),
            content: self.content.clone(),
            world: self.world.clone(),
            checksum: self.state_digest(),
        };
        serde_json::to_string_pretty(&save).map_err(|e| e.to_string())
    }
    pub fn restore_json(json: &str, expected_digest: &str) -> Result<Self> {
        let save: Save = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if save.format != 1 || save.rules != "legacy-v1" {
            return Err("unsupported save version".into());
        }
        if save.content.scenario().resources.len() != 1 || !save.content.extensions().is_empty() {
            return Err("legacy snapshot contains unsupported extensions".into());
        }
        let content = save.content.revalidate()?;
        if save.digest != content.digest() || save.digest != expected_digest {
            return Err("content mismatch".into());
        }
        let sim = Self {
            content,
            world: save.world,
        };
        sim.validate_world()?;
        if sim.state_digest() != save.checksum {
            return Err("snapshot checksum mismatch".into());
        }
        Ok(sim)
    }
    pub fn step(&mut self, execution: Execution) -> Result<Option<DayResult>> {
        if self.world.next_tick >= u64::from(self.content.scenario().days) * 24 {
            return Err("campaign finished".into());
        }
        let mut candidate = self.world.clone();
        let result = self.step_inner(&mut candidate, execution)?;
        let old = std::mem::replace(&mut self.world, candidate);
        if let Err(e) = self.validate_world() {
            self.world = old;
            return Err(e);
        }
        Ok(result)
    }
    fn step_inner(&self, w: &mut World, execution: Execution) -> Result<Option<DayResult>> {
        let s = self.content.scenario();
        let tick = w.next_tick;
        let day = (tick / 24 + 1) as u32;
        let ids: BTreeMap<_, _> = s
            .regions
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id.as_str(), i))
            .collect();
        for c in self.content.commands().iter().filter(|c| c.tick == tick) {
            w.repairs[ids[c.region.as_str()]] = c.value_bp;
        }
        w.next_tick += 1;
        if tick % 24 != 23 {
            return Ok(None);
        }
        let before = sum(w
            .stocks
            .iter()
            .copied()
            .chain(w.shipments.iter().map(|x| x.amount)))?;
        let mut later = Vec::new();
        for x in &w.shipments {
            if x.arrive_day == day {
                let i = ids[s.contracts[x.contract].to.as_str()];
                w.stocks[i] = add(w.stocks[i], x.amount)?;
                w.received[x.contract] = add(w.received[x.contract], x.amount)?;
            } else {
                later.push(x.clone());
            }
        }
        w.shipments = later;
        let modifier = s
            .modifiers
            .iter()
            .filter(|m| m.when.campaign_day.min <= day && day <= m.when.campaign_day.max)
            .try_fold(0i128, |a, m| {
                a.checked_add(i128::from(m.modifier.add_basis_points))
                    .ok_or("modifier overflow")
            })?;
        let calc = |c: &game_content::Cell| -> Result<(usize, u64)> {
            let i = ids[c.region.as_str()];
            Ok((i, production(c.base_output, w.repairs[i], modifier)?))
        };
        let outputs: Result<Vec<_>> = match execution {
            Execution::Serial => s.cells.iter().map(calc).collect(),
            Execution::Parallel => s.cells.par_iter().map(calc).collect(),
        };
        let outputs = outputs?;
        let output = sum(outputs.iter().map(|(_, n)| *n))?;
        for (i, n) in outputs {
            w.stocks[i] = add(w.stocks[i], n)?;
        }
        let mut needs = vec![0u64; s.regions.len()];
        for c in &s.cells {
            let i = ids[c.region.as_str()];
            needs[i] = add(needs[i], c.daily_need)?;
        }
        for e in s.events.iter().filter(|e| e.day == day) {
            let i = ids[e.region.as_str()];
            needs[i] = add(needs[i], e.extra_need)?;
        }
        let mut used = 0;
        for (stock, need) in w.stocks.iter_mut().zip(needs) {
            let q = (*stock).min(need);
            *stock -= q;
            used = add(used, q)?;
        }
        let mut capacity = Vec::new();
        for l in &s.lanes {
            capacity
                .push(add(l.capacity, w.points[ids[l.from.as_str()]] / 10000)?.min(l.max_capacity));
        }
        let mut sent = vec![0; s.contracts.len()];
        for (source, _) in s.regions.iter().enumerate() {
            for priority in (0..=255u8).rev() {
                let group: Vec<_> = s
                    .contracts
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| ids[c.from.as_str()] == source && c.priority == priority)
                    .map(|(i, _)| i)
                    .collect();
                if group.is_empty() {
                    continue;
                }
                let mut possible = vec![0u64; s.contracts.len()];
                for (li, l) in s
                    .lanes
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| ids[l.from.as_str()] == source)
                {
                    let members: Vec<_> = group
                        .iter()
                        .copied()
                        .filter(|&i| s.contracts[i].to == l.to)
                        .collect();
                    let mut requests = Vec::new();
                    for &i in &members {
                        let c = &s.contracts[i];
                        let in_transit = sum(w
                            .shipments
                            .iter()
                            .filter(|x| x.contract == i)
                            .map(|x| x.amount))?;
                        let left = c
                            .quantity
                            .checked_sub(add(w.received[i], in_transit)?)
                            .ok_or("overdelivery")?;
                        let control = s.regions[source].controller == c.supplier
                            && s.regions[ids[c.to.as_str()]].controller == c.recipient;
                        requests.push(
                            if control
                                && u64::from(day) + u64::from(l.travel_days) <= u64::from(c.due_day)
                            {
                                left
                            } else {
                                0
                            },
                        );
                    }
                    for (i, q) in members.into_iter().zip(allocate(capacity[li], &requests)?) {
                        possible[i] = q;
                    }
                }
                let requests: Vec<_> = group.iter().map(|&i| possible[i]).collect();
                for (i, q) in group
                    .into_iter()
                    .zip(allocate(w.stocks[source], &requests)?)
                {
                    if q == 0 {
                        continue;
                    }
                    let c = &s.contracts[i];
                    let li = s
                        .lanes
                        .iter()
                        .position(|l| l.from == c.from && l.to == c.to)
                        .ok_or("lane not found")?;
                    capacity[li] -= q;
                    w.stocks[source] -= q;
                    sent[i] = q;
                    w.shipments.push(Shipment {
                        contract: i,
                        amount: q,
                        arrive_day: day + s.lanes[li].travel_days,
                    });
                }
            }
        }
        for c in s.cells.iter().filter(|c| c.base_output > 0) {
            let i = ids[c.region.as_str()];
            w.points[i] = add(w.points[i], u64::from(w.repairs[i]))?;
        }
        let transit = sum(w.shipments.iter().map(|x| x.amount))?;
        let after = sum(w.stocks.iter().copied().chain(std::iter::once(transit)))?;
        if u128::from(before) + u128::from(output) != u128::from(after) + u128::from(used) {
            return Err("material conservation failed".into());
        }
        Ok(Some(DayResult {
            day,
            date: date_at(&s.start, day - 1)?,
            output,
            used,
            sent,
            transit,
            stocks: w.stocks.clone(),
            states: s
                .contracts
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    if w.received[i] >= c.quantity {
                        "met"
                    } else if day >= c.due_day {
                        "missed"
                    } else {
                        "active"
                    }
                    .into()
                })
                .collect(),
        }))
    }
}
