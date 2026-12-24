//! A pre-signed shipment reserves one lane departure on the last feasible day.
//! Deliveries settle before departures. Control loss never credits a new occupier.
use super::*;
use game_content::campaign::{Campaign, Pledge};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Balance {
    pub sent: u64,
    pub received: u64,
    pub returned: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Conditional,
    Scheduled,
    InTransit,
    Fulfilled,
    Breached,
    Cancelled,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statement {
    pub terms: Pledge,
    pub dispatch_day: u32,
    pub balance: Balance,
    pub outcome: Outcome,
}
fn index(c: &Validated, key: &str) -> usize {
    c.scenario()
        .regions
        .binary_search_by(|r| r.id.as_str().cmp(key))
        .unwrap()
}
impl State {
    fn held_by(&self, c: &Validated, i: usize, key: &str) -> bool {
        self.governments[self.regions[i].controller.slot as usize].country == country(c, key)
    }
    fn prerequisite(&self, b: &Campaign, p: &Pledge) -> Option<bool> {
        let Some(id) = &p.requires else {
            return Some(true);
        };
        let j = b.pledges.iter().position(|x| &x.id == id).unwrap();
        let prev = &b.pledges[j];
        (self.next_tick / 24 >= u64::from(prev.due_day))
            .then(|| self.pledges[j].received == prev.quantity)
    }
    pub(super) fn settle_pledges(&mut self, c: &Validated) -> Result<()> {
        let Some(b) = &c.extensions().campaign else {
            return Ok(());
        };
        let day = (self.next_tick / 24) as u32;
        for (i, p) in b
            .pledges
            .iter()
            .enumerate()
            .filter(|(_, p)| p.due_day == day)
        {
            let amount = self.pledges[i].sent;
            let destination = index(c, &p.to);
            if self.held_by(c, destination, &p.recipient) {
                let r = &mut self.regions[destination].industry;
                r.stock = add(r.stock, amount)?;
                self.pledges[i].received = amount;
            } else {
                let source = index(c, &p.from);
                if self.held_by(c, source, &p.supplier) {
                    let r = &mut self.regions[source].industry;
                    r.stock = add(r.stock, amount)?;
                    self.pledges[i].returned = amount;
                }
                // If both sites changed hands the undelivered cargo is lost.
            }
        }
        for (i, p) in b
            .pledges
            .iter()
            .enumerate()
            .filter(|(_, p)| p.dispatch_day(c.scenario()) == day)
        {
            let source = index(c, &p.from);
            if self.prerequisite(b, p) == Some(true) && self.held_by(c, source, &p.supplier) {
                let r = &mut self.regions[source].industry;
                let amount = p.quantity.min(r.stock.saturating_sub(p.reserve));
                r.stock -= amount;
                self.pledges[i].sent = amount;
            }
        }
        Ok(())
    }
    pub(super) fn statements(&self, c: &Validated, b: &Campaign, seat: &str) -> Vec<Statement> {
        let day = (self.next_tick / 24) as u32;
        b.pledges
            .iter()
            .enumerate()
            .filter(|(_, p)| p.visible(Some(seat)))
            .map(|(i, p)| {
                let balance = self.pledges[i].clone();
                let dispatch_day = p.dispatch_day(c.scenario());
                let outcome = match self.prerequisite(b, p) {
                    None => Outcome::Conditional,
                    Some(false) => Outcome::Cancelled,
                    _ if day < dispatch_day => Outcome::Scheduled,
                    _ if day < p.due_day => Outcome::InTransit,
                    _ if balance.received == p.quantity => Outcome::Fulfilled,
                    _ => Outcome::Breached,
                };
                Statement {
                    terms: p.clone(),
                    dispatch_day,
                    balance,
                    outcome,
                }
            })
            .collect()
    }
    pub(super) fn validate_pledges(&self, c: &Validated) -> Result<()> {
        let book = c.extensions().campaign.as_ref();
        if self.pledges.len() != book.map_or(0, |b| b.pledges.len()) {
            return Err("pledge ledger mismatch".into());
        }
        let Some(b) = book else { return Ok(()) };
        let day = (self.next_tick / 24) as u32;
        for (p, a) in b.pledges.iter().zip(&self.pledges) {
            if a.sent > p.quantity
                || (a.sent > 0
                    && (day < p.dispatch_day(c.scenario())
                        || self.prerequisite(b, p) != Some(true)))
                || ![0, a.sent].contains(&a.received)
                || ![0, a.sent].contains(&a.returned)
                || add(a.received, a.returned)? > a.sent
                || (day < p.due_day && (a.received != 0 || a.returned != 0))
            {
                return Err(format!("invalid pledge balance {}", p.id));
            }
        }
        Ok(())
    }
}
