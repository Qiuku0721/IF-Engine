use super::*;
impl Joint {
    pub(in crate::hourly) fn equipment_balance(
        &self,
        c: &Validated,
        balance: &mut BTreeMap<&str, i128>,
    ) -> Result<()> {
        let mut adjust = |model: &str, n: i128| -> Result<()> {
            *balance
                .get_mut(model)
                .ok_or("missing naval or aircraft equipment")? += n;
            Ok(())
        };
        for f in c.joint().unwrap().forces.values() {
            adjust(&f.model, i128::from(f.count))?;
        }
        for f in self.groups.values() {
            adjust(&f.model, -i128::from(f.count) - i128::from(f.detained))?;
            if let Some(x) = &f.refit {
                adjust(&x.model, -i128::from(f.count))?;
            }
        }
        for (model, n) in &self.destroyed {
            adjust(model, -i128::from(*n))?;
        }
        Ok(())
    }
}
impl State {
    pub(in crate::hourly) fn validate_joint(&self, c: &Validated) -> Result<()> {
        let Some(j) = &self.joint else {
            return if c.joint().is_none()
                && self
                    .army
                    .as_ref()
                    .is_none_or(|a| a.at_sea().next().is_none())
            {
                Ok(())
            } else {
                Err("missing joint state".into())
            };
        };
        let b = c.joint().ok_or("unexpected joint state")?;
        let tick = self.next_tick;
        if j.history.len() != self.seats.len()
            || j.groups.keys().ne(b.forces.keys())
            || j.sequence > tick
            || j.reports.iter().any(|r| {
                r.tick >= tick
                    || r.tick + 168 < tick
                    || r.owner.slot as usize >= self.governments.len()
            })
        {
            return Err("invalid joint dimensions or report".into());
        }
        let mut launches = BTreeMap::new();
        for (i, h) in j.history.iter().enumerate() {
            let s = SeatId(i as u32);
            for (&id, (cmd, r)) in h {
                if id == 0
                    || id != cmd.request
                    || id != r.request
                    || r.tick >= tick
                    || self.other_request(s, id)
                    || self.army_conflict(s, id)
                    || self.tech_conflict(s, id)
                {
                    return Err("joint receipt conflict".into());
                }
                if r.decision == Decision::Applied
                    && let JointOrder::Launch {
                        units,
                        mission,
                        hours,
                        ..
                    } = &cmd.order
                {
                    launches.insert(r.tick, (cmd.government.slot, units, mission, *hours));
                }
            }
        }
        if launches.len() as u64 != j.sequence {
            return Err("missing joint authorizations".into());
        }
        let mut parked = BTreeMap::new();
        let mut losses = 0u128;
        for (id, f) in &j.groups {
            let original = &b.forces[id];
            let Some(p) = b.platforms.get(&f.model) else {
                return Err("unknown joint model".into());
            };
            let initial = &b.platforms[&original.model];
            let nation = country(
                c,
                &c.scenario().regions[region(c, &original.base)].controller,
            );
            if !self.live(f.owner)
                || self.governments[f.owner.slot as usize].country != nation
                || !b.bases.contains_key(&f.base)
                || u64::from(f.count) + u64::from(f.lost) + u64::from(f.detained)
                    != u64::from(original.count)
                || p.class != initial.class
                || p.crew != initial.crew
                || f.damage >= p.durability
                || f.active > f.count
                || f.experience_bp > 10000
                || u128::from(f.dead) + u128::from(f.wounded)
                    != u128::from(f.lost) * u128::from(p.crew)
                || f.refit.as_ref().is_some_and(|x| {
                    x.ready < tick
                        || x.ready > u64::from(c.scenario().days) * 24
                        || b.platforms
                            .get(&x.model)
                            .is_none_or(|m| m.class != p.class || m.crew != p.crew)
                        || j.busy(id)
                })
            {
                return Err(format!("invalid personnel, equipment or base {id}"));
            }
            losses += u128::from(f.lost);
            let base = &b.bases[&f.base];
            let used = parked.entry((&f.base, p.class.air())).or_insert(0u64);
            *used += u64::from(f.count);
            if *used
                > u64::from(if p.class.air() {
                    base.stands
                } else {
                    base.berths
                })
            {
                return Err("parking capacity exceeded".into());
            }
        }
        if j.destroyed.values().map(|&q| u128::from(q)).sum::<u128>() != losses {
            return Err("unbalanced joint losses".into());
        }
        let mut fuel = u128::from(j.burned) + u128::from(j.returned);
        let mut deployed = BTreeSet::new();
        let mut passengers = BTreeSet::new();
        let mut air_used = BTreeMap::new();
        for (&id, m) in &j.missions {
            let Some((slot, units, mission, hours)) = launches.get(&m.started) else {
                return Err("unissued operation".into());
            };
            if id == 0
                || id > j.sequence
                || m.id != id
                || m.owner.slot != *slot
                || !self.live(m.owner)
                || !b.bases.contains_key(&m.origin)
                || &m.mission != *mission
                || m.mission.sector(b).is_none()
                || m.group.len() != units.len()
                || m.group.is_empty()
                || m.remaining > *hours
                || m.launch < m.started
                || m.launch > u64::from(c.scenario().days) * 24
                || m.zone.as_ref().is_some_and(|z| !b.sectors.contains_key(z))
                || m.route.iter().any(|k| !b.sectors.contains_key(k))
                || m.return_base
                    .as_ref()
                    .is_some_and(|k| !b.bases.contains_key(k))
                || (m.stage == Stage::Returning) != m.return_base.is_some()
                || (m.stage == Stage::Preparing
                    && (m.zone.is_some() || m.launch < tick || m.passenger.is_none()))
                || (m.stage == Stage::Station
                    && (!m.route.is_empty() || m.zone.as_deref() != m.mission.sector(b)))
                || (m.stage == Stage::Outbound && m.zone.is_none())
                || m.route
                    .windows(2)
                    .any(|v| b.route(c, &v[0], &v[1]).is_none_or(|q| q.len() != 2))
            {
                return Err("invalid joint itinerary".into());
            }
            let delay = if matches!(m.mission, Mission::Landing { .. }) {
                u64::from(b.preparation)
            } else {
                0
            };
            let dest = m.mission.sector(b).unwrap();
            let path = b
                .route(c, &b.bases[&m.origin].sea, dest)
                .ok_or("missing sea path")?;
            let elapsed = tick.saturating_sub(m.launch) as usize;
            if m.launch != m.started + delay
                || self.diplomacy.is_none() && !war(c, m.started)
                || !(1..=4096).contains(hours)
                || (m.stage == Stage::Preparing && (m.route != path || m.remaining != *hours))
                || (m.stage == Stage::Outbound
                    && (elapsed == 0
                        || elapsed > path.len()
                        || m.route != path[elapsed..]
                        || m.zone.as_ref() != path.get(elapsed - 1)
                        || m.remaining != *hours))
                || (m.stage == Stage::Station
                    && (elapsed <= path.len()
                        || elapsed + m.remaining as usize != path.len() + *hours as usize))
                || (m.stage == Stage::Returning
                    && (m.route.is_empty()
                        || m.zone.is_none()
                        || m.route.last() != Some(&b.bases[m.return_base.as_ref().unwrap()].sea)))
                || (m.stage == Stage::Stranded && (!m.route.is_empty() || m.zone.is_none()))
            {
                return Err("invalid joint movement clock".into());
            }
            let mut burn = 0;
            for e in &m.group {
                let Some(f) = j.groups.get(&e.key) else {
                    return Err("unknown formation".into());
                };
                let p = &b.platforms[&f.model];
                let expected = if let Mission::Landing { target, .. } = &m.mission {
                    match p.class {
                        Class::Fighter => Mission::Superiority(b.sectors[dest].airspace.clone()),
                        Class::Support => Mission::Support(target.clone()),
                        Class::Transport => m.mission.clone(),
                        _ => Mission::Control(dest.to_owned()),
                    }
                } else {
                    m.mission.clone()
                };
                if p.class.air() {
                    let n = air_used.entry(&m.origin).or_insert(0u64);
                    *n += u64::from(e.launched);
                    let base = &b.bases[&m.origin];
                    if *n > u64::from(base.runway.min(base.ground_crew)) {
                        return Err("overbooked runway".into());
                    }
                }
                if !deployed.insert(&e.key)
                    || !units.contains(&e.key)
                    || m.owner != f.owner
                    || f.base != m.origin
                    || !m.mission.accepts(p.class)
                    || e.launched == 0
                    || e.launched > b.forces[&e.key].count
                    || e.held_back > f.count
                    || f.count - e.held_back > e.launched
                    || f.active > f.count - e.held_back
                    || e.duty != expected
                    || 2 * path.len() + *hours as usize > p.range as usize
                {
                    return Err("invalid joint detachment".into());
                }
                burn += u64::from(e.launched) * u64::from(p.fuel);
            }
            if burn != m.burn || m.fuel > burn * 4096 {
                return Err("invalid joint endurance".into());
            }
            fuel += u128::from(m.fuel);
            if let Some(u) = m.passenger {
                if !matches!(&m.mission,Mission::Landing{unit,..} if mission_unit(c,unit)==Some(u))
                {
                    return Err("invalid landing identity".into());
                }
                if m.stage != Stage::Preparing && !passengers.insert(u.0) {
                    return Err("duplicate embarked unit".into());
                }
            }
        }
        if fuel != u128::from(j.drawn)
            || self
                .army
                .as_ref()
                .unwrap()
                .at_sea()
                .collect::<BTreeSet<_>>()
                != passengers
        {
            return Err("fuel or passenger imbalance".into());
        }
        for (k, f) in &j.groups {
            if f.active > 0 && !deployed.contains(k) {
                return Err("unassigned sortie".into());
            }
        }
        let mut seen = BTreeSet::new();
        for x in &j.tracks {
            if !self.live(x.observer)
                || x.seen >= tick
                || x.expires != x.seen + 6
                || x.expires < tick
                || !seen.insert((x.observer.slot, &x.target))
                || j.groups
                    .get(&x.target)
                    .is_none_or(|f| f.owner == x.observer || f.active == 0)
                || !j.missions.values().any(|m| {
                    m.zone.as_ref() == Some(&x.zone) && m.group.iter().any(|e| e.key == x.target)
                })
            {
                return Err("invalid intelligence track".into());
            }
        }
        Ok(())
    }
}
