//! Validate controller authority, grant timing, scope and cross-module receipts.
use super::*;
use std::collections::BTreeSet;

impl State {
    pub(super) fn action_valid(&self, i: usize, a: &Action, g: GovernmentId) -> bool {
        let key = &a.receipt.request;
        match a.domain {
            Domain::Budget => self
                .accounts
                .as_ref()
                .and_then(|v| v.policies[i].get(key))
                .is_some_and(|(c, r)| c.government == g && *r == a.receipt),
            Domain::Region(region) => self.seats[i]
                .history
                .get(key)
                .is_some_and(|(c, r)| c.region == region && c.government == g && *r == a.receipt),
            Domain::Research => self
                .technology
                .as_ref()
                .and_then(|v| v.history[i].get(key))
                .is_some_and(|(c, r)| {
                    matches!(c.order, TechOrder::Plan(_)) && c.government == g && *r == a.receipt
                }),
            Domain::Task => {
                self.army
                    .as_ref()
                    .and_then(|v| v.history[i].get(key))
                    .is_some_and(|(c, r)| c.government == g && *r == a.receipt)
                    || self
                        .joint
                        .as_ref()
                        .and_then(|v| v.history[i].get(key))
                        .is_some_and(|(c, r)| c.government == g && *r == a.receipt)
            }
        }
    }
    pub(in crate::hourly) fn validate_controllers(&self, c: &Validated) -> Result<()> {
        let Some(list) = &self.controllers else {
            return Ok(());
        };
        if list.len() != self.seats.len() || list.iter().all(|d| d.history.is_empty()) {
            return Err("invalid controller dimensions".into());
        }
        for (i, d) in list.iter().enumerate() {
            let s = SeatId(i as u32);
            let g = self.seats[i].government;
            let mut applied = BTreeSet::new();
            for (&id, (cmd, r)) in &d.history {
                if id == 0
                    || cmd.request != id
                    || r.request != id
                    || r.tick >= self.next_tick
                    || self.control_collision(s, id)
                    || !matches!(
                        r.decision,
                        Decision::Applied
                            | Decision::TooLate
                            | Decision::StaleGovernment
                            | Decision::Unauthorized
                            | Decision::InvalidOrder
                    )
                    || (r.decision == Decision::Applied
                        && (!cmd.order.valid(c, r.tick + 1) || !applied.insert(r.tick)))
                {
                    return Err("invalid controller history".into());
                }
            }
            for (id, pending) in d
                .active
                .map(|x| (x, false))
                .into_iter()
                .chain(d.pending.map(|x| (x, true)))
            {
                let (cmd, r) = d.history.get(&id).ok_or("missing mandate")?;
                if cmd.government != g
                    || !self.admin.choices[i].is_empty()
                    || r.decision != Decision::Applied
                    || (r.tick + 1 == self.next_tick) != pending
                    || applied.range(r.tick + 1..).any(|&t| t + 1 < self.next_tick)
                    || (!pending
                        && cmd
                            .order
                            .mandate()
                            .is_none_or(|m| m.until.is_some_and(|t| t < self.next_tick)))
                {
                    return Err("invalid authority for mandate".into());
                }
            }
            if applied.contains(&self.next_tick.saturating_sub(1)) != d.pending.is_some()
                || d.recent.len() > 32
                || d.recent
                    .windows(2)
                    .any(|a| a[0].receipt.request >= a[1].receipt.request)
                || d.recent
                    .iter()
                    .any(|a| a.receipt.tick >= self.next_tick || !self.action_valid(i, a, g))
                || d.manual.iter().enumerate().any(|(j, k)| {
                    d.manual[..j].contains(k)
                        || matches!(k,Domain::Region(r) if r.0 as usize>=self.regions.len())
                })
            {
                return Err("invalid control log".into());
            }
            let Some(cmd) = d.next() else {
                if d.plan.is_some() {
                    return Err("plan without mandate".into());
                }
                continue;
            };
            let m = cmd.order.mandate().unwrap();
            let Some(p) = &d.plan else {
                return Err("missing delegated plan".into());
            };
            let invalid = |r: RegionId| r.0 as usize >= self.regions.len();
            if p.tick <= d.history[&cmd.request].1.tick
                || (d.pending.is_some() && p.tick != self.next_tick)
                || p.tick > self.next_tick
                || self.next_tick - p.tick > 24
                || p.goal
                    .as_ref()
                    .is_some_and(|a| invalid(a.region) || a.score == 0)
                || p.weekly
                    .as_ref()
                    .is_some_and(|w| w.tick > p.tick || w.construction.is_some_and(invalid))
                || matches!(cmd.order, ControlOrder::National(_)) != p.weekly.is_some()
                || p.production_gap.is_some() != m.production_target.is_some()
                || p.production_gap
                    .zip(m.production_target.as_ref())
                    .is_some_and(|(gap, (_, n))| gap > *n)
                || p.budget
                    .zip(p.research.as_ref())
                    .is_some_and(|(budget, research)| {
                        budget.production_limit > p.free.saturating_sub(u64::from(research.budget))
                    })
                || p.budget.is_some_and(|b| {
                    m.production_limit
                        .is_none_or(|cap| b.production_limit > cap.min(p.free))
                })
                || p.research.as_ref().is_some_and(|v| {
                    !v.valid()
                        || m.research_limit.is_none_or(|n| v.budget > n)
                        || u64::from(v.budget) > p.free
                })
                || p.repairs.iter().any(|&(r, n)| {
                    invalid(r)
                        || m.stock_target.is_none()
                        || n > m.repair_max_bp
                        || c.extensions()
                            .campaign
                            .as_ref()
                            .and_then(|book| book.opponents.get(&c.scenario().countries[i]))
                            .and_then(|profile| {
                                profile.sites.get(&c.scenario().regions[r.0 as usize].id)
                            })
                            .is_some_and(|site| n > site.repair_max_bp)
                })
                || !p
                    .repairs
                    .iter()
                    .map(|(region, _)| region.0)
                    .is_sorted_by(|a, b| a < b)
            {
                return Err("invalid or out-of-scope plan".into());
            }
        }
        Ok(())
    }
}
