//! View projection, daily resource priorities and weekly advice.
use super::*;
use game_content::technology::Field;
use rayon::prelude::*;
use std::collections::BTreeSet;

// Only own sites and obligations survive projection. Static demand and contract
// terms are looked up by keys from that seat, never by scanning other players.
struct SiteInput {
    local: Option<game_content::campaign::SitePolicy>,
    id: RegionId,
    stock: u64,
    need: u64,
    delivery: u64,
    damage: u64,
    repair: u16,
    shortage: bool,
}
struct Briefing {
    seat: SeatId,
    tick: u64,
    mandate: Mandate,
    national: bool,
    previous: Option<Plan>,
    sites: Vec<SiteInput>,
    cash: u64,
    production_gap: Option<u64>,
    domestic: u64,
    obligations: u64,
    crisis: bool,
    advice: Option<Advice>,
    fields: BTreeSet<Field>,
    policy: Option<Policy>,
    research: Option<ResearchPlan>,
}

impl Engine {
    fn briefing(&self, seat: SeatId) -> Result<Briefing> {
        let v = self.project(seat, true)?;
        let desk = &self.state.controllers.as_ref().unwrap()[seat.0 as usize];
        let cmd = desk.next().unwrap();
        let mandate = cmd.order.mandate().unwrap().clone();
        let tick = v.next_tick;
        let s = self.content.scenario();
        let x = self.content.extensions();
        let mut deliveries = BTreeMap::<(&str, &str), u64>::new();
        let mut obligations = 0u64;
        for o in v
            .orders
            .iter()
            .filter(|o| !o.complete && !o.cancelled && !o.frozen)
        {
            let remaining = o.requested.saturating_sub(o.sent);
            if o.recipient == v.government
                && let Some(net) = &x.freight
            {
                let price = net.terms[&o.id].unit_price;
                obligations = obligations.saturating_add(remaining.saturating_mul(price));
            }
            if o.owner == v.government
                && let Some(contract) = s.contracts.iter().find(|k| k.id == o.id)
            {
                let qty = deliveries.entry((&contract.from, &o.resource)).or_default();
                *qty = qty.saturating_add(remaining);
            }
        }
        if let Some(e) = &x.economy {
            for p in &e.payments {
                if u64::from(p.day) == tick / 24 + 1
                    && country(&self.content, &p.payer).0 == v.government.slot
                {
                    obligations = obligations.saturating_add(p.amount);
                }
            }
        }
        let diplomacy = self.diplomacy_view(seat)?;
        let mut crisis = !v.authority.warnings.is_empty();
        let mut advice = None;
        if let Some(d) = &diplomacy {
            for debt in d
                .debts
                .iter()
                .filter(|z| z.payer == v.government.slot && z.due < tick + 24)
            {
                obligations = obligations.saturating_add(debt.total.saturating_sub(debt.paid));
            }
            let enemy = d.relations.iter().find(|r| {
                r.opposed
                    && d.wars
                        .last()
                        .is_some_and(|w| w.status == diplomacy::WarStatus::War)
            });
            crisis |= enemy.is_some();
            advice = proposal(d)
                .map(Advice::Review)
                .or_else(|| enemy.map(|r| Advice::SeekCeasefire(r.government)))
                .or_else(|| {
                    d.relations
                        .iter()
                        .find(|r| r.breaches == 0)
                        .map(|r| Advice::DiscussTrade(r.government))
                });
        }
        let mut domestic = 0u64;
        if let Some(f) = &v.fiscal {
            domestic = f
                .service
                .saturating_add(f.upkeep)
                .saturating_add(f.arrears[0])
                .saturating_add(f.arrears[1]);
            obligations = obligations.saturating_add(f.unpaid);
            crisis |= f.unpaid > 0 || f.arrears != [0, 0];
        }
        let mut production_gap = mandate.production_target.as_ref().map(|(_, count)| *count);
        let mut sites = vec![];
        for r in &v.regions {
            let Some(industry) = &r.industry else {
                continue;
            };
            let mut needs = BTreeMap::new();
            // Validated scenarios are sorted by (region, resource).
            let first = s.cells.partition_point(|cell| cell.region < r.name);
            for cell in s.cells[first..].iter().take_while(|k| k.region == r.name) {
                needs.insert(cell.resource.as_str(), cell.daily_need);
            }
            if let Some(pop) = &r.population {
                for (k, n) in &pop.needs {
                    needs.insert(k, n.demand);
                }
            }
            let stock = |k: &str| {
                if k == v.primary {
                    industry.stock
                } else {
                    industry.other_stocks.get(k).copied().unwrap_or(0)
                }
            };
            if let Some((resource, _)) = &mandate.production_target {
                production_gap = production_gap.map(|n| n.saturating_sub(stock(resource)));
            }
            let need = needs.get(v.primary.as_str()).copied().unwrap_or(0);
            let mut shortage = needs.iter().any(|(k, &n)| stock(k) < n);
            let mut delivery = 0u64;
            for (&(region, resource), &amount) in &deliveries {
                if region == r.name {
                    delivery = delivery.saturating_add(amount);
                    shortage |= stock(resource)
                        < amount.saturating_add(needs.get(resource).copied().unwrap_or(0));
                }
            }
            shortage |= r
                .daily
                .as_ref()
                .is_some_and(|d| d.flows.values().any(|f| f.unmet > 0));
            crisis |= shortage;
            let local = x
                .campaign
                .as_ref()
                .and_then(|b| b.opponents.get(&s.countries[seat.0 as usize]))
                .and_then(|p| p.sites.get(&r.name))
                .cloned();
            sites.push(SiteInput {
                local,
                id: r.id,
                stock: industry.stock,
                need,
                delivery,
                damage: r
                    .facility
                    .as_ref()
                    .map_or(0, |f| f.machines.saturating_sub(f.available)),
                repair: industry.repair_bp,
                shortage,
            });
        }
        let mut fields = BTreeSet::new();
        let mut research = None;
        if mandate.research_limit.is_some()
            && let Some(t) = self.technology_view(seat)?
        {
            research = t.program.plan;
            for p in t.candidates {
                if p.remaining > 0
                    && matches!(
                        p.blocked.as_deref(),
                        None | Some("not scheduled" | "budget paused")
                    )
                    && t.program
                        .queue
                        .as_ref()
                        .is_none_or(|q| q.contains(&p.project))
                {
                    fields.insert(p.field);
                }
            }
        }
        Ok(Briefing {
            seat,
            tick,
            mandate,
            national: matches!(cmd.order, ControlOrder::National(_)),
            previous: desk.plan.clone(),
            sites,
            cash: v.authority.available,
            production_gap,
            domestic,
            obligations,
            crisis,
            advice,
            fields,
            policy: v.policy,
            research,
        })
    }

