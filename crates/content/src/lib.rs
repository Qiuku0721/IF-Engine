//! Validated, canonical content. Independent of rendering and networking.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub type Result<T> = std::result::Result<T, String>;

macro_rules! record {
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field: $ty),* }
    };
}
pub mod army;
pub mod battle;
pub mod diplomacy;
pub mod joint;
pub mod map;
pub mod technology;
record!(Region {
    id: String,
    pick: u32,
    owner: String,
    controller: String,
    repair_bp: u16
});
record!(Lane {
    from: String,
    to: String,
    resource: String,
    capacity: u64,
    max_capacity: u64,
    travel_days: u32
});
record!(Cell {
    region: String,
    resource: String,
    opening: u64,
    base_output: u64,
    daily_need: u64
});
record!(Contract {
    id: String,
    supplier: String,
    recipient: String,
    from: String,
    to: String,
    resource: String,
    quantity: u64,
    priority: u8,
    due_day: u32
});
record!(Target { resource: String });
record!(DayRange { min: u32, max: u32 });
record!(When {
    campaign_day: DayRange
});
record!(ModifierValue {
    field: String,
    add_basis_points: i64
});
record!(Modifier {
    id: String,
    phase: String,
    target: Target,
    when: When,
    modifier: ModifierValue
});
record!(Event {
    id: String,
    day: u32,
    region: String,
    resource: String,
    extra_need: u64
});
record!(Command {
    seq: u64,
    tick: u64,
    actor: String,
    op: String,
    region: String,
    value_bp: u16
});
record!(Scenario {
    start: String, days: u32, seed: u64, countries: Vec<String>, resources: Vec<String>,
    regions: Vec<Region>, lanes: Vec<Lane>, cells: Vec<Cell>, contracts: Vec<Contract>,
    modifiers: Vec<Modifier>, events: Vec<Event>
});
record!(DayResult {
    day: u32, date: String, output: u64, used: u64, sent: Vec<u64>,
    transit: u64, stocks: Vec<u64>, states: Vec<String>
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    #[serde(rename = "$schema")]
    _schema: Option<String>,
    format: u32,
    scenario: Scenario,
    commands: Vec<Command>,
    #[serde(default)]
    expected: Vec<DayResult>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Validated {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    diplomacy: Option<diplomacy::DiplomacyBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joint: Option<joint::JointBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    technology: Option<technology::TechnologyBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    battle: Option<battle::BattleBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    army: Option<army::ArmyBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    geography: Option<map::Geography>,
    scenario: Scenario,
    commands: Vec<Command>,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    extensions: Extensions,
    #[serde(skip)]
    profile: Profile,
}

impl Validated {
    pub fn joint(&self) -> Option<&joint::JointBook> {
        self.joint.as_ref()
    }
    pub fn technology(&self) -> Option<&technology::TechnologyBook> {
        self.technology.as_ref()
    }
    pub fn battle(&self) -> Option<&battle::BattleBook> {
        self.battle.as_ref()
    }
    pub fn army(&self) -> Option<&army::ArmyBook> {
        self.army.as_ref()
    }
    pub fn geography(&self) -> Option<&map::Geography> {
        self.geography.as_ref()
    }
    pub fn extensions(&self) -> &Extensions {
        &self.extensions
    }
    pub fn profile(&self) -> &Profile {
        &self.profile
    }
    pub fn revalidate(mut self) -> Result<Self> {
        let mut validated = Self::validate_scenario(
            self.scenario,
            self.commands,
            self.extensions.freight.as_ref(),
        )?;
        self.extensions.normalize();
        self.extensions
            .check_units(&validated.scenario, self.army.is_some())?;
        validated.extensions = self.extensions;
        validated.profile = self.profile;
        if let Some(g) = self.geography {
            g.check(&validated.scenario)?;
            validated.geography = Some(g);
        }
        if let Some(book) = self.army {
            book.check(&validated)?;
            validated.army = Some(book);
        }
        validated.joint = self.joint;
        if let Some(book) = self.technology {
            book.check(&validated)?;
            validated.technology = Some(book);
        }
        if let Some(book) = self.battle {
            book.check(&validated)?;
            validated.battle = Some(book);
        }
        if let Some(book) = validated.joint() {
            book.check(&validated)?;
        }
        if let Some(book) = self.diplomacy {
            book.check(&validated)?;
            validated.diplomacy = Some(book);
        }
        if validated.army.is_some()
            && let Some(p) = &validated.extensions.population
        {
            p.check_service(&validated)?;
        }
        validated.check_corridor()?;
        Ok(validated)
    }
    pub fn scenario(&self) -> &Scenario {
        &self.scenario
    }
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }
    pub fn digest(&self) -> String {
        blake3::hash(&serde_json::to_vec(self).expect("integer content serializes"))
            .to_hex()
            .to_string()
    }
    pub fn new(s: Scenario, commands: Vec<Command>) -> Result<Self> {
        Self::validate_scenario(s, commands, None)
    }
    fn validate_scenario(
        mut s: Scenario,
        mut commands: Vec<Command>,
        network: Option<&Freight>,
    ) -> Result<Self> {
        fn check(v: bool, message: &str) -> Result<()> {
            if v { Ok(()) } else { Err(message.into()) }
        }
        fn unique<'a>(keys: impl Iterator<Item = &'a str>) -> Result<()> {
            let mut seen = BTreeSet::new();
            for key in keys {
                if !seen.insert(key) {
                    return Err(format!("duplicate key {key}"));
                }
            }
            Ok(())
        }
        fn key(k: &str) -> bool {
            let Some((ns, object)) = k.split_once(':') else {
                return false;
            };
            fn segment(s: &str) -> bool {
                s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                    && s.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            }
            k.len() <= 128 && ns.split('.').all(segment) && segment(object)
        }
        check(s.days > 0 && s.days <= 1_000_000, "invalid campaign length")?;
        date_at(&s.start, s.days - 1)?;
        check(
            !s.countries.is_empty() && !s.regions.is_empty(),
            "empty world",
        )?;
        check(!s.resources.is_empty(), "at least one resource required")?;
        unique(s.countries.iter().map(String::as_str))?;
        unique(s.resources.iter().map(String::as_str))?;
        unique(s.regions.iter().map(|r| r.id.as_str()))?;
        unique(s.contracts.iter().map(|r| r.id.as_str()))?;
        unique(s.modifiers.iter().map(|r| r.id.as_str()))?;
        unique(s.events.iter().map(|r| r.id.as_str()))?;
        let keys: Vec<_> = s
            .countries
            .iter()
            .chain(&s.resources)
            .chain(s.regions.iter().map(|r| &r.id))
            .chain(s.contracts.iter().map(|r| &r.id))
            .chain(s.modifiers.iter().map(|r| &r.id))
            .chain(s.events.iter().map(|r| &r.id))
            .collect();
        check(keys.into_iter().all(|k| key(k)), "invalid stable key")?;
        let country: BTreeSet<_> = s.countries.iter().collect();
        let region: BTreeMap<_, _> = s.regions.iter().map(|r| (&r.id, r)).collect();
        let mut picks = BTreeSet::new();
        for r in &s.regions {
            check(
                r.pick > 0 && r.pick <= 0xff_ffff && picks.insert(r.pick),
                "invalid or duplicate pick color",
            )?;
            check(r.repair_bp <= 10000, "repair ratio exceeds 100%")?;
            for (field, id) in [("owner", &r.owner), ("controller", &r.controller)] {
                if !country.contains(id) {
                    return Err(format!(
                        "unknown country reference {id} in regions/{}/{field}",
                        r.id
                    ));
                }
            }
        }
        let mut lanes = BTreeSet::new();
        for l in &s.lanes {
            check(
                region.contains_key(&l.from) && region.contains_key(&l.to) && l.from != l.to,
                "invalid lane endpoints",
            )?;
            check(
                s.resources.contains(&l.resource) && l.travel_days > 0 && l.travel_days <= s.days,
                "invalid lane resource or duration",
            )?;
            check(
                l.capacity <= l.max_capacity && l.max_capacity > 0,
                "invalid lane capacity",
            )?;
            check(
                lanes.insert((&l.from, &l.to, &l.resource)),
                "duplicate lane",
            )?;
        }
        let mut cells = BTreeSet::new();
        for c in &s.cells {
            check(
                region.contains_key(&c.region) && s.resources.contains(&c.resource),
                "unknown cell reference",
            )?;
            check(
                cells.insert((&c.region, &c.resource)),
                "duplicate economy cell",
            )?;
        }
        for c in &s.contracts {
            check(
                country.contains(&c.supplier) && country.contains(&c.recipient),
                "unknown contract party",
            )?;
            check(
                c.from != c.to
                    && region.contains_key(&c.from)
                    && region.contains_key(&c.to)
                    && s.resources.contains(&c.resource)
                    && (lanes.contains(&(&c.from, &c.to, &c.resource))
                        || network.is_some_and(|f| f.terms.contains_key(&c.id))),
                "contract lane missing",
            )?;
            check(
                c.quantity > 0 && c.due_day > 0 && c.due_day <= s.days,
                "invalid contract amount or deadline",
            )?;
            check(
                region[&c.from].controller == c.supplier && region[&c.to].controller == c.recipient,
                "contract control mismatch",
            )?;
        }
        for m in &s.modifiers {
            check(
                m.phase == "production.plan" && m.modifier.field == "output",
                "unsupported rule operation",
            )?;
            check(
                s.resources.contains(&m.target.resource),
                "unknown modifier resource",
            )?;
            check(
                m.when.campaign_day.min > 0 && m.when.campaign_day.min <= m.when.campaign_day.max,
                "inverted modifier range",
            )?;
            check(
                (-10000..=1000000).contains(&m.modifier.add_basis_points),
                "modifier out of range",
            )?;
        }
        for e in &s.events {
            check(
                e.day > 0 && e.day <= s.days && e.extra_need > 0,
                "invalid event",
            )?;
            check(
                region.contains_key(&e.region) && s.resources.contains(&e.resource),
                "unknown event reference",
            )?;
        }
        let mut seqs = BTreeSet::new();
        for c in &commands {
            check(
                c.seq > 0 && seqs.insert(c.seq),
                "duplicate or zero command sequence",
            )?;
            check(
                c.op == "set_repair" && c.value_bp <= 10000 && c.tick < u64::from(s.days) * 24,
                "invalid command",
            )?;
            check(
                country.contains(&c.actor) && region.contains_key(&c.region),
                "unknown command target",
            )?;
            check(
                region[&c.region].controller == c.actor,
                "command not authorized",
            )?;
        }
        s.countries.sort();
        s.resources.sort();
        s.regions.sort_by(|a, b| a.id.cmp(&b.id));
        s.contracts.sort_by(|a, b| a.id.cmp(&b.id));
        s.events.sort_by(|a, b| a.id.cmp(&b.id));
        s.modifiers.sort_by(|a, b| a.id.cmp(&b.id));
        s.cells
            .sort_by(|a, b| (&a.region, &a.resource).cmp(&(&b.region, &b.resource)));
        s.lanes
            .sort_by(|a, b| (&a.from, &a.to, &a.resource).cmp(&(&b.from, &b.to, &b.resource)));
        commands.sort_by_key(|c| (c.tick, c.seq));
        Ok(Self {
            scenario: s,
            commands,
            extensions: Extensions::default(),
            profile: Profile::default(),
            geography: None,
            army: None,
            battle: None,
            technology: None,
            joint: None,
            diplomacy: None,
        })
    }
}

