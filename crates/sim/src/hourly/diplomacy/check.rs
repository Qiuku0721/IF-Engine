use super::*;

impl State {
    pub(in crate::hourly) fn validate_diplomacy(&self, c: &Validated) -> Result<()> {
        let Some(d) = &self.diplomacy else {
            return if c.diplomacy().is_none() {
                Ok(())
            } else {
                Err("missing diplomacy".into())
            };
        };
        c.diplomacy().ok_or("unexpected diplomacy")?;
        let n = self.next_tick;
        let valid = |g: GovernmentId| {
            g.generation > 0
                && self
                    .governments
                    .get(g.slot as usize)
                    .is_some_and(|v| g.generation <= v.generation)
        };
        if d.history.len() != self.seats.len()
            || d.owners.len() != self.regions.len()
            || self.admin.owners.len() != c.extensions().units.len()
            || d.suspended
                .iter()
                .any(|&i| i == 0 || i > d.treaties.len() as u64)
        {
            return Err("invalid diplomatic dimensions".into());
        }
        for (i, h) in d.history.iter().enumerate() {
            let s = SeatId(i as u32);
            for (&id, (cmd, r)) in h {
                if id == 0
                    || cmd.request != id
                    || r.request != id
                    || r.tick >= n
                    || self.other_request(s, id)
                    || self.army_conflict(s, id)
                    || self.joint_conflict(s, id)
                    || self.tech_conflict(s, id)
                    || r.decision == Decision::Applied
                        && (!valid(cmd.government)
                            || self.governments[cmd.government.slot as usize].country.0 != s.0)
                {
                    return Err("invalid diplomatic receipt".into());
                }
            }
        }
        let mut requests = BTreeSet::new();
        for x in &d.decisions {
            if !requests.insert((x.seat.0, x.request))
                || x.effective > n
                || x.applied.is_none() != (x.effective == n)
                || d.history
                    .get(x.seat.0 as usize)
                    .and_then(|h| h.get(&x.request))
                    .is_none_or(|(cmd, r)| {
                        cmd.government != x.government
                            || r.decision != Decision::Applied
                            || r.tick + 1 != x.effective
                            || !matches!(
                                cmd.order,
                                DiplomaticOrder::Declare { .. }
                                    | DiplomaticOrder::Join { .. }
                                    | DiplomaticOrder::Surrender { .. }
                                    | DiplomaticOrder::Exit { .. }
                            )
                    })
            {
                return Err("invalid diplomatic decision".into());
            }
        }
        let mut owners: Vec<_> = c
            .scenario()
            .regions
            .iter()
            .map(|r| country(c, &r.owner))
            .collect();
        let mut enacted = vec![];
        let mut obligations = BTreeSet::new();
        for (i, t) in d.treaties.iter().enumerate() {
            use Status::*;
            let mut signed = BTreeSet::new();
            let terms = &t.terms;
            if t.revision != i as u64 + 1
                || t.id == 0
                || t.id > t.revision
                || t.replaces.is_some_and(|k| k == 0 || k >= t.revision)
                || t.digest != t.digest()
                || t.created >= n
                || !terms.parties.contains(&t.author)
                || terms.parties.len() < 2
                || terms.parties.iter().any(|g| !valid(*g))
                || terms
                    .parties
                    .iter()
                    .map(|g| g.slot)
                    .collect::<BTreeSet<_>>()
                    .len()
                    != terms.parties.len()
                || terms.clauses.is_empty()
                || t.created >= terms.deadline
                || t.ended.is_some() == matches!(t.status, Draft | Proposed | Approved | Active)
                || t.ended.is_some_and(|e| e >= n || e < t.created)
                || t.responsible.is_some_and(|k| !t.party(k))
                || !d.history.iter().flat_map(|h| h.values()).any(|(cmd, r)| {
                    r.decision == Decision::Applied
                        && cmd.government == t.author
                        && r.tick == t.created
                        && match &cmd.order {
                            DiplomaticOrder::Draft(v) => {
                                v == terms && t.id == t.revision && t.replaces.is_none()
                            }
                            DiplomaticOrder::Revise {
                                revision,
                                terms: v,
                                digest,
                            } => {
                                v == terms
                                    && *revision < t.revision
                                    && d.treaties.iter().any(|p| {
                                        p.revision == *revision
                                            && p.id == t.id
                                            && p.digest == *digest
                                            && if p.enacted() {
                                                t.replaces == Some(p.revision)
                                            } else {
                                                p.status == Superseded && t.replaces == p.replaces
                                            }
                                    })
                            }
                            _ => false,
                        }
                })
            {
                return Err("invalid treaty history".into());
            }
            for s in &t.signatures {
                if !signed.insert(s.government.slot)
                    || !terms.parties.contains(&s.government)
                    || s.digest != t.digest
                    || s.tick < t.created
                    || s.tick >= terms.deadline
                    || d.history
                        .get(s.seat.0 as usize)
                        .and_then(|h| h.get(&s.request))
                        .is_none_or(|(cmd, r)| {
                            cmd.government != s.government
                                || r.decision != Decision::Applied
                                || r.tick != s.tick
                                || match &cmd.order {
                                    DiplomaticOrder::Approve { revision, digest }
                                    | DiplomaticOrder::Propose { revision, digest } => {
                                        *revision != t.revision || *digest != t.digest
                                    }
                                    DiplomaticOrder::Revise { terms: v, .. } => {
                                        v != terms
                                            || s.government != t.author
                                            || s.tick != t.created
                                    }
                                    _ => true,
                                }
                        })
                {
                    return Err("invalid treaty signature".into());
                }
            }
            let full = signed.len() == terms.parties.len();
            if full != t.effective.is_some()
                || t.effective.is_some_and(|at| {
                    at > n || t.signatures.last().is_none_or(|s| at != s.tick + 1)
                })
                || matches!(
                    t.status,
                    Approved | Active | Terminated | Completed | Breached
                ) && !full
                || t.status == Approved && t.effective != Some(n)
                || t.enacted() && t.effective.unwrap() >= n
                || t.status == Active && terms.until.is_some_and(|v| v < n)
                || t.status == Draft && !signed.is_empty()
                || t.status == Proposed && (full || signed.is_empty())
            {
                return Err("invalid treaty lifecycle".into());
            }
            if t.enacted() {
                enacted.push(t)
            }
        }
        enacted.sort_by_key(|t| (t.effective, t.revision));
        for t in enacted {
            for (j, x) in t.terms.clauses.iter().enumerate() {
                match x {
                    Clause::Territory { region, owner, .. } => {
                        *owners
                            .get_mut(region.0 as usize)
                            .ok_or("invalid territory")? = *owner
                    }
                    Clause::Payment { .. } => {
                        obligations.insert((t.revision, j));
                    }
                    _ => {}
                }
            }
        }
        if owners != d.owners {
            return Err("unratified title transfer".into());
        }
        d.check_war_orders(c)?;
        for (i, r) in d.wars.iter().enumerate() {
            let mut slots = BTreeSet::new();
            if r.id != i as u64 + 1
                || r.members.len() < 2
                || r.members[0].side != 0
                || r.members[1].side != 1
                || !zones_valid(c, &r.areas)
                || r.members.iter().any(|m| {
                    !valid(m.government)
                        || !slots.insert(m.government.slot)
                        || m.side > 1
                        || !goal_valid(&m.goal)
                        || (m.joined >= n && m.joined != 0)
                })
                || r.surrendered.is_some_and(|k| r.side(k).is_none())
                || r.peace.is_some() != matches!(r.status, WarStatus::Peace | WarStatus::Ended)
                || r.peace.is_none()
                    && (i + 1 != d.wars.len()
                        || r.surrendered.is_some() != (r.status == WarStatus::Surrender))
                || r.peace.is_some_and(|id| {
                    !d.treaties.iter().any(|t| {
                        t.revision == id
                            && t.enacted()
                            && t.terms
                                .clauses
                                .iter()
                                .any(|x| matches!(x,Clause::Peace{war,..} if *war==r.id))
                    })
                })
            {
                return Err("invalid war parties or status".into());
            }
            if r.peace.is_none()
                && r.surrendered.is_none()
                && (r.status == WarStatus::Ceasefire) != d.global_truce(r.id)
            {
                return Err("unratified ceasefire".into());
            }
        }
        let mut seen = BTreeSet::new();
        for v in &d.withdrawals {
            if !seen.insert(v.unit.0)
                || v.unit.0 as usize >= self.admin.owners.len()
                || v.owner as usize >= self.governments.len()
                || v.host as usize >= self.governments.len()
                || v.owner == v.host
                || v.detained != (v.deadline < n)
            {
                return Err("invalid withdrawal".into());
            }
        }
        let mut paid = BTreeMap::new();
        let mut dates = BTreeSet::new();
        for x in &d.payments {
            if x.amount == 0 || x.tick >= n || !dates.insert((x.revision, x.clause, x.tick)) {
                return Err("invalid installment".into());
            }
            *paid.entry((x.revision, x.clause)).or_insert(0u128) += u128::from(x.amount);
        }
        for b in &d.debts {
            let key = (b.revision, b.clause);
            if !obligations.remove(&key) {
                return Err("missing obligation".into());
            }
            let t = &d.treaties[b.revision as usize - 1];
            let Clause::Payment {
                payer,
                payee,
                total,
                period,
                installment,
            } = t.terms.clauses[b.clause]
            else {
                unreachable!()
            };
            let start = t.effective.unwrap();
            let interval = u64::from(period);
            if interval == 0
                || installment == 0
                || installment > total
                || b.due > n.saturating_add(interval)
                || u128::from(b.paid) + u128::from(b.arrears)
                    != (u128::from(installment)
                        * u128::from(b.due.saturating_sub(start) / interval))
                    .min(u128::from(total))
                || d.payments
                    .iter()
                    .filter(|x| (x.revision, x.clause) == key)
                    .any(|x| {
                        x.tick < start
                            || x.tick >= b.due
                            || !(x.tick - start).is_multiple_of(interval)
                    })
                || total == 0
                || (b.payer, b.payee, b.total) != (payer, payee, total)
                || b.paid > b.total
                || b.arrears > b.total - b.paid
                || b.paid < b.total && b.due < n
                || b.due <= t.effective.unwrap()
                || !(b.due - t.effective.unwrap()).is_multiple_of(u64::from(period))
                || paid.remove(&key).unwrap_or(0) != u128::from(b.paid)
            {
                return Err("unbalanced peace payment".into());
            }
        }
        if !paid.is_empty() || !obligations.is_empty() {
            return Err("unmatched diplomatic ledger".into());
        }
        Ok(())
    }
}
impl Diplomacy {
    // Derive the historical roster independently. A forged extra belligerent
    // must not be able to authorize future combat merely by naming a live slot.
    fn check_war_orders(&self, c: &Validated) -> Result<()> {
        use DiplomaticOrder::*;
        let mut wars = Self::opening(c);
        for x in self.decisions.iter().filter(|x| x.applied == Some(true)) {
            let cmd = &self.history[x.seat.0 as usize][&x.request].0;
            match &cmd.order {
                Declare {
                    target,
                    goal,
                    areas,
                    ..
                } => {
                    wars.push(Self::war(
                        wars.len() as u64 + 1,
                        x.government,
                        *target,
                        goal.clone(),
                        areas.clone(),
                        x.effective,
                    ));
                }
                Join {
                    war, ally, goal, ..
                } => {
                    let r = wars
                        .last_mut()
                        .filter(|r| r.id == *war)
                        .ok_or("join without war")?;
                    let side = r.side(ally.slot).ok_or("missing ally")? as u8;
                    r.members.push(Belligerent {
                        government: x.government,
                        side,
                        goal: goal.clone(),
                        joined: x.effective,
                    });
                }
                Surrender { war } => {
                    wars.last_mut()
                        .filter(|r| r.id == *war)
                        .ok_or("surrender without war")?
                        .surrendered = Some(x.government.slot);
                }
                Exit { revision, .. } => {
                    if !self.treaties.iter().any(|t| {
                        t.revision == *revision
                            && t.responsible == Some(x.government.slot)
                            && t.ended == Some(x.effective)
                    }) {
                        return Err("unrecorded withdrawal from treaty".into());
                    }
                }
                _ => return Err("invalid war decision".into()),
            }
        }
        if wars.len() != self.wars.len()
            || wars.iter().zip(&self.wars).any(|(a, b)| {
                a.members != b.members || a.areas != b.areas || a.surrendered != b.surrendered
            })
        {
            return Err("war history disagrees with authorizations".into());
        }
        Ok(())
    }
}
