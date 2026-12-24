use super::*;

impl Diplomacy {
    // Check again at publication, signature and boundary. Never apply a valid
    // prefix of a proposal whose last object has changed hands.
    pub(super) fn valid_terms(&self, w: &State, c: &Validated, t: &Terms) -> bool {
        t.deadline > w.next_tick
            && t.parties.iter().all(|g| w.live(*g))
            && self.objects(w, c, t, w.next_tick + 1)
    }
    fn objects(&self, w: &State, c: &Validated, t: &Terms, start: u64) -> bool {
        use Clause::*;
        let member = |a, b| a != b && t.party(a) && t.party(b);
        let opposing = |a, b| self.current().is_some_and(|r| r.opposing(a, b)) && !t.peace();
        let pair = || {
            t.parties
                .iter()
                .all(|a| t.parties.iter().all(|b| !opposing(a.slot, b.slot)))
        };
        let mut areas = BTreeSet::new();
        let mut orders = BTreeSet::new();
        let mut settlement = false;
        if t.parties.len() < 2
            || t.parties.len() > w.governments.len()
            || t.parties
                .iter()
                .any(|g| g.slot as usize >= w.governments.len())
            || t.parties
                .iter()
                .map(|g| g.slot)
                .collect::<BTreeSet<_>>()
                .len()
                != t.parties.len()
            || t.clauses.is_empty()
            || t.clauses.len() > 64
            || t.until.is_some_and(|v| v <= start)
            || t.deadline > u64::from(c.scenario().days) * 24
        {
            return false;
        }
        for (i, x) in t.clauses.iter().enumerate() {
            if t.clauses[..i].contains(x) {
                return false;
            }
            let valid = match x {
                JointWorks => c.corridor().is_some_and(|r| {
                    let slots = [&r.source, &r.workshop]
                        .map(|k| c.geography().unwrap().land.binary_search(k).unwrap());
                    t.parties.len() == 2
                        && !self.grants().any(|clause| matches!(clause, JointWorks))
                        && pair()
                        && slots.iter().all(|&i| {
                            let g = w.regions[i].controller;
                            t.parties.contains(&g)
                                && w.governments[g.slot as usize].country
                                    == country(c, &c.scenario().regions[i].controller)
                        })
                }),
                NonAggression | Alliance | Neutrality => {
                    pair() && !(t.clauses.contains(&Neutrality) && t.clauses.contains(&Alliance))
                }
                Recognition {
                    recognizer,
                    subject,
                } => member(*recognizer, *subject),
                Guarantee {
                    protector: a,
                    protected: b,
                } => member(*a, *b) && !opposing(*a, *b),
                Passage {
                    host,
                    guest,
                    region,
                }
                | Base {
                    host,
                    guest,
                    region,
                } => {
                    member(*host, *guest)
                        && !opposing(*host, *guest)
                        && w.regions.get(region.0 as usize).is_some_and(|r| {
                            let controller = t
                                .clauses
                                .iter()
                                .find_map(|q| match q {
                                    Territory {
                                        region: k,
                                        controller,
                                        ..
                                    } if region == k => Some(*controller),
                                    _ => None,
                                })
                                .unwrap_or(r.controller.slot);
                            controller == *host
                                && (!matches!(x, Base { .. })
                                    || c.joint().is_some_and(|b| {
                                        b.bases.contains_key(
                                            &c.scenario().regions[region.0 as usize].id,
                                        )
                                    }))
                        })
                }
                Command { owner, ally, unit } => {
                    member(*owner, *ally)
                        && !opposing(*owner, *ally)
                        && w.admin
                            .owners
                            .get(unit.0 as usize)
                            .is_some_and(|g| g.is_some_and(|g| g.slot == *owner))
                }
                License { agreement } => c.technology().is_some_and(|b| {
                    b.agreements.iter().any(|a| {
                        a.id == *agreement
                            && member(country(c, &a.provider).0, country(c, &a.recipient).0)
                            && start < 24 * u64::from(a.until_day - 1)
                    })
                }),
                Embargo { contract } | Freight { contract, .. } => {
                    let Some(j) = w
                        .admin
                        .holdings
                        .iter()
                        .position(|h| h.contract == *contract)
                    else {
                        return false;
                    };
                    let h = &w.admin.holdings[j];
                    if !orders.insert(contract)
                        || !t.party(h.supplier.slot)
                        || !t.party(h.recipient.slot)
                        || !w.transport.as_ref().is_some_and(|f| f.negotiable(j))
                    {
                        return false;
                    }
                    match x {
                        Freight {
                            action: FreightAction::TransferSupplier(k),
                            ..
                        } => {
                            member(h.supplier.slot, *k)
                                && w.governments[*k as usize].country
                                    == w.governments[h.supplier.slot as usize].country
                        }
                        Freight {
                            action: FreightAction::TransferRecipient(k),
                            ..
                        } => {
                            member(h.recipient.slot, *k)
                                && w.governments[*k as usize].country
                                    == w.governments[h.recipient.slot as usize].country
                        }
                        Freight {
                            action: FreightAction::Confiscate,
                            ..
                        } => w.transport.as_ref().unwrap().seizable(c, w, j, t),
                        _ => true,
                    }
                }
                Peace { war, .. } | Ceasefire { war, .. } => {
                    if settlement {
                        return false;
                    }
                    settlement = true;
                    self.current().is_some_and(|r| {
                        r.id == *war
                            && r.members.iter().all(|m| t.party(m.government.slot))
                            && match x {
                                Peace { withdraw_hours, .. } => {
                                    withdraw_hours.is_none_or(|n| n > 0)
                                }
                                Ceasefire { areas, .. } => {
                                    r.surrendered.is_none()
                                        && t.until.is_some()
                                        && zones_valid(c, areas)
                                }
                                _ => false,
                            }
                    })
                }
                Territory {
                    region,
                    expected,
                    owner,
                    controller,
                } => {
                    let j = region.0 as usize;
                    t.peace()
                        && areas.insert(region.0)
                        && t.party(*expected)
                        && t.party(*controller)
                        && w.regions
                            .get(j)
                            .is_some_and(|r| r.controller.slot == *expected)
                        && t.parties
                            .iter()
                            .any(|g| w.governments[g.slot as usize].country == *owner)
                        && t.parties
                            .iter()
                            .any(|g| w.governments[g.slot as usize].country == self.owners[j])
                }
                Release { holder, owner, .. } => member(*holder, *owner),
                Payment {
                    payer,
                    payee,
                    total,
                    installment,
                    period,
                } => {
                    member(*payer, *payee)
                        && *total > 0
                        && *installment > 0
                        && *installment <= *total
                        && *period > 0
                        && w.accounts.is_some()
                }
            };
            if !valid {
                return false;
            }
        }
        // A partition must keep a seat of government. Never strand a pending side choice.
        if !areas.is_empty() {
            for g in &t.parties {
                if (g.slot as usize >= c.scenario().countries.len()
                    || w.admin.choices.iter().flatten().any(|x| x.slot == g.slot))
                    && !w.regions.iter().enumerate().any(|(i, r)| {
                        t.clauses
                            .iter()
                            .find_map(|x| match x {
                                Territory {
                                    region, controller, ..
                                } if region.0 as usize == i => Some(*controller),
                                _ => None,
                            })
                            .unwrap_or(r.controller.slot)
                            == g.slot
                    })
                {
                    return false;
                }
            }
        }
        true
    }
    fn enact(&mut self, w: &mut State, idx: usize) -> Result<()> {
        use Clause::*;
        let now = w.next_tick;
        let t = &mut self.treaties[idx];
        t.status = Status::Active;
        let mut grace = None;
        for (clause, x) in t.terms.clauses.iter().enumerate() {
            match x {
                Peace { withdraw_hours, .. } => {
                    let r = self.wars.last_mut().unwrap();
                    r.status = WarStatus::Peace;
                    r.peace = Some(t.revision);
                    grace = Some(withdraw_hours.unwrap_or(168));
                }
                Territory {
                    region,
                    owner,
                    controller,
                    ..
                } => {
                    let i = region.0 as usize;
                    self.owners[i] = *owner;
                    let previous = w.regions[i].controller;
                    if previous.slot != *controller {
                        let next = GovernmentId {
                            slot: *controller,
                            generation: w.governments[*controller as usize].generation,
                        };
                        w.army
                            .as_mut()
                            .unwrap()
                            .record_transfer(*region, previous, next, now + 1);
                        w.regions[i].controller = next;
                    }
                }
                Payment {
                    payer,
                    payee,
                    total,
                    ..
                } => self.debts.push(Debt {
                    revision: t.revision,
                    clause,
                    payer: *payer,
                    payee: *payee,
                    total: *total,
                    paid: 0,
                    due: now,
                    arrears: 0,
                }),
                Freight { contract, action } => {
                    let j = w
                        .admin
                        .holdings
                        .iter()
                        .position(|h| h.contract == *contract)
                        .unwrap();
                    let subject = |k: u32| GovernmentId {
                        slot: k,
                        generation: w.governments[k as usize].generation,
                    };
                    match action {
                        FreightAction::TransferSupplier(k) => {
                            w.admin.holdings[j].supplier = subject(*k)
                        }
                        FreightAction::TransferRecipient(k) => {
                            w.admin.holdings[j].recipient = subject(*k)
                        }
                        a => w.transport.as_mut().unwrap().settlement(
                            j,
                            match a {
                                FreightAction::Freeze => Ruling::Freeze,
                                FreightAction::Resume => Ruling::Resume,
                                _ => Ruling::Confiscate,
                            },
                        ),
                    }
                }
                _ => {}
            }
        }
        // Place returned batches only after all controller changes, independent of clause order.
        for clause in &t.terms.clauses {
            let Release {
                holder,
                owner,
                equipment,
            } = clause
            else {
                continue;
            };
            self.withdrawals
                .retain(|v| !(v.host == *holder && v.owner == *owner && v.detained));
            let depot = w.regions.iter().position(|r| r.controller.slot == *owner);
            let batches = w.army.as_mut().unwrap().release(
                &w.admin.owners,
                *holder,
                *owner,
                *equipment && (w.technology.is_none() || depot.is_some()),
            )?;
            for (model, n) in batches {
                w.technology.as_mut().unwrap().reclaim(&model, n)?;
                let q = w.regions[depot.unwrap()]
                    .industry
                    .other_stocks
                    .entry(model)
                    .or_default();
                *q = add(*q, n)?;
            }
        }
        if let Some(hours) = grace {
            let r = self.wars.last().unwrap();
            for (i, g) in w.admin.owners.iter().enumerate() {
                let Some(g) = g else { continue };
                let a = w.army.as_ref().unwrap();
                let host = w.regions[a.position(i).0 as usize].controller.slot;
                if r.opposing(g.slot, host) && a.on_land(i) {
                    self.withdrawals.retain(|v| v.unit.0 as usize != i);
                    self.withdrawals.push(Withdrawal {
                        unit: UnitId(i as u32),
                        owner: g.slot,
                        host,
                        deadline: now + u64::from(hours),
                        detained: false,
                    });
                }
            }
            for v in &mut self.treaties {
                if v.status == Status::Active
                    && v.terms
                        .clauses
                        .iter()
                        .any(|x| matches!(x,Ceasefire{war,..} if *war==r.id))
                {
                    v.close(Status::Completed, now, None)
                }
            }
        }
        Ok(())
    }
    fn collect(&mut self, w: &mut State) -> Result<()> {
        for d in &mut self.debts {
            if d.paid == d.total || d.due > w.next_tick {
                continue;
            }
            let Clause::Payment {
                installment,
                period,
                ..
            } = self.treaties[d.revision as usize - 1].terms.clauses[d.clause]
            else {
                return Err("missing payment terms".into());
            };
            let amount = d.arrears.saturating_add(installment).min(d.total - d.paid);
            let (a, b) = (d.payer as usize, d.payee as usize);
            let sent = w.admin.cash[a].min(amount);
            if sent > 0 {
                w.admin.cash[a] -= sent;
                w.admin.cash[b] = add(w.admin.cash[b], sent)?;
                let cash = &mut w.accounts.as_mut().unwrap().country_cash;
                let i = w.governments[a].country.0 as usize;
                let j = w.governments[b].country.0 as usize;
                cash[i] = cash[i]
                    .checked_sub(sent.into())
                    .ok_or("diplomatic payment overdraft")?;
                cash[j] += u128::from(sent);
                self.payments.push(Transfer {
                    revision: d.revision,
                    clause: d.clause,
                    tick: w.next_tick,
                    amount: sent,
                });
            }
            d.arrears = amount - sent;
            d.paid += sent;
            d.due += u64::from(period);
        }
        Ok(())
    }
    pub(super) fn boundary(&mut self, w: &mut State, c: &Validated) -> Result<()> {
        use Status::*;
        let now = w.next_tick;
        for t in &mut self.treaties {
            if matches!(t.status, Draft | Proposed) {
                if t.terms.deadline <= now {
                    t.close(Expired, now, None)
                } else if !t.terms.parties.iter().all(|g| w.live(*g)) {
                    t.close(Invalidated, now, None)
                }
            } else if t.status == Active && t.terms.until.is_some_and(|v| v <= now) {
                t.close(Terminated, now, None)
            }
        }
        for i in 0..self.treaties.len() {
            let t = &self.treaties[i];
            if t.status == Approved && t.effective == Some(now) {
                if !self.objects(w, c, &t.terms, now)
                    || self.suspended.contains(&t.revision)
                    || t.replaces
                        .is_some_and(|k| self.treaties[k as usize - 1].status != Active)
                {
                    self.treaties[i].close(Invalidated, now, None);
                } else {
                    if let Some(k) = t.replaces {
                        self.treaties[k as usize - 1].close(Terminated, now, None)
                    }
                    self.enact(w, i)?
                }
            }
        }
        self.refresh_war();
        for i in 0..self.decisions.len() {
            let d = &self.decisions[i];
            if d.applied.is_some() {
                continue;
            }
            let cmd = self.history[d.seat.0 as usize][&d.request].0.clone();
            let ok = self.execute(w, c, cmd.government, &cmd.order, now) == Decision::Applied;
            self.decisions[i].applied = Some(ok);
        }
        self.refresh_war();
        self.collect(w)?;
        self.withdrawals.retain_mut(|v| {
            let i = v.unit.0 as usize;
            let a = w.army.as_ref().unwrap();
            let Some(g) = w.admin.owners[i] else {
                return false;
            };
            if !a.on_land(i) || w.regions[a.position(i).0 as usize].controller.slot == g.slot {
                return false;
            }
            v.owner = g.slot;
            v.host = w.regions[a.position(i).0 as usize].controller.slot;
            v.detained |= now >= v.deadline;
            true
        });
        for t in &mut self.treaties {
            if t.status == Active
                && t.terms.clauses.iter().all(|x| {
                    matches!(
                        x,
                        Clause::Payment { .. }
                            | Clause::Territory { .. }
                            | Clause::Release { .. }
                            | Clause::Peace { .. }
                            | Clause::Freight { .. }
                    )
                })
                && !self
                    .debts
                    .iter()
                    .any(|d| d.revision == t.revision && d.paid < d.total)
                && (!t.terms.peace() || self.withdrawals.is_empty())
            {
                t.close(Completed, now, None);
            }
        }
        for r in &mut self.wars {
            if r.peace
                .is_some_and(|id| self.treaties[id as usize - 1].status == Completed)
            {
                r.status = WarStatus::Ended
            }
        }
        Ok(())
    }
    fn refresh_war(&mut self) {
        if let Some(r) = self.current().filter(|r| r.surrendered.is_none()) {
            let full = self.global_truce(r.id);
            self.wars.last_mut().unwrap().status = if full {
                WarStatus::Ceasefire
            } else {
                WarStatus::War
            };
        }
    }
}
