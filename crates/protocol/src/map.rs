//! The same projection for an in-process seat and a complete, filtered frame.
use super::*;
use game_content::date_at;
use serde::de::DeserializeOwned;
#[derive(Debug, PartialEq, Eq)]
pub struct Area {
    pub owner: String,
    pub controller: String,
    pub admin: String,
    pub claims: Vec<String>,
    pub stock: Option<u64>,
    pub repair: Option<u16>,
    pub adjacent: Vec<String>,
    pub units: usize,
}
#[derive(Debug, PartialEq, Eq)]
pub struct MapView {
    pub context: CommandContext,
    pub diplomacy: Option<DiplomacyView>,
    pub relief: Option<relief::Brief>,
    pub campaign: Option<campaign::Report>,
    pub primary: String,
    pub available: u64,
    pub events: Option<game_sim::hourly::RuleView>,
    pub army: Option<ArmyView>,
    pub date: String,
    pub start: String,
    pub tick: u64,
    pub end: u64,
    pub seat: String,
    pub regions: BTreeMap<String, Area>,
    pub routes: Vec<(String, String, u64)>,
}

impl CommandContext {
    pub fn from_view(v: &View, next_request: u64) -> Self {
        Self {
            tick: v.next_tick,
            government: v.government,
            next_request,
            choices: v.authority.choices.clone(),
        }
    }
}
impl MapView {
    pub fn waiting(content: &Validated) -> Self {
        let s = content.scenario();
        Self {
            seat: String::new(),
            available: 0,
            primary: String::new(),
            regions: BTreeMap::new(),
            tick: 0,
            end: u64::from(s.days) * 24,
            start: s.start.clone(),
            date: s.start.clone(),
            context: CommandContext {
                tick: 0,
                next_request: 0,
                government: GovernmentId {
                    slot: 0,
                    generation: 0,
                },
                choices: vec![],
            },
            routes: vec![],
            campaign: None,
            army: None,
            events: None,
            relief: None,
            diplomacy: None,
        }
    }