pub fn read_fixture(path: &Path) -> Result<(Validated, Vec<DayResult>)> {
    let f: Fixture = json_file(path)?;
    if f.format != 1 {
        return Err("unsupported fixture version".into());
    }
    Ok((Validated::new(f.scenario, f.commands)?, f.expected))
}

fn json_file<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let s = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&s).map_err(|e| format!("{}: {e}", path.display()))
}

mod bundle;
pub use bundle::Content;
mod packs;
pub use packs::*;
mod freight;
pub use freight::*;
mod rules;
pub use rules::*;
mod engineering;
pub use engineering::*;
mod population;
pub use population::*;
mod economy;
pub use economy::*;
pub mod campaign;
mod extensions;
pub use extensions::*;

pub fn date_at(start: &str, offset: u32) -> Result<String> {
    fn leap(y: u32) -> bool {
        y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400))
    }
    fn days(y: u32, m: u32) -> u32 {
        match m {
            2 => {
                if leap(y) {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            _ => 0,
        }
    }
    let v: Vec<_> = start.split('-').collect();
    if v.len() != 3 || v[0].len() != 4 || v[1].len() != 2 || v[2].len() != 2 {
        return Err("invalid date".into());
    }
    let mut y = v[0].parse::<u32>().map_err(|_| "invalid year")?;
    let mut m = v[1].parse::<u32>().map_err(|_| "invalid month")?;
    let mut d = v[2].parse::<u32>().map_err(|_| "invalid day")?;
    if y == 0 || m == 0 || m > 12 || d == 0 || d > days(y, m) {
        return Err("invalid calendar date".into());
    }
    for _ in 0..offset {
        d += 1;
        if d > days(y, m) {
            d = 1;
            m += 1;
            if m > 12 {
                m = 1;
                y += 1;
            }
        }
        if y > 9999 {
            return Err("calendar overflow".into());
        }
    }
    Ok(format!("{y:04}-{m:02}-{d:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leap_days() {
        assert_eq!(date_at("1936-02-28", 1).unwrap(), "1936-02-29");
        assert_eq!(date_at("1900-02-28", 1).unwrap(), "1900-03-01");
        assert!(date_at("1939-02-29", 0).is_err());
    }
}
