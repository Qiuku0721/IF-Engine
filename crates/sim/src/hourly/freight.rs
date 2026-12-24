//! Hourly arrival, day-end dispatch and settlement for opted-in contracts.
use super::{Engine, GovernmentId, Industry, State, add};
use game_content::{Contract, Economy, Freight, Result, Validated};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ruling {
    Freeze,
    Resume,
    ApproveLate,
    Cancel,
    Destroy,
    Confiscate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Location {
    Moving {
        edge: usize,
        arrival: u64,
    },
    Dock {
        node: usize,
        since: u64,
        edge: usize,
    },
    Stored {
        node: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    contract: usize,
    quantity: u64,
    location: Location,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Progress {
    sent: u64,
    accepted: u64,
    late: u64,
    lost: u64,
    seized: u64,
    returned: u64,
    credit: u64,
    frozen: bool,
    cancelled: bool,
    late_ok: bool,
    reason: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Transport {
    orders: BTreeMap<usize, Progress>,
    cargo: Vec<Batch>,
    used: BTreeMap<usize, u64>,
    loaded: BTreeMap<usize, u64>,
    unloaded: BTreeMap<usize, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    worked: BTreeMap<usize, u64>,
    rulings: BTreeMap<usize, Ruling>,
    closed: BTreeSet<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CargoView {
    pub location: String,
    pub quantity: u64,
    pub load: u64,
    pub arrival: Option<u64>,
    pub eta: Option<u64>,
    pub detained: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderView {
    pub id: String,
    pub resource: String,
    pub owner: GovernmentId,
    pub recipient: GovernmentId,
    pub requested: u64,
    pub sent: u64,
    pub accepted: u64,
    pub late: u64,
    pub escrow: u64,
    pub settled: u64,
    pub returned: u64,
    pub lost: u64,
    pub seized: u64,
    pub frozen: bool,
    pub cancelled: bool,
    pub complete: bool,
    pub overdue: bool,
    pub reason: Option<String>,
    pub batches: Vec<CargoView>,
}

struct Network<'a> {
    n: &'a Freight,
    e: &'a Economy,
    content: &'a Validated,
}

impl<'a> Network<'a> {
    fn new(c: &'a Validated) -> Self {
        let x = c.extensions();
        Self {
            n: x.freight.as_ref().unwrap(),
            e: x.economy.as_ref().unwrap(),
            content: c,
        }
    }
    fn node(&self, id: &str) -> usize {
        self.content
            .scenario()
            .regions
            .binary_search_by(|r| r.id.as_str().cmp(id))
            .unwrap()
    }
    fn name(&self, i: usize) -> &str {
        &self.content.scenario().regions[i].id
    }
    fn contract(&self, i: usize) -> &Contract {
        &self.content.scenario().contracts[i]
    }
    fn weight(&self, i: usize) -> u64 {
        self.e.load[&self.contract(i).resource]
    }
    fn price(&self, i: usize) -> u64 {
        self.n.terms[&self.contract(i).id].unit_price
    }
    fn deadline(&self, i: usize) -> u64 {
        u64::from(self.contract(i).due_day) * 24 - 1
    }
    fn allowed(&self, w: &State, i: usize, node: usize) -> bool {
        let h = &w.admin.holdings[i];
        let controller = w.regions[node].controller;
        let c = self.contract(i);
        if self.name(node) == c.to {
            return controller == h.recipient;
        }
        if self.name(node) == c.from {
            return controller == h.supplier;
        }
        if let Some(d) = &w.diplomacy {
            if controller == h.supplier
                || controller == h.recipient
                || d.access(controller.slot, h.supplier.slot, node, false)
            {
                return true;
            }
            if self.content.diplomacy().unwrap().require_transit {
                return false;
            }
        }
        // The original controller grants transit. A split does not transfer
        // that grant to a new government occupying the transit node.
        controller.slot
            == super::country(
                self.content,
                &self.content.scenario().regions[node].controller,
            )
            .0
    }
}

fn next_close(t: u64) -> u64 {
    (t / 24) * 24 + 23
}
fn increment(map: &mut BTreeMap<usize, u64>, key: usize, n: u64) -> Result<()> {
    let v = map.entry(key).or_default();
    *v = add(*v, n)?;
    Ok(())
}

impl Industry {
    fn balance(&mut self, e: &Economy, k: &str) -> &mut u64 {
        if k == e.primary {
            &mut self.stock
        } else {
            self.other_stocks.entry(k.into()).or_default()
        }
    }
}

impl Transport {
    pub(super) fn lost(&self, contract: usize) -> u64 {
        self.orders.get(&contract).map_or(0, |order| order.lost)
    }
    pub(super) fn new(c: &Validated) -> Self {
        let n = Network::new(c);
        let mut result = Self::default();
        for (i, contract) in c.scenario().contracts.iter().enumerate() {
            if let Some(t) = n.n.terms.get(&contract.id) {
                result.orders.insert(
                    i,
                    Progress {
                        late_ok: t.allow_late,
                        ..Default::default()
                    },
                );
            }
        }
        result
    }

    fn enqueue(&mut self, i: usize, location: Location, quantity: u64) -> Result<()> {
        if let Some(b) = self
            .cargo
            .iter_mut()
            .find(|b| b.contract == i && b.location == location)
        {
            b.quantity = add(b.quantity, quantity)?;
        } else {
            self.cargo.push(Batch {
                contract: i,
                location,
                quantity,
            });
        }
        Ok(())
    }

    // Compare warehouses + pending cargo + recorded losses + fuel burned
    // across this phase only. Production and consumption have their own checks.
    fn totals(&self, n: &Network, w: &State) -> Result<(u128, BTreeMap<String, u128>)> {
        let funds = w
            .admin
            .cash
            .iter()
            .map(|q| u128::from(*q))
            .chain(w.admin.holdings.iter().map(|h| u128::from(h.escrow)))
            .sum();
        let mut resources = BTreeMap::new();
        for key in n.e.load.keys() {
            let q = w
                .regions
                .iter()
                .map(|r| u128::from(r.industry.quantity(n.e, key)))
                .sum::<u128>();
            resources.insert(key.clone(), q);
        }
        for (&i, p) in &self.orders {
            let amount = w.admin.holdings[i].in_transit;
            *resources.get_mut(&n.contract(i).resource).unwrap() +=
                u128::from(amount) + u128::from(p.lost);
        }
        let burned = w
            .accounts
            .as_ref()
            .unwrap()
            .sites
            .iter()
            .filter_map(|s| s.last.as_ref())
            .map(|d| u128::from(d.flows[&n.n.fuel].transport_fuel))
            .sum::<u128>();
        let fuel = resources.get_mut(&n.n.fuel).unwrap();
        *fuel = fuel.checked_add(burned).ok_or("fuel ledger overflow")?;
        if let Some(works) = &w.works {
            for q in resources.values_mut() {
                *q *= 100;
            }
            for (k, q) in works.held(n.content)? {
                *resources.get_mut(&k).unwrap() += q;
            }
        }
        Ok((funds, resources))
    }
    fn occupied(&self, n: &Network, fleet: &str) -> u128 {
        self.cargo
            .iter()
            .filter(
                |b| matches!(b.location,Location::Moving{edge,..}|Location::Dock{edge,..} if n.n.edges[edge].fleet==fleet),
            )
            .map(|b| u128::from(b.quantity) * u128::from(n.weight(b.contract)))
            .sum()
    }

    fn labor_left(&self, n: &Network, w: &State, node: usize) -> u64 {
        w.people.as_ref().map_or(u64::MAX, |p| {
            p.jobs(node, 2)
                .saturating_mul(
                    n.content
                        .extensions()
                        .population
                        .as_ref()
                        .unwrap()
                        .transport_load_per_worker,
                )
                .saturating_sub(self.worked.get(&node).copied().unwrap_or(0))
        })
    }
    fn capacity(&self, n: &Network, w: &State, i: usize, edge: usize) -> bool {
        let e = &n.n.edges[edge];
        let from = n.node(&e.from);
        let load = n.weight(i);
        let Some(fuel) = e.fuel_per_load.checked_mul(load) else {
            return false;
        };
        let reserve = u64::from(e.from == n.contract(i).from && n.contract(i).resource == n.n.fuel);
        self.labor_left(n, w, from) >= load
            && e.capacity
                .saturating_sub(*self.used.get(&edge).unwrap_or(&0))
                >= load
            && n.n.ports.get(&e.from).is_none_or(|p| {
                p.loading
                    .saturating_sub(*self.loaded.get(&from).unwrap_or(&0))
                    >= load
            })
            && self.occupied(n, &e.fleet) + u128::from(load) <= u128::from(n.n.fleets[&e.fleet])
            && w.regions[from]
                .industry
                .quantity(n.e, &n.n.fuel)
                .checked_sub(reserve)
                .is_some_and(|v| v >= fuel)
    }

    // Dijkstra with lexicographic edge IDs for exact ties. Each intermediate
    // stop waits until the next 23:00 departure. Future capacity is not held.
    fn path(
        &self,
        n: &Network,
        w: &State,
        i: usize,
        start: usize,
        tick: u64,
        residual: bool,
    ) -> Option<(u64, usize)> {
        let c = n.contract(i);
        let load = n.weight(i);
        let returning = self.orders[&i].cancelled;
        let goal = if returning { &c.from } else { &c.to };
        let mut heap = BinaryHeap::from([Reverse((tick, Vec::<usize>::new(), start))]);
        let mut done = BTreeSet::new();
        while let Some(Reverse((arrival, path, node))) = heap.pop() {
            if !done.insert(node) {
                continue;
            }
            if n.name(node) == goal {
                return path.first().map(|e| (arrival, *e));
            }
            let departure = next_close(arrival);
            for (j, e) in n.n.edges.iter().enumerate() {
                if e.from != n.name(node)
                    || (!returning && e.to == c.from)
                    || self.closed.contains(&j)
                    || e.closed
                        .iter()
                        .any(|[a, b]| *a <= departure && departure < *b)
                    || (!e.permits.is_empty() && !e.permits.contains(&c.supplier))
                    || e.capacity < load
                    || n.n.fleets[&e.fleet] < load
                    || n.n.ports.get(&e.from).is_some_and(|p| p.loading < load)
                    || n.n.ports.get(&e.to).is_some_and(|p| p.unloading < load)
                    || (path.is_empty() && residual && !self.capacity(n, w, i, j))
                {
                    continue;
                }
                let target = n.node(&e.to);
                if done.contains(&target) || !n.allowed(w, i, target) {
                    continue;
                }
                let mut route = path.clone();
                route.push(j);
                heap.push(Reverse((departure + u64::from(e.hours), route, target)));
            }
        }
        None
    }

    fn views(&self, n: &Network, w: &State, g: GovernmentId) -> Vec<OrderView> {
        self.orders
            .iter()
            .filter_map(|(&i, p)| {
                let h = &w.admin.holdings[i];
                if h.supplier != g && h.recipient != g {
                    return None;
                }
                let c = n.contract(i);
                let goal = if p.cancelled { &c.from } else { &c.to };
                let batches = self
                    .cargo
                    .iter()
                    .filter(|b| b.contract == i)
                    .map(|b| {
                        let (node, arrival, location) = match b.location {
                            Location::Moving { edge, arrival } => {
                                let e = &n.n.edges[edge];
                                (n.node(&e.to), Some(arrival), e.id.clone())
                            }
                            Location::Dock { node, .. } => {
                                (node, None, format!("dock/{}", n.name(node)))
                            }
                            Location::Stored { node } => (node, None, n.name(node).into()),
                        };
                        let detained = p.frozen || (arrival.is_none() && !n.allowed(w, i, node));
                        let eta = if detained {
                            None
                        } else if n.name(node) == goal {
                            arrival.or(Some(w.next_tick))
                        } else {
                            self.path(n, w, i, node, arrival.unwrap_or(w.next_tick), false)
                                .map(|v| v.0)
                        };
                        CargoView {
                            location,
                            arrival,
                            quantity: b.quantity,
                            load: b.quantity * n.weight(i),
                            eta,
                            detained,
                        }
                    })
                    .collect();
                Some(OrderView {
                    id: c.id.clone(),
                    resource: c.resource.clone(),
                    owner: h.supplier,
                    recipient: h.recipient,
                    requested: c.quantity,
                    sent: p.sent,
                    accepted: p.accepted,
                    late: p.late,
                    escrow: h.escrow,
                    settled: p.accepted * n.price(i),
                    returned: p.returned,
                    lost: p.lost,
                    seized: p.seized,
                    frozen: p.frozen,
                    cancelled: p.cancelled,
                    complete: p.accepted == c.quantity,
                    overdue: w.next_tick > n.deadline(i) && (p.accepted < c.quantity || p.late > 0),
                    reason: p.reason.clone(),
                    batches,
                })
            })
            .collect()
    }
}

impl Engine {
    /// Adjudicated host decisions only. Apply inside the next hourly
    /// transaction before arrivals, so a failed step never loses the order.
    pub fn rule_freight(&mut self, id: &str, decision: Ruling) -> Result<()> {
        let i = self
            .content
            .scenario()
            .contracts
            .binary_search_by(|c| c.id.as_str().cmp(id))
            .map_err(|_| "unknown contract")?;
        let t = self.state.transport.as_ref().ok_or("no network")?;
        let n = Network::new(&self.content);
        let p = t.orders.get(&i).ok_or("not a freight contract")?;
        if (p.cancelled && !matches!(decision, Ruling::Confiscate | Ruling::Destroy))
            || p.accepted == self.content.scenario().contracts[i].quantity
        {
            return Err("contract closed".into());
        }
        if p.frozen
            && !matches!(
                decision,
                Ruling::Resume | Ruling::Confiscate | Ruling::Freeze
            )
        {
            return Err("resolve dispute before disposal".into());
        }
        if t.rulings.get(&i).is_some_and(|d| *d != decision) {
            return Err("competing ruling".into());
        }
        if matches!(decision, Ruling::Cancel | Ruling::Destroy)
            && t.cargo.iter().any(|b| {
                b.contract == i
                    && match b.location {
                        Location::Moving { .. } => false,
                        Location::Stored { node } | Location::Dock { node, .. } => {
                            !n.allowed(&self.state, i, node)
                        }
                    }
            })
        {
            return Err("detained goods require an explicit settlement".into());
        }
        self.state
            .transport
            .as_mut()
            .unwrap()
            .rulings
            .insert(i, decision);
        Ok(())
    }

    pub fn set_route_closed(&mut self, id: &str, closed: bool) -> Result<()> {
        let t = self.state.transport.as_mut().ok_or("no network")?;
        let edges = &self.content.extensions().freight.as_ref().unwrap().edges;
        let i = edges
            .binary_search_by(|e| e.id.as_str().cmp(id))
            .map_err(|_| "unknown freight edge")?;
        if closed {
            t.closed.insert(i);
        } else {
            t.closed.remove(&i);
        }
        Ok(())
    }
}

impl State {
    pub(super) fn deliveries(&self) -> u128 {
        self.transport.as_ref().map_or(0, |t| {
            t.orders
                .values()
                .map(|p| u128::from(p.accepted) + u128::from(p.returned))
                .sum()
        })
    }
    pub(super) fn freight_view(&self, c: &Validated, g: GovernmentId) -> Vec<OrderView> {
        self.transport
            .as_ref()
            .map_or_else(Vec::new, |t| t.views(&Network::new(c), self, g))
    }
    pub(super) fn freight_step(&mut self, c: &Validated, depart: bool) -> Result<()> {
        if let Some(mut t) = self.transport.take() {
            let n = Network::new(c);
            let before = t.totals(&n, self)?;
            if depart {
                t.dispatch(&n, self)?;
            } else {
                t.receive(&n, self)?;
            }
            if before != t.totals(&n, self)? {
                return Err("freight cash or material imbalance".into());
            }
            self.transport = Some(t);
        }
        Ok(())
    }
    pub(super) fn validate_freight(&self, c: &Validated) -> Result<()> {
        match (&self.transport, &c.extensions().freight) {
            (None, None) => Ok(()),
            (Some(t), Some(_)) => t.validate(&Network::new(c), self),
            _ => Err("freight profile mismatch".into()),
        }
    }
}

fn credit(w: &mut State, slot: usize, amount: u64) -> Result<()> {
    w.admin.cash[slot] = add(w.admin.cash[slot], amount)?;
    let country = w.governments[slot].country.0 as usize;
    let total = &mut w.accounts.as_mut().unwrap().country_cash[country];
    *total = total
        .checked_add(u128::from(amount))
        .ok_or("freight account overflow")?;
    Ok(())
}

impl Transport {
    fn receive(&mut self, n: &Network, w: &mut State) -> Result<()> {
        let tick = w.next_tick;
        if tick.is_multiple_of(24) {
            self.used.clear();
            self.loaded.clear();
            self.unloaded.clear();
            self.worked.clear();
        }
        for b in &mut self.cargo {
            if let Location::Moving { edge, arrival } = b.location
                && arrival == tick
            {
                b.location = Location::Dock {
                    node: n.node(&n.n.edges[edge].to),
                    since: tick,
                    edge,
                };
            }
        }
        for (i, decision) in std::mem::take(&mut self.rulings) {
            match decision {
                Ruling::Freeze => self.orders.get_mut(&i).unwrap().frozen = true,
                Ruling::Resume => self.orders.get_mut(&i).unwrap().frozen = false,
                Ruling::ApproveLate => self.orders.get_mut(&i).unwrap().late_ok = true,
                Ruling::Cancel => {
                    let p = self.orders.get_mut(&i).unwrap();
                    p.cancelled = true;
                    let h = &mut w.admin.holdings[i];
                    let buyer = h.recipient.slot as usize;
                    let amount = std::mem::take(&mut h.escrow);
                    credit(w, buyer, amount)?;
                }
                Ruling::Destroy | Ruling::Confiscate => self.dispose(n, w, i, decision)?,
            }
        }
        let mut incoming = std::mem::take(&mut self.cargo);
        incoming.sort_by_key(|b| {
            (
                Reverse(n.contract(b.contract).priority),
                match b.location {
                    Location::Dock { since, .. } => since,
                    _ => u64::MAX,
                },
                b.contract,
            )
        });
        for b in incoming {
            let Location::Dock { node, since, edge } = b.location else {
                self.enqueue(b.contract, b.location, b.quantity)?;
                continue;
            };
            let i = b.contract;
            let available = n.n.ports.get(n.name(node)).map_or(u64::MAX, |port| {
                port.unloading
                    .saturating_sub(self.unloaded.get(&node).copied().unwrap_or(0))
            });
            let q = b
                .quantity
                .min(available.min(self.labor_left(n, w, node)) / n.weight(i));
            if n.n.ports.contains_key(n.name(node)) {
                increment(&mut self.unloaded, node, q * n.weight(i))?;
            }
            if w.people.is_some() && q > 0 {
                increment(&mut self.worked, node, q * n.weight(i))?;
            }
            if b.quantity > q {
                self.enqueue(i, Location::Dock { node, since, edge }, b.quantity - q)?;
            }
            if q > 0 {
                self.enqueue(i, Location::Stored { node }, q)?;
            }
        }
        let mut pending = Vec::new();
        for b in std::mem::take(&mut self.cargo) {
            let i = b.contract;
            let p = self.orders.get_mut(&i).unwrap();
            let c = n.contract(i);
            if let Location::Stored { node } = b.location
                && n.name(node) == if p.cancelled { &c.from } else { &c.to }
                && !p.frozen
                && n.allowed(w, i, node)
                && (p.cancelled || tick <= n.deadline(i) || p.late_ok)
            {
                if !w.engineering_receive(n.content, i, node, b.quantity)? {
                    let quantity = w.regions[node].industry.balance(n.e, &c.resource);
                    *quantity = add(*quantity, b.quantity)?;
                }
                if p.cancelled {
                    w.admin.holdings[i].in_transit -= b.quantity;
                    p.returned = add(p.returned, b.quantity)?;
                    continue;
                }
                let amount = b.quantity * n.price(i);
                let h = &mut w.admin.holdings[i];
                h.escrow -= amount;
                h.in_transit -= b.quantity;
                let seller = h.supplier.slot as usize;
                credit(w, seller, amount)?;
                p.accepted = add(p.accepted, b.quantity)?;
                if tick > n.deadline(i) {
                    p.late = add(p.late, b.quantity)?;
                }
                if p.accepted == c.quantity {
                    p.reason = None;
                }
            } else {
                pending.push(b);
            }
        }
        self.cargo = pending;
        Ok(())
    }

    fn dispose(&mut self, n: &Network, w: &mut State, i: usize, d: Ruling) -> Result<()> {
        let c = n.contract(i);
        let h = &w.admin.holdings[i];
        let buyer = h.recipient.slot as usize;
        let mut q = 0;
        let mut retained = Vec::new();
        for b in std::mem::take(&mut self.cargo) {
            if b.contract != i {
                retained.push(b);
                continue;
            }
            let destination = match d {
                Ruling::Destroy => None,

                Ruling::Confiscate => match b.location {
                    Location::Stored { node } if !n.allowed(w, i, node) => Some(node),
                    _ => {
                        retained.push(b);
                        continue;
                    }
                },
                _ => unreachable!(),
            };
            if let Some(node) = destination {
                let stock = w.regions[node].industry.balance(n.e, &c.resource);
                *stock = add(*stock, b.quantity)?;
            }
            q = add(q, b.quantity)?;
        }
        self.cargo = retained;
        let p = self.orders.get_mut(&i).unwrap();
        match d {
            Ruling::Destroy => p.lost = add(p.lost, q)?,
            Ruling::Confiscate => p.seized = add(p.seized, q)?,
            _ => unreachable!(),
        }
        let refund = if p.cancelled { 0 } else { q * n.price(i) };
        let h = &mut w.admin.holdings[i];
        h.in_transit -= q;
        h.escrow -= refund;
        credit(w, buyer, refund)
    }
}

fn consume(w: &mut State, n: &Network, from: usize, key: &str, q: u64, fuel: bool) -> Result<()> {
    if q == 0 {
        return Ok(());
    }
    let stock = w.regions[from].industry.balance(n.e, key);
    *stock = stock.checked_sub(q).ok_or("insufficient dispatch stock")?;
    let flow = w.accounts.as_mut().unwrap().sites[from]
        .last
        .as_mut()
        .unwrap()
        .flows
        .get_mut(key)
        .unwrap();
    flow.closing = *stock;
    if fuel {
        flow.transport_fuel = add(flow.transport_fuel, q)?;
    } else {
        flow.shipped = add(flow.shipped, q)?;
    }
    Ok(())
}

impl Transport {
    // Older, already-paid cargo has precedence over new shipments of this
    // order. Each successful visit commits one physical unit on one leg.
    fn send_one(&mut self, n: &Network, w: &mut State, i: usize) -> Result<bool> {
        let c = n.contract(i);
        let source = n.node(&c.from);
        let weight = n.weight(i);
        let cost = n.price(i);
        let p = &self.orders[&i];
        let goal = if p.cancelled { &c.from } else { &c.to };
        let mut origins: Vec<_> = self
            .cargo
            .iter()
            .filter_map(|b| match b.location {
                Location::Stored { node } if b.contract == i && n.name(node) != goal => Some(node),
                _ => None,
            })
            .collect();
        let embargo = w.diplomacy.as_ref().is_some_and(|d| {
            d.grants()
                .any(|x| matches!(x,super::diplomacy::Clause::Embargo{contract} if *contract==c.id))
        });
        if !embargo && !p.cancelled && p.sent < c.quantity && w.engineering_gate(n.content, i) {
            origins.push(source);
        }
        let mut blocked = embargo.then_some("embargo");
        for from in origins {
            if !n.allowed(w, i, from) {
                blocked = Some("control");
                continue;
            }
            let buyer = w.admin.holdings[i].recipient.slot as usize;
            if from == source {
                if w.engineering_source(n.content, i)
                    .unwrap_or_else(|| w.regions[from].industry.quantity(n.e, &c.resource))
                    == 0
                {
                    blocked = Some("stock");
                    continue;
                }
                if w.admin.cash[buyer] < cost {
                    blocked = Some("escrow");
                    continue;
                }
            }
            let Some((eta, edge)) = self.path(n, w, i, from, w.next_tick, true) else {
                blocked = Some(if self.path(n, w, i, from, w.next_tick, false).is_none() {
                    "route"
                } else {
                    "capacity or fuel"
                });
                continue;
            };
            if eta > n.deadline(i) && !p.late_ok && !p.cancelled {
                blocked = Some("deadline");
                continue;
            }
            let e = &n.n.edges[edge];
            if let Some(lift) = w.joint.as_ref().and_then(|j| {
                j.sea_capacity(
                    n.content,
                    &e.id,
                    w.admin.holdings[i].supplier.slot,
                    w.next_tick,
                    e.hours,
                )
            }) && self
                .used
                .get(&edge)
                .copied()
                .unwrap_or(0)
                .saturating_add(weight)
                > lift
            {
                blocked = Some("sea lift or blockade");
                continue;
            }
            let arrival = add(w.next_tick, u64::from(e.hours))?;
            let fuel = weight.checked_mul(e.fuel_per_load).ok_or("fuel overflow")?;
            if from == source {
                if !w.engineering_ship(n.content, i)? {
                    consume(w, n, source, &c.resource, 1, false)?;
                }
                let h = &mut w.admin.holdings[i];
                h.escrow = add(h.escrow, cost)?;
                h.in_transit = add(h.in_transit, 1)?;
                w.admin.cash[buyer] -= cost;
                let a = w.accounts.as_mut().unwrap();
                let country = w.governments[buyer].country.0 as usize;
                a.country_cash[country] = a.country_cash[country]
                    .checked_sub(u128::from(cost))
                    .ok_or("invalid buyer account")?;
                let f = a.fiscal[buyer].last.as_mut().unwrap();
                f.locked = add(f.locked, cost)?;
                f.closing -= cost;
                self.orders.get_mut(&i).unwrap().sent += 1;
            } else {
                let b = self
                    .cargo
                    .iter_mut()
                    .find(|b| b.contract == i && b.location == Location::Stored { node: from })
                    .unwrap();
                b.quantity -= 1;
                self.cargo.retain(|b| b.quantity > 0);
            }
            consume(w, n, from, &n.n.fuel, fuel, true)?;
            increment(&mut self.used, edge, weight)?;
            if w.people.is_some() {
                increment(&mut self.worked, from, weight)?;
            }
            if n.n.ports.contains_key(n.name(from)) {
                increment(&mut self.loaded, from, weight)?;
            }
            self.enqueue(i, Location::Moving { edge, arrival }, 1)?;
            return Ok(true);
        }
        let p = self.orders.get_mut(&i).unwrap();
        p.credit = weight - 1;
        p.reason = blocked.map(str::to_owned);
        Ok(false)
    }

    fn dispatch(&mut self, n: &Network, w: &mut State) -> Result<()> {
        let mut groups: BTreeMap<Reverse<u8>, Vec<usize>> = BTreeMap::new();
        for (&i, p) in &mut self.orders {
            p.reason = None;
            if p.frozen {
                continue;
            }
            let c = n.contract(i);
            let goal = if p.cancelled { &c.from } else { &c.to };
            if (!p.cancelled && p.sent < c.quantity)
                || self.cargo.iter().any(|b| {
                    b.contract == i
                        && matches!(b.location,Location::Stored{node} if n.name(node)!=goal)
                })
            {
                groups.entry(Reverse(c.priority)).or_default().push(i);
            }
        }
        for mut active in groups.into_values() {
            let offset = (w.next_tick as usize / 24) % active.len();
            active.rotate_left(offset);
            // Jump over rounds in which no request could afford its minimum
            // load. An unsatisfied remainder survives the day boundary.
            while !active.is_empty() {
                let delta = active
                    .iter()
                    .map(|&i| n.weight(i).saturating_sub(self.orders[&i].credit))
                    .min()
                    .unwrap()
                    .max(1);
                let mut again = vec![];
                for i in active {
                    let weight = n.weight(i);
                    let p = self.orders.get_mut(&i).unwrap();
                    p.credit = p.credit.saturating_add(delta).min(weight);
                    if p.credit < weight {
                        again.push(i);
                        continue;
                    }
                    if self.send_one(n, w, i)? {
                        self.orders.get_mut(&i).unwrap().credit -= weight;
                        let c = n.contract(i);
                        let goal = if self.orders[&i].cancelled {
                            &c.from
                        } else {
                            &c.to
                        };
                        if (!self.orders[&i].cancelled && self.orders[&i].sent < c.quantity) || self.cargo.iter().any(|b| {
                            b.contract == i
                                && matches!(b.location,Location::Stored{node} if n.name(node)!=goal)
                        }) {
                            again.push(i);
                        }
                    }
                }
                active = again;
            }
        }
        Ok(())
    }

    fn validate(&self, n: &Network, w: &State) -> Result<()> {
        let s = n.content.scenario();
        if self.orders.len() != n.n.terms.len()
            || self.rulings.keys().any(|i| !self.orders.contains_key(i))
            || self.closed.iter().any(|i| *i >= n.n.edges.len())
            || self
                .used
                .iter()
                .any(|(&i, &v)| n.n.edges.get(i).is_none_or(|e| v > e.capacity))
        {
            return Err("invalid freight manifest or edge capacity".into());
        }
        if self.worked.iter().any(|(i, v)| {
            s.regions.get(*i).is_none_or(|r| {
                n.content.extensions().population.as_ref().is_none_or(|p| {
                    *v > p.regions[&r.id].jobs[2].saturating_mul(p.transport_load_per_worker)
                })
            })
        }) {
            return Err("invalid transport labor usage".into());
        }
        if w.people.is_some() {
            for (i, r) in s.regions.iter().enumerate() {
                if n.n.ports.contains_key(&r.id)
                    && self.worked.get(&i).copied().unwrap_or(0)
                        != add(
                            self.loaded.get(&i).copied().unwrap_or(0),
                            self.unloaded.get(&i).copied().unwrap_or(0),
                        )?
                {
                    return Err("port labor disagrees with handling records".into());
                }
            }
        }
        for (data, loading) in [(&self.loaded, true), (&self.unloaded, false)] {
            for (&i, &v) in data {
                let Some(p) = s.regions.get(i).and_then(|r| n.n.ports.get(&r.id)) else {
                    return Err("unknown port usage".into());
                };
                if v > if loading { p.loading } else { p.unloading } {
                    return Err("port capacity exceeded".into());
                }
            }
        }
        let mut quantities = BTreeMap::new();
        for b in &self.cargo {
            if b.quantity == 0
                || !self.orders.contains_key(&b.contract)
                || s.contracts
                    .get(b.contract)
                    .is_none_or(|c| !n.n.terms.contains_key(&c.id))
                || b.quantity.checked_mul(n.weight(b.contract)).is_none()
            {
                return Err("invalid cargo".into());
            }
            let valid = match b.location {
                Location::Moving { edge, arrival } => n.n.edges.get(edge).is_some_and(|e| {
                    arrival >= w.next_tick
                        && arrival
                            .checked_sub(u64::from(e.hours))
                            .is_some_and(|t| t < w.next_tick && t % 24 == 23)
                        && b.quantity * n.weight(b.contract) <= e.capacity
                }),
                Location::Dock { node, since, edge } => {
                    node < s.regions.len()
                        && since < w.next_tick
                        && n.n.edges.get(edge).is_some_and(|e| n.node(&e.to) == node)
                }
                Location::Stored { node } => {
                    node < s.regions.len()
                        && (self.orders[&b.contract].cancelled
                            || n.name(node) != n.contract(b.contract).from)
                }
            };
            if !valid {
                return Err("invalid cargo location or clock".into());
            }
            increment(&mut quantities, b.contract, b.quantity)?;
        }
        for (name, cap) in &n.n.fleets {
            if self.occupied(n, name) > u128::from(*cap) {
                return Err("fleet overbooked".into());
            }
        }
        for (&i, p) in &self.orders {
            let c = s.contracts.get(i).ok_or("invalid freight contract")?;
            let h = &w.admin.holdings[i];
            if !n.n.terms.contains_key(&c.id)
                || p.sent > c.quantity
                || p.late > p.accepted
                || p.credit >= n.weight(i)
                || c.quantity.checked_mul(n.weight(i)).is_none()
                || h.in_transit != quantities.get(&i).copied().unwrap_or(0)
                || h.in_transit
                    .checked_mul(if p.cancelled { 0 } else { n.price(i) })
                    != Some(h.escrow)
                || [p.accepted, p.returned, p.seized, p.lost, h.in_transit]
                    .into_iter()
                    .map(u128::from)
                    .sum::<u128>()
                    != u128::from(p.sent)
            {
                return Err(format!("freight ledger mismatch {}", c.id));
            }
        }
        Ok(())
    }
}

impl State {
    pub(super) fn sea_cargo(&self, c: &Validated, key: &str) -> u64 {
        let n = Network::new(c);
        self.transport
            .as_ref()
            .unwrap()
            .cargo
            .iter()
            .filter(|b| matches!(b.location,Location::Moving{edge,..} if n.n.edges[edge].id==key))
            .map(|b| b.quantity)
            .sum()
    }
    // One aggregate result per corridor. Debit only the moving batches on it.
    pub(super) fn intercept(
        &mut self,
        c: &Validated,
        key: &str,
        lost: u64,
        before: u64,
    ) -> Result<u64> {
        let n = Network::new(c);
        let mut t = self.transport.take().ok_or("no shipping ledger")?;
        let totals = t.totals(&n, self)?;
        let mut count = 0;
        for b in &mut t.cargo {
            if !matches!(b.location,Location::Moving{edge,..} if n.n.edges[edge].id==key) {
                continue;
            }
            let q = (u128::from(b.quantity) * u128::from(lost)).div_ceil(u128::from(before)) as u64;
            b.quantity -= q;
            count = add(count, q)?;
            let p = t.orders.get_mut(&b.contract).unwrap();
            p.lost = add(p.lost, q)?;
            let h = &mut self.admin.holdings[b.contract];
            let buyer = h.recipient.slot as usize;
            let refund = if p.cancelled {
                0
            } else {
                n.price(b.contract) * q
            };
            h.in_transit -= q;
            h.escrow -= refund;
            credit(self, buyer, refund)?;
        }
        t.cargo.retain(|b| b.quantity > 0);
        if t.totals(&n, self)? != totals {
            return Err("naval cargo imbalance".into());
        }
        self.transport = Some(t);
        Ok(count)
    }
}
impl Transport {
    pub(super) fn negotiable(&self, i: usize) -> bool {
        self.orders.get(&i).is_some_and(|p| !p.cancelled) && !self.rulings.contains_key(&i)
    }
    pub(super) fn seizable(
        &self,
        c: &Validated,
        w: &State,
        i: usize,
        terms: &super::diplomacy::Terms,
    ) -> bool {
        let n = Network::new(c);
        let mut any = false;
        for b in &self.cargo {
            if b.contract == i
                && let Location::Stored { node } = b.location
                && !n.allowed(w, i, node)
            {
                if !terms.party(w.regions[node].controller.slot) {
                    return false;
                }
                any = true;
            }
        }
        any
    }
    pub(super) fn settlement(&mut self, i: usize, r: Ruling) {
        self.rulings.insert(i, r);
    }
}
