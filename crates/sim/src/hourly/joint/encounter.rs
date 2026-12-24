use super::*;
use game_content::technology::Model;
use rayon::prelude::*;

#[derive(Clone, Debug, Default)]
pub(super) struct Effects {
    support: Vec<(GovernmentId, usize, u64)>,
    damage: BTreeMap<usize, u64>,
    shipping: BTreeMap<String, (u64, u64)>,
    landed: BTreeSet<u64>,
}
struct Participant<'a> {
    id: &'a str,
    owner: GovernmentId,
    model: &'a Model,
    kind: &'a Platform,
    duty: &'a Mission,
    n: u32,
    experience: u16,
}
fn draw(c: &Validated, t: u64, zone: &str, slot: u32, target: &str, kind: &str) -> u64 {
    let key =
        serde_json::to_vec(&("joint-12", c.scenario().seed, t, zone, slot, target, kind)).unwrap();
    u64::from_le_bytes(blake3::hash(&key).as_bytes()[..8].try_into().unwrap())
}
fn detect(sensor: u32, coverage: u16, concealment: u32) -> u64 {
    (u64::from(sensor) * u64::from(coverage) / u64::from(concealment)).min(9500)
}

#[derive(Default)]
struct Contact {
    tracks: Vec<Track>,
    hits: Vec<(String, u64)>,
    reports: Vec<Report>,
}
fn fight(
    w: &State,
    c: &Validated,
    t: u64,
    zone: &str,
    rows: &[Participant],
    tracks: &[Track],
) -> Contact {
    let mut result = Contact::default();
    let weather = c.joint().unwrap().coverage(zone, t);
    if weather == 0 {
        return result;
    }
    let mut owners: Vec<_> = rows.iter().map(|u| u.owner).collect();
    owners.sort_by_key(|g| g.slot);
    owners.dedup();
    for owner in owners {
        let ours = rows.iter().filter(|v| v.owner == owner).collect::<Vec<_>>();
        let sensor = ours.iter().map(|p| p.kind.detection).max().unwrap_or(0);
        if sensor == 0 {
            continue;
        }
        for v in rows.iter().filter(|v| hostile(w, c, owner, v.owner.slot)) {
            if let Some(x) = tracks.iter().find(|x| {
                x.target == v.id && x.observer == owner && x.zone == zone && x.expires > t
            }) {
                result.tracks.push(x.clone());
            } else if draw(c, t, zone, owner.slot, v.id, "search") % 10000
                < detect(sensor, weather, v.kind.concealment)
            {
                result.reports.push(Report {
                    tick: t,
                    owner,
                    event: "sighting".into(),
                    subject: v.id.into(),
                    amount: t + 6,
                });
                result.tracks.push(Track {
                    observer: owner,
                    target: v.id.into(),
                    zone: zone.into(),
                    seen: t,
                    expires: t + 6,
                });
            }
        }
        let mut contact = false;
        for air in [false, true] {
            let mut targets = rows
                .iter()
                .filter(|v| {
                    hostile(w, c, owner, v.owner.slot)
                        && v.kind.class.air() == air
                        && result
                            .tracks
                            .iter()
                            .any(|x| x.observer == owner && x.target == v.id)
                })
                .collect::<Vec<_>>();
            if targets.is_empty() {
                continue;
            }
            // A screen absorbs an attack before the transports or bombers it protects.
            targets.sort_by_key(|v| {
                (
                    match v.duty {
                        Mission::Escort(_) | Mission::Superiority(_) => 0,
                        Mission::Transport(_) | Mission::Landing { .. } => 2,
                        _ => 1,
                    },
                    v.id,
                )
            });
            let fire = ours
                .iter()
                .filter(|u| {
                    u.kind.class.air() == air
                        && matches!(
                            u.duty,
                            Mission::Control(_)
                                | Mission::Escort(_)
                                | Mission::Intercept(_)
                                | Mission::Blockade(_)
                                | Mission::Superiority(_)
                        )
                })
                .map(|u| {
                    u128::from(u.model.effective(u.kind.fire, u.model.fire_bp))
                        * u128::from(u.n)
                        * (8000 + u128::from(u.experience) / 2)
                        * u128::from(weather)
                        / 100_000_000
                })
                .sum::<u128>();
            if fire == 0 {
                continue;
            }
            let defense = targets
                .iter()
                .map(|u| {
                    u128::from(u.model.effective(u.kind.defense, u.model.defense_bp))
                        * u128::from(u.n)
                })
                .sum::<u128>();
            let jitter = 9000
                + draw(
                    c,
                    t,
                    zone,
                    owner.slot,
                    if air { "air" } else { "sea" },
                    "damage",
                ) % 2001;
            let mut hit = (fire * 100 / (100 + defense) * u128::from(jitter) / 10000) as u64;
            for v in targets {
                let h = hit.min(u64::from(v.n) * u64::from(v.kind.durability));
                if h > 0 {
                    result.hits.push((v.id.into(), h));
                }
                hit -= h;
            }
            contact = true;
        }
        if contact {
            result.reports.push(Report {
                tick: t,
                owner,
                event: "contact".into(),
                subject: zone.into(),
                amount: 1,
            });
        }
    }
    result
}
impl Joint {
    pub(in crate::hourly) fn fire_support(&self, g: GovernmentId, r: usize) -> u64 {
        self.effects
            .support
            .iter()
            .filter(|v| v.0 == g && v.1 == r)
            .map(|v| v.2)
            .sum()
    }
    fn lift(&self, b: &JointBook, m: &Operation) -> u64 {
        m.group
            .iter()
            .map(|e| {
                let f = &self.groups[&e.key];
                u64::from(f.active) * u64::from(b.platforms[&f.model].lift)
            })
            .sum()
    }
    pub(super) fn contact(
        &mut self,
        c: &Validated,
        w: &State,
        mode: crate::Execution,
    ) -> Result<()> {
        let t = w.next_tick;
        let b = c.joint().unwrap();
        self.effects = Effects::default();
        self.reports.retain(|x| x.tick + 168 > t);
        if w.diplomacy.is_none() && !war(c, t) {
            self.tracks.clear();
            return Ok(());
        }
        let mut by_zone: BTreeMap<&str, Vec<Participant>> = BTreeMap::new();
        let mut lifts = BTreeMap::new();
        for m in self
            .missions
            .values()
            .filter(|m| matches!(m.stage, Stage::Station | Stage::Outbound))
        {
            let zone = m.zone.as_deref().unwrap();
            if let Mission::Transport(edge) = &m.mission
                && m.stage == Stage::Station
            {
                *lifts.entry(edge.clone()).or_insert(0u64) += self.lift(b, m);
            }
            if w.diplomacy.as_ref().is_some_and(|d| !d.open(zone)) {
                continue;
            }
            for e in &m.group {
                let f = &self.groups[&e.key];
                if f.active == 0 {
                    continue;
                }
                by_zone.entry(zone).or_default().push(Participant {
                    id: &e.key,
                    owner: m.owner,
                    model: &c.technology().unwrap().models[&f.model],
                    kind: &b.platforms[&f.model],
                    duty: &e.duty,
                    n: f.active,
                    experience: f.experience_bp,
                });
            }
        }
        let zones = by_zone.into_iter().collect::<Vec<_>>();
        let run =
            |(zone, rows): &(&str, Vec<Participant>)| fight(w, c, t, zone, rows, &self.tracks);
        let events: Vec<_> = match mode {
            crate::Execution::Serial => zones.iter().map(run).collect(),
            crate::Execution::Parallel => zones.par_iter().map(run).collect(),
        };
        drop(zones);
        self.tracks.clear();
        for event in events {
            self.tracks.extend(event.tracks);
            self.reports.extend(event.reports);
            for (key, hit) in event.hits {
                let f = self.groups.get_mut(&key).unwrap();
                let p = &b.platforms[&f.model];
                let total = u64::from(f.damage) + hit;
                let lost = (total / u64::from(p.durability)).min(u64::from(f.active)) as u32;
                f.count -= lost;
                f.lost += lost;
                f.active -= lost;
                f.damage = if f.count == 0 {
                    0
                } else {
                    (total % u64::from(p.durability)) as u32
                };
                let people = u64::from(lost) * u64::from(p.crew);
                let rescued = people * u64::from(p.rescue_bp) / 10000;
                f.dead += people - rescued;
                f.wounded += rescued;
                *self.destroyed.entry(f.model.clone()).or_default() += u64::from(lost);
                let owner = f.owner;
                self.note(t, owner, "hit", &key, hit);
                if lost > 0 {
                    self.note(t, owner, "loss", &key, u64::from(lost));
                }
            }
        }
        self.tracks.retain(|x| {
            self.groups[&x.target].active > 0
                && self.missions.values().any(|m| {
                    m.owner == x.observer
                        && m.zone.as_ref() == Some(&x.zone)
                        && m.group.iter().any(|u| {
                            let f = &self.groups[&u.key];
                            f.active > 0 && b.platforms[&f.model].detection > 0
                        })
                })
        });
        for (edge, before) in lifts {
            let after = self
                .missions
                .values()
                .filter(|m| {
                    m.stage == Stage::Station
                        && matches!(&m.mission,Mission::Transport(k) if k==&edge)
                })
                .map(|m| self.lift(b, m))
                .sum();
            if before > after {
                self.effects.shipping.insert(edge, (before, after));
            }
        }
        // Strike and support strength is computed after interception. Landing
        // requires the actual escort, lift and air detachments to arrive together.
        for m in self.missions.values().filter(|m| m.stage == Stage::Station) {
            let zone = m.zone.as_deref().unwrap();
            let weather = b.coverage(zone, t);
            let mut escort = false;
            let mut air = false;
            let mut sensor = 0;
            for e in &m.group {
                let f = &self.groups[&e.key];
                let p = &b.platforms[&f.model];
                if f.active == 0 {
                    continue;
                }
                sensor = sensor.max(p.detection);
                escort |= matches!(e.duty, Mission::Control(_));
                air |= p.class.air();
            }
            if let Some(id) = m.passenger
                && escort
                && air
                && weather > 0
                && self.lift(b, m) >= w.army.as_ref().unwrap().load(id)
            {
                self.effects.landed.insert(m.id);
            }
            for e in &m.group {
                let f = self.groups.get_mut(&e.key).unwrap();
                let p = &b.platforms[&f.model];
                if f.active == 0 {
                    continue;
                }
                f.experience_bp = (f.experience_bp + 1).min(10000);
                if p.class.air() {
                    self.reports.push(Report {
                        tick: t,
                        owner: m.owner,
                        event: "sortie".into(),
                        subject: e.key.clone(),
                        amount: u64::from(f.active),
                    });
                }
                let Some(target) = e.duty.land() else {
                    continue;
                };
                if !p.class.air()
                    || draw(c, t, zone, m.owner.slot, target, "ground") % 10000
                        >= detect(sensor, weather, 100)
                {
                    continue;
                }
                let r = region(c, target);
                if matches!(e.duty, Mission::Strike(_)) {
                    let damage = u64::from(p.strike) * u64::from(f.active) / u64::from(e.launched);
                    *self.effects.damage.entry(r).or_default() += damage;
                } else if matches!(e.duty, Mission::Support(_)) {
                    self.effects.support.push((
                        m.owner,
                        r,
                        u64::from(p.fire) * u64::from(f.active),
                    ));
                }
            }
        }
        Ok(())
    }
    pub(super) fn finish(&mut self, c: &Validated, w: &mut State) -> Result<()> {
        let t = w.next_tick;
        let b = c.joint().unwrap();
        let effects = std::mem::take(&mut self.effects);
        for (edge, (before, after)) in effects.shipping {
            let n = w.intercept(c, &edge, before - after, before)?;
            if n > 0
                && let Some(owner) = self
                    .missions
                    .values()
                    .find(|m| matches!(&m.mission,Mission::Transport(k) if k==&edge))
                    .map(|m| m.owner)
            {
                self.note(t, owner, "cargo_lost", &edge, n);
            }
        }
        for (r, n) in effects.damage {
            let q = w.works.as_mut().unwrap().strike(c, r, n, t)?;
            if q > 0 {
                self.note(
                    t,
                    w.regions[r].controller,
                    "facility_damage",
                    &c.scenario().regions[r].id,
                    q,
                );
            }
        }
        let ids = self.missions.keys().copied().collect::<Vec<_>>();
        for id in ids {
            let mut m = self.missions.remove(&id).unwrap();
            if matches!(m.stage, Stage::Outbound | Stage::Station) {
                let lift = self.lift(b, &m);
                if let Some(unit) = m.passenger {
                    let a = w.army.as_mut().unwrap();
                    if a.load(unit) > lift {
                        a.transport_loss(unit, lift, t + 1)?;
                        if a.load(unit) == 0 {
                            m.passenger = None;
                            m.remaining = 0;
                        }
                    }
                    if effects.landed.contains(&id) && m.passenger.is_some() {
                        let k = m.mission.land().unwrap();
                        if hostile(w, c, m.owner, controller(w, c, k).slot) {
                            w.army.as_mut().unwrap().disembark(
                                unit,
                                RegionId(region(c, k) as u32),
                                t + 1,
                            );
                            self.note(t, m.owner, "landed", k, u64::from(unit.0));
                            m.passenger = None;
                        }
                    }
                }
                if m.stage == Stage::Station {
                    m.remaining = m.remaining.saturating_sub(1);
                }
                if m.group
                    .iter()
                    .all(|u| self.groups[&u.key].count == u.held_back)
                {
                    // No deployed hull or aircraft remains to bring the reserve back.
                    self.burned = add(self.burned, m.fuel)?;
                    self.note(t, m.owner, "mission_lost", &m.origin, id);
                    continue;
                }
                if m.remaining == 0 {
                    self.return_order(c, w, &mut m);
                }
            }
            self.missions.insert(id, m);
        }
        Ok(())
    }
    pub(in crate::hourly) fn repairs(
        &self,
        c: &Validated,
        g: GovernmentId,
        pools: &mut [economy::Pool],
        day: &mut FiscalDay,
    ) -> Result<Vec<String>> {
        let b = c.joint().unwrap();
        let e = c.extensions().economy.as_ref().unwrap();
        let mut work = vec![];
        for (id, f) in &self.groups {
            if f.owner != g
                || self.busy(id)
                || f.damage == 0
                || day.closing < b.repair_cost
                || day.unpaid != 0
                || !b.bases[&f.base].dockyard
            {
                continue;
            }
            let Some(pool) = pools.iter_mut().find(|p| p.index == region(c, &f.base)) else {
                continue;
            };
            if pool.tool(e, b.repair_spares, id)?.is_some() {
                continue;
            }
            day.closing -= b.repair_cost;
            day.engineering = add(day.engineering, b.repair_cost)?;
            work.push(id.clone());
        }
        Ok(work)
    }
    pub(in crate::hourly) fn repaired(&mut self, c: &Validated, ids: Vec<String>, t: u64) {
        for id in ids {
            let f = self.groups.get_mut(&id).unwrap();
            let q = f.damage.min(c.joint().unwrap().repair_points);
            f.damage -= q;
            let g = f.owner;
            self.note(t, g, "repair", &id, u64::from(q));
        }
    }
}