    pub(in crate::hourly) fn plan_seats(
        &mut self,
        seats: Vec<SeatId>,
        execution: Execution,
    ) -> Result<()> {
        // Forecast the upcoming research day using the already settled state.
        self.state.next_tick += 1;
        let inputs = seats
            .into_iter()
            .map(|s| self.briefing(s))
            .collect::<Result<Vec<_>>>();
        self.state.next_tick -= 1;
        let inputs = inputs?;
        let plans: Vec<_> = match execution {
            Execution::Serial => inputs.into_iter().map(Briefing::decide).collect(),
            Execution::Parallel => inputs.into_par_iter().map(Briefing::decide).collect(),
        };
        let desks = self.state.controllers.as_mut().unwrap();
        for (seat, plan) in plans {
            desks[seat.0 as usize].plan = Some(plan);
        }
        Ok(())
    }
}

fn select_goal(goals: &[Goal], old: Option<&Goal>, emergency: bool) -> (Option<Goal>, bool) {
    let best = goals
        .iter()
        .max_by_key(|g| (g.score, std::cmp::Reverse(g.region.0)));
    if !emergency
        && let Some(last) = old
        && let Some(current) = goals.iter().find(|g| g.region == last.region)
        && let Some(best) = best
        && (current.region == best.region
            || u128::from(best.score) * 10 < u128::from(current.score) * 11)
    {
        return (Some(current.clone()), true);
    }
    (best.cloned(), false)
}
impl Briefing {
    fn decide(self) -> (SeatId, Plan) {
        let m = self.mandate;
        let free = self
            .cash
            .saturating_sub(m.reserve)
            .saturating_sub(self.obligations)
            .saturating_sub(self.domestic);
        let target = m.stock_target.unwrap_or(0);
        let goals = self
            .sites
            .iter()
            .map(|s| {
                let gap = s
                    .local
                    .as_ref()
                    .map_or(target, |p| p.stock_target)
                    .max(s.need)
                    .saturating_sub(s.stock);
                let score = 1u64
                    .saturating_add(gap)
                    .saturating_add(s.delivery)
                    .saturating_add(s.damage)
                    .saturating_add(if s.shortage { 10000 } else { 0 });
                Goal {
                    region: s.id,
                    score,
                }
            })
            .collect::<Vec<_>>();
        let old = self.previous.as_ref();
        let (goal, retained) = select_goal(
            &goals,
            old.and_then(|p| p.goal.as_ref()),
            self.crisis && old.is_none_or(|p| !p.crisis),
        );
        let scarce = self.sites.iter().any(|s| s.shortage || s.delivery > 0);
        let mut repairs = vec![];
        if m.stock_target.is_some() {
            for site in &self.sites {
                let target = site.local.as_ref().map_or(target, |p| p.stock_target);
                let value =
                    if site.shortage || site.delivery > 0 || site.stock < target.max(site.need) {
                        0
                    } else if let Some(p) = &site.local {
                        p.repair_max_bp
                    } else if goal.as_ref().is_some_and(|g| g.region == site.id) {
                        m.repair_max_bp
                    } else {
                        m.repair_max_bp / 2
                    };
                if site.repair != value {
                    repairs.push((site.id, value));
                }
            }
        }
        let mut research = None;
        let mut allocation = 0;
        if let Some(cap) = m.research_limit {
            let preferred = if scarce {
                Field::Logistics
            } else if self.crisis {
                Field::Land
            } else {
                Field::Industry
            };
            let field = if self.fields.contains(&preferred) {
                Some(preferred)
            } else {
                self.fields.first().copied()
            };
            let mut shares = [0; 6];
            shares[field.unwrap_or(preferred).index()] = 10000;
            allocation = if field.is_some() {
                free.min(u64::from(cap))
            } else {
                0
            };
            let plan = ResearchPlan {
                shares,
                budget: allocation as u32,
                ahead_days: 0,
                fallback: None,
            };
            if self.research.as_ref() != Some(&plan) {
                research = Some(plan)
            }
        }
        let budget = m
            .production_limit
            .map(|cap| Policy {
                production_limit: if self.production_gap == Some(0) && !scarce {
                    0
                } else {
                    cap.min(free.saturating_sub(allocation))
                },
                research_first: !scarce && allocation > 0,
            })
            .filter(|p| Some(*p) != self.policy);
        let mut weekly = old.and_then(|p| p.weekly.clone());
        if self.national && (weekly.is_none() || self.tick.is_multiple_of(168)) {
            weekly = Some(Weekly {
                tick: self.tick,
                diplomacy: self.advice,
                construction: self
                    .sites
                    .iter()
                    .filter(|s| s.damage > 0)
                    .max_by_key(|s| (s.damage, std::cmp::Reverse(s.id.0)))
                    .map(|s| s.id)
                    .or_else(|| goal.as_ref().map(|g| g.region)),
            });
        }
        (
            self.seat,
            Plan {
                tick: self.tick,
                goal,
                retained,
                crisis: self.crisis,
                obligations: self.obligations,
                domestic: self.domestic,
                production_gap: self.production_gap,
                free,
                budget,
                repairs,
                research,
                weekly,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn goal_requires_ten_percent_or_a_crisis_unless_lost() {
        let old = Goal {
            region: RegionId(1),
            score: 100,
        };
        let challenger = Goal {
            region: RegionId(2),
            score: 109,
        };
        let goals = [old.clone(), challenger.clone()];
        assert_eq!(
            select_goal(&goals, Some(&old), false),
            (Some(old.clone()), true)
        );
        assert_eq!(
            select_goal(&goals, Some(&old), true).0,
            Some(challenger.clone())
        );
        assert_eq!(
            select_goal(&goals[1..], Some(&old), false).0,
            Some(challenger.clone())
        );
        let improved = Goal {
            score: 110,
            ..challenger
        };
        assert_eq!(
            select_goal(&[old.clone(), improved.clone()], Some(&old), false),
            (Some(improved), false)
        );
    }
}