    pub fn project(
        content: &Validated,
        v: View,
        army: Option<ArmyView>,
        diplomacy: Option<DiplomacyView>,
        request: u64,
        controller_country: impl Fn(RegionId) -> Result<CountryId>,
    ) -> Result<Self> {
        let s = content.scenario();
        let g = content.geography();
        if v.next_tick > v.end_tick
            || v.end_tick != u64::from(s.days) * 24
            || v.end_tick == 0
            || v.regions.len() != s.regions.len()
        {
            return Err("unexpected duration or region count".into());
        }
        let name = |id: CountryId| {
            s.countries
                .get(id.0 as usize)
                .cloned()
                .ok_or("unknown country")
        };
        let context = CommandContext::from_view(&v, request);
        let mut regions = BTreeMap::new();
        let mut units = BTreeMap::new();

        if let Some(a) = &army {
            for u in a.units.iter().filter(|u| u.personnel > 0 && !u.embarked) {
                *units
                    .entry(
                        s.regions
                            .get(u.position.0 as usize)
                            .ok_or("unknown unit position")?
                            .id
                            .as_str(),
                    )
                    .or_insert(0usize) += 1;
            }
        } else {
            for u in &v.authority.units {
                let region = content
                    .extensions()
                    .units
                    .get(u.id.0 as usize)
                    .ok_or("unknown unit")?
                    .region
                    .as_str();
                *units.entry(region).or_insert(0usize) += 1;
            }
        }
        for (i, r) in v.regions.into_iter().enumerate() {
            if r.id.0 as usize != i || r.name != s.regions[i].id {
                return Err("region mapping mismatch".into());
            }
            let controller = controller_country(r.id)?;
            let area = Area {
                owner: name(r.owner)?,
                controller: name(controller)?,
                admin: g.map_or_else(String::new, |g| g.administration[&r.name].clone()),
                claims: g.map_or_else(Vec::new, |g| g.claims[&r.name].clone()),
                stock: r.industry.as_ref().map(|i| i.stock),
                repair: r.industry.map(|i| i.repair_bp),
                units: units.get(r.name.as_str()).copied().unwrap_or(0),
                adjacent: g.map_or_else(Vec::new, |g| {
                    g.adjacent(r.id.0)
                        .unwrap()
                        .iter()
                        .map(|&i| g.land[i as usize].clone())
                        .collect()
                }),
            };
            regions.insert(r.name, area);
        }
        let mut routes: Vec<_> = s
            .lanes
            .iter()
            .map(|l| (l.from.clone(), l.to.clone(), l.capacity))
            .collect();
        if let Some(r) = content.corridor() {
            routes.push((r.source.clone(), r.destination.clone(), r.daily_capacity));
        }
        Ok(MapView {
            context,
            diplomacy,
            relief: v.relief,
            campaign: v.campaign,
            primary: v.primary,
            available: v.authority.available,
            events: v.events,
            army,
            date: date_at(&s.start, (v.next_tick.min(v.end_tick - 1) / 24) as u32)?,
            start: s.start.clone(),
            tick: v.next_tick,
            end: v.end_tick,
            seat: name(v.authority.country)?,
            regions,
            routes,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct LobbySeat {
    pub country: String,
    pub host: bool,
    pub online: bool,
    pub ready: bool,
}
#[derive(Debug, Deserialize)]
pub struct ClockSettings {
    pub shared_clock: bool,
}
#[derive(Debug, Deserialize)]
pub struct Lobby {
    pub seats: Vec<LobbySeat>,
    pub settings: ClockSettings,
    pub started: bool,
    pub speed: u8,
    pub tick: u64,
    pub paused: bool,
}
#[derive(Debug)]
pub struct RoomView {
    pub lobby: Lobby,
    pub tickets: Vec<Ticket>,
}
fn decode<T: DeserializeOwned>(value: &Value) -> Result<T> {
    T::deserialize(value).map_err(|e| e.to_string())
}
impl Cache {
    /// Rebuild into temporaries. A malformed update must not partially mutate the displayed seat.
    pub fn project(&self, c: &Validated) -> Result<(MapView, RoomView)> {
        let stamp = self.stamp.as_ref().ok_or("no seat stamp")?;
        let get = |k: &str| {
            self.data
                .get(k)
                .ok_or_else(|| format!("missing record {k}"))
        };
        let lobby: Lobby = decode(get("room")?)?;
        let country: String = decode(get("country")?)?;
        let mut v: View = decode(get("state")?)?;
        if v.government != stamp.government
            || v.authority.generation != stamp.revision
            || lobby.tick != v.next_tick
            || c.scenario().countries.get(stamp.seat.0 as usize) != Some(&country)
            || !lobby.seats.iter().any(|s| s.country == country)
            || !v.regions.is_empty()
        {
            return Err("inconsistent seat frame".into());
        }
        let mut controllers = vec![];
        for region in &c.scenario().regions {
            let row = get(&format!("region/{}", region.id))?;
            controllers.push(decode::<CountryId>(&row["controller_country"])?);
            v.regions.push(decode(row)?);
        }
        let mut army: Option<ArmyView> = self.data.get("army").map(decode).transpose()?;
        if army.as_ref().is_some_and(|a| !a.units.is_empty()) {
            return Err("embedded army rows".into());
        }
        let mut tickets = vec![];
        for (key, val) in &self.data {
            if let Some(name) = key.strip_prefix("unit/") {
                let unit: FormationView = decode(val)?;
                if unit.key != name || unit.position.0 as usize >= c.scenario().regions.len() {
                    return Err("invalid unit mapping".into());
                }
                army.as_mut().ok_or("missing army")?.units.push(unit);
            } else if let Some(id) = key.strip_prefix("ticket/") {
                let t: Ticket = decode(val)?;
                if t.request.to_string() != id
                    || t.receipt
                        .is_some_and(|r| r.request != t.request || r.tick != t.tick)
                {
                    return Err("invalid receipt mapping".into());
                }
                tickets.push(t);
            }
        }
        if let Some(a) = &mut army {
            a.units.sort_by_key(|u| u.id.0);
        }
        tickets.sort_by_key(|t| std::cmp::Reverse(t.sequence));
        let map = MapView::project(
            c,
            v,
            army,
            decode(get("diplomacy")?)?,
            decode(get("next_request")?)?,
            |id| Ok(controllers[id.0 as usize]),
        )?;
        Ok((map, RoomView { lobby, tickets }))
    }
}

/// Derived exclusively from the filtered seat projection. Membership never
/// transfers ownership, command authority or stock visibility.
#[derive(Debug, PartialEq, Eq)]
pub struct Province<'a> {
    pub id: &'a str,
    pub members: Vec<&'a str>,
    pub controlled: usize,
    pub owned: usize,
    pub visible_stock: u128,
    pub unknown: usize,
}
impl Province<'_> {
    pub fn total_stock(&self) -> Option<u128> {
        (self.unknown == 0).then_some(self.visible_stock)
    }
}

impl MapView {
    pub fn province(&self, region: &str) -> Option<Province<'_>> {
        let id = self.regions.get(region)?.admin.as_str();
        if id.is_empty() || id == "earth:district" {
            return None;
        }
        let mut province = Province {
            id,
            members: Vec::new(),
            controlled: 0,
            owned: 0,
            visible_stock: 0,
            unknown: 0,
        };
        for (key, area) in self.regions.iter().filter(|(_, a)| a.admin == id) {
            province.members.push(key);
            province.controlled += usize::from(area.controller == self.seat);
            province.owned += usize::from(area.owner == self.seat);
            if let Some(stock) = area.stock {
                province.visible_stock += u128::from(stock);
            } else {
                province.unknown += 1;
            }
        }
        Some(province)
    }

    /// Unweighted contiguous land only. Crossings, transport contracts and
    /// naval routes are separate layers. Does not authorize movement.
    pub fn controlled_land_path(&self, from: &str, to: &str) -> Option<Vec<String>> {
        let (start, area) = self.regions.get_key_value(from)?;
        if area.controller != self.seat {
            return None;
        }
        let mut parent = BTreeMap::from([(start.as_str(), None)]);
        let mut queue = std::collections::VecDeque::from([start.as_str()]);
        while let Some(mut key) = queue.pop_front() {
            if key == to {
                let mut path = vec![key.to_owned()];
                while let Some(prev) = parent[key] {
                    key = prev;
                    path.push(key.to_owned());
                }
                path.reverse();
                return Some(path);
            }
            for next in &self.regions[key].adjacent {
                if !parent.contains_key(next.as_str())
                    && self.regions.get(next)?.controller == self.seat
                {
                    parent.insert(next, Some(key));
                    queue.push_back(next);
                }
            }
        }
        None
    }
}
