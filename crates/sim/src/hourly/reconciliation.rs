//! Bridge the gap between the previous commit and the next industrial opening.
//! Inside settlement each site checks its flows. Dispatch and resupply have
//! separate checks because they happen after those pools have been closed.
use super::*;

impl State {
    fn funds(&self) -> u128 {
        self.admin.cash.iter().map(|&n| u128::from(n)).sum::<u128>()
            + self
                .admin
                .holdings
                .iter()
                .map(|h| u128::from(h.escrow))
                .sum::<u128>()
    }
    fn material(&self, c: &Validated) -> Result<BTreeMap<String, u128>> {
        let e = c.extensions().economy.as_ref().unwrap();
        let mut totals = BTreeMap::new();
        for key in e.load.keys() {
            // Model accounting also includes issued kits, training and refits.
            if c.technology().is_some_and(|b| b.models.contains_key(key)) {
                continue;
            }
            let stock = self
                .regions
                .iter()
                .map(|r| u128::from(r.industry.quantity(e, key)))
                .sum::<u128>();
            totals.insert(key.clone(), stock * 100);
        }
        for (i, contract) in c.scenario().contracts.iter().enumerate() {
            if let Some(n) = totals.get_mut(&contract.resource) {
                let lost = self.transport.as_ref().map_or(0, |t| t.lost(i));
                *n += (u128::from(self.admin.holdings[i].in_transit) + u128::from(lost)) * 100;
            }
        }
        if let Some(j) = &self.joint {
            let fuel = &c.extensions().freight.as_ref().unwrap().fuel;
            *totals.get_mut(fuel).ok_or("missing fuel balance")? += u128::from(j.net_fuel()?) * 100;
        }
        if let Some(w) = &self.works {
            for (k, q) in w.held(c)? {
                if let Some(n) = totals.get_mut(&k) {
                    *n += q;
                }
            }
        }
        Ok(totals)
    }
    pub(super) fn check_transfers(&self, next: &Self, c: &Validated) -> Result<()> {
        if self.accounts.is_none() {
            return Ok(());
        }
        // Reconcile transfers even when events can change the opening pools.
        let mut funds = self.funds();
        let mut material = if self.army.is_some() {
            self.material(c)?
        } else {
            BTreeMap::new()
        };
        if let Some(rules) = &next.rules {
            for effect in rules.effects_since(self.next_tick) {
                match effect {
                    game_content::RuleEffect::Cash { delta, .. } => {
                        funds = funds
                            .checked_add_signed(i128::from(*delta))
                            .ok_or("event cash imbalance")?;
                    }
                    game_content::RuleEffect::Resource {
                        resource, delta, ..
                    } => {
                        if let Some(total) = material.get_mut(resource) {
                            *total = total
                                .checked_add_signed(100 * i128::from(*delta))
                                .ok_or("event material imbalance")?;
                        }
                    }
                    _ => {}
                }
            }
        }
        if funds != next.funds() {
            return Err(format!(
                "cash and escrow imbalance at hour {}",
                self.next_tick
            ));
        }
        if self.army.is_some() {
            let closing = next.material(c)?;
            for (k, n) in material {
                if n != closing[&k] {
                    return Err(format!(
                        "transfer imbalance at hour {} for {k}: {n} != {} centi",
                        self.next_tick, closing[&k]
                    ));
                }
            }
        }
        Ok(())
    }
}
