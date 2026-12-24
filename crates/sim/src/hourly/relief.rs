//! One day in transit. Only uncommitted stock can depart. A closed receiving
//! post holds the load on the road rather than duplicating or losing it.
use super::*;
use game_content::campaign::Corridor;
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub local: u64,
    pub foreign: u64,
    pub dispatched: u64,
    pub transit: u64,
    pub delivered: u64,
    pub last_arrival: u64,
    pub completed: Option<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Brief {
    pub account: Account,
    pub sponsor: bool,
    pub cooperating: bool,
    pub safe: bool,
    pub guarded: bool,
    pub local_bp: u16,
    pub partner_bp: Option<u16>,
    pub stock: Option<u64>,
    pub destination_stock: Option<u64>,
}
impl CorridorSites {
    fn new(c: &Validated, r: &Corridor) -> Self {
        let land = &c.geography().unwrap().land;
        let [source, destination, workshop] =
            [&r.source, &r.destination, &r.workshop].map(|k| land.binary_search(k).unwrap());
        Self {
            source,
            destination,
            workshop,
        }
    }
}
struct CorridorSites {
    source: usize,
    destination: usize,
    workshop: usize,
}
impl State {
    fn holds_post(&self, c: &Validated, i: usize) -> bool {
        self.governments[self.regions[i].controller.slot as usize].country
            == country(c, &c.scenario().regions[i].controller)
    }
    fn permit(&self, c: &Validated, k: &CorridorSites) -> (bool, bool, bool) {
        let safe = self.holds_post(c, k.source)
            && self.holds_post(c, k.destination)
            && self.regions[k.source].controller == self.regions[k.destination].controller;
        let guarded = self
            .army
            .as_ref()
            .is_some_and(|a| a.guarding(self, RegionId(k.destination as u32)));
        let joint = self.holds_post(c, k.workshop)
            && self.diplomacy.as_ref().is_some_and(|d| {
                d.cooperating(
                    self.regions[k.source].controller,
                    self.regions[k.workshop].controller,
                )
            });
        (safe, guarded, joint)
    }
    pub(super) fn relief_view(&self, c: &Validated, g: GovernmentId) -> Option<Brief> {
        let r = c.corridor()?;
        let k = CorridorSites::new(c, r);
        let sponsor = self.regions[k.source].controller == g && self.holds_post(c, k.source);
        let partner = self.regions[k.workshop].controller == g && self.holds_post(c, k.workshop);
        if !sponsor && !partner {
            return None;
        }
        let (safe, guarded, cooperating) = self.permit(c, &k);
        let src = &self.regions[k.source].industry;
        Some(Brief {
            account: self.relief.clone()?,
            sponsor,
            safe,
            guarded,
            cooperating,
            local_bp: if sponsor || cooperating {
                src.repair_bp
            } else {
                0
            },
            partner_bp: (!sponsor || cooperating)
                .then_some(self.regions[k.workshop].industry.repair_bp),
            stock: sponsor.then_some(src.stock),
            destination_stock: (sponsor && safe)
                .then_some(self.regions[k.destination].industry.stock),
        })
    }
    pub(super) fn relief_day(&mut self, c: &Validated) -> Result<()> {
        let Some(r) = c.corridor() else { return Ok(()) };
        let k = CorridorSites::new(c, r);
        let (safe, guarded, cooperating) = self.permit(c, &k);
        let a = self.relief.as_mut().ok_or("missing relief account")?;
        a.last_arrival = 0;
        if !safe {
            return Ok(());
        }
        if a.completed.is_none() {
            let left = r.work - a.local - a.foreign;
            let own = u64::from(self.regions[k.source].industry.repair_bp).min(left);
            let foreign = if cooperating {
                u64::from(self.regions[k.workshop].industry.repair_bp).min(left - own)
            } else {
                0
            };
            a.local += own;
            a.foreign += foreign;
            if own + foreign == left {
                a.completed = Some((self.next_tick / 24) as u32);
            }
        }
        if !guarded || a.completed.is_none() {
            return Ok(());
        }
        let dest = &mut self.regions[k.destination].industry;
        dest.stock = add(dest.stock, a.transit)?;
        a.last_arrival = a.transit;
        a.delivered += a.transit;
        let src = &mut self.regions[k.source].industry;
        a.transit = src
            .stock
            .saturating_sub(r.reserve)
            .min(r.daily_capacity)
            .min(r.demand - a.delivered);
        src.stock -= a.transit;
        a.dispatched += a.transit;
        Ok(())
    }
    pub(super) fn validate_relief(&self, c: &Validated) -> Result<()> {
        match (c.corridor(), &self.relief) {
            (None, None) => Ok(()),
            (Some(r), Some(a)) => {
                let day = self.next_tick / 24;
                let work = add(a.local, a.foreign)?;
                let build_days = a.completed.map_or(day, u64::from);
                if work > r.work
                    || (work == r.work) != a.completed.is_some()
                    || a.completed.is_some_and(|d| d == 0 || u64::from(d) > day)
                    || a.local > build_days * 10000
                    || a.foreign > build_days * 10000
                    || a.dispatched != add(a.delivered, a.transit)?
                    || a.dispatched > r.demand
                    || a.transit > r.daily_capacity
                    || a.last_arrival > r.daily_capacity
                    || a.last_arrival > a.delivered
                    || a.delivered
                        > r.daily_capacity.saturating_mul(
                            day.saturating_sub(u64::from(a.completed.unwrap_or(day as u32))),
                        )
                    || (a.completed.is_none() && a.dispatched > 0)
                {
                    return Err("invalid corridor work or shipment balance".into());
                }
                Ok(())
            }
            _ => Err("corridor state mismatch".into()),
        }
    }
}
