use super::{Result, Scenario};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Initial political support for the adult population of every region.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Politics {
    pub parties: Vec<PoliticalParty>,
    pub regions: Vec<RegionalSupport>,
    pub laws: Vec<LawDefinition>,
    #[serde(default)]
    pub persons: Vec<PoliticalPerson>,
    #[serde(default)]
    pub appointments: Vec<InitialAppointment>,
    #[serde(default)]
    pub interest_groups: Vec<InterestGroup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LawGroup {
    EconomicManagement,
    Recruitment,
    DomesticSupply,
    LocalGovernance,
    TradeManagement,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LawDefinition {
    pub group: LawGroup,
    pub title: String,
    pub levels: [String; 3],
    pub initial_level: u8,
    #[serde(default)]
    pub renewal_window_days: u32,
    #[serde(default)]
    pub required_roles: Vec<CabinetRole>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CabinetRole {
    GovernmentCoordination,
    EconomyIndustry,
    ForeignAffairs,
    Military,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InterestGroup {
    pub id: String,
    pub country: String,
    pub name: String,
    #[serde(default)]
    pub ordinary_laws: Vec<LawGroup>,
    #[serde(default)]
    pub core_laws: Vec<LawGroup>,
    pub organization: u16,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PoliticalPerson {
    pub id: String,
    pub country: String,
    pub name: String,
    pub active_days: [u32; 2],
    pub roles: Vec<CabinetRole>,
    #[serde(default)]
    pub party: Option<String>,
    #[serde(default)]
    pub support_party: Option<String>,
    #[serde(default)]
    pub daily_support: u16,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InitialAppointment {
    pub country: String,
    pub role: CabinetRole,
    pub person: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PoliticalParty {
    pub id: String,
    pub country: String,
    pub name: String,
}

/// Exact shares sum to 1,000,000 together with the unaffiliated share.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RegionalSupport {
    pub region: String,
    #[serde(default)]
    pub shares: BTreeMap<String, u32>,
    pub unaffiliated: u32,
}

/// Initial ownership is always determined by the scenario, never by a client.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Extensions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<super::campaign::Campaign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<super::RuleBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub politics: Option<Politics>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engineering: Option<super::Engineering>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub population: Option<super::Population>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freight: Option<super::Freight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economy: Option<super::Economy>,
    pub funds: BTreeMap<String, u64>,
    pub adults: BTreeMap<String, u64>,
    pub units: Vec<Unit>,
    pub obligations: Vec<Obligation>,
    pub parties: Vec<Party>,
    pub triggers: Vec<Trigger>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub id: String,
    pub region: String,
    pub personnel: u64,
    pub equipment: u64,
    #[serde(default)]
    pub loyalty: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Obligation {
    pub contract: String,
    pub escrow: u64,
    pub in_transit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Party {
    pub id: String,
    pub country: String,
    pub capital: String,
    pub regions: Vec<String>,
    pub grievance: u16,
    pub organization: u16,
    pub armed_backing: u16,
    #[serde(default)]
    pub ordinary_laws: Vec<LawGroup>,
    #[serde(default)]
    pub core_laws: Vec<LawGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub id: String,
    pub day: u32,
    pub region: String,
    #[serde(default)]
    pub min_stock: u64,
    #[serde(default)]
    pub controller: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    pub effect: Effect,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    Transfer {
        to: String,
        amount: u64,
    },
    Production {
        basis_points: i64,
        days: u32,
        #[serde(default)]
        cap: Option<u64>,
    },
    Succession,
    Split {
        regions: Vec<String>,
        units: Vec<String>,
    },
}

impl Extensions {
    pub(crate) fn normalize(&mut self) {
        if let Some(r) = &mut self.rules {
            r.normalize();
        }
        if let Some(p) = &mut self.politics {
            p.parties.sort_by(|a, b| a.id.cmp(&b.id));
            p.regions.sort_by(|a, b| a.region.cmp(&b.region));
            p.laws.sort_by_key(|law| law.group);
            p.persons.sort_by(|a, b| a.id.cmp(&b.id));
            p.appointments.sort_by_key(|a| (a.country.clone(), a.role));
            p.interest_groups.sort_by(|a, b| a.id.cmp(&b.id));
        }
        if let Some(w) = &mut self.engineering {
            w.normalize();
        }
        if let Some(n) = &mut self.freight {
            n.normalize();
        }
        if let Some(e) = &mut self.economy {
            e.normalize();
        }
        self.units.sort_by(|a, b| a.id.cmp(&b.id));
        self.parties.sort_by(|a, b| a.id.cmp(&b.id));
        self.triggers
            .sort_by(|a, b| (&a.day, &a.id).cmp(&(&b.day, &b.id)));
        self.obligations.sort_by(|a, b| a.contract.cmp(&b.contract));
    }
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub(crate) fn check(&self, s: &Scenario) -> Result<()> {
        self.check_units(s, false)
    }
    pub(crate) fn check_units(&self, s: &Scenario, allow_empty_slots: bool) -> Result<()> {
        if let Some(c) = &self.campaign {
            c.check(s)?;
            if !c.pledges.is_empty() && self.economy.is_some() {
                return Err("pledges cannot bypass economy freight".into());
            }
        }
        if let Some(e) = &self.economy {
            e.check(s)?;
        } else if s.resources.len() != 1 {
            return Err("multiple resources require an economy definition".into());
        }
        if let Some(n) = &self.freight {
            n.check(s, self)?;
        }
        if let Some(p) = &self.population {
            p.check(s, self)?;
        }
        if let Some(w) = &self.engineering {
            w.check(s, self)?;
        }
        if let Some(r) = &self.rules {
            r.check(s, self)?;
        }
        if let Some(p) = &self.politics {
            p.check(s, self)?;
        }
        let region = |id: &str| s.regions.iter().find(|r| r.id == id);
        let country = |id: &String| s.countries.contains(id);
        if self.funds.keys().any(|id| !country(id))
            || self.adults.keys().any(|id| region(id).is_none())
        {
            return Err("unknown country or region in funds/adults".into());
        }
        if self.units.len() > u32::MAX as usize || self.parties.len() > u32::MAX as usize {
            return Err("too many units or parties".into());
        }
        for country in &s.countries {
            s.regions
                .iter()
                .filter(|r| &r.controller == country)
                .try_fold(0u64, |n, r| {
                    n.checked_add(self.adults.get(&r.id).copied().unwrap_or(0))
                        .ok_or("adult population overflow")
                })?;
        }
        let mut ids = BTreeSet::new();
        for id in self
            .units
            .iter()
            .map(|u| &u.id)
            .chain(self.parties.iter().map(|p| &p.id))
            .chain(self.triggers.iter().map(|t| &t.id))
        {
            if !super::packs::valid_key(id) || !ids.insert(id) {
                return Err(format!("invalid or duplicate extension id {id}"));
            }
        }
        for u in &self.units {
            if (u.personnel == 0 && (!allow_empty_slots || u.equipment != 0))
                || region(&u.region).is_none_or(|r| {
                    u.loyalty.as_ref().is_some_and(|id| {
                        id != "neutral"
                            && !self
                                .parties
                                .iter()
                                .any(|p| &p.id == id && p.country == r.controller)
                    })
                })
            {
                return Err(format!("invalid region, loyalty or personnel for {}", u.id));
            }
        }
        let mut held = BTreeSet::new();
        for o in &self.obligations {
            if !held.insert(&o.contract)
                || !s
                    .contracts
                    .iter()
                    .any(|c| c.id == o.contract && o.in_transit <= c.quantity)
            {
                return Err(format!("invalid contract holding {}", o.contract));
            }
        }
        let unique =
            |names: &Vec<String>| names.iter().collect::<BTreeSet<_>>().len() == names.len();
        for p in &self.parties {
            if !country(&p.country)
                || [p.grievance, p.organization, p.armed_backing]
                    .into_iter()
                    .any(|x| x > 100)
                || !unique(&p.regions)
                || p.ordinary_laws.iter().collect::<BTreeSet<_>>().len() != p.ordinary_laws.len()
                || p.core_laws.iter().collect::<BTreeSet<_>>().len() != p.core_laws.len()
                || p.ordinary_laws.iter().any(|g| p.core_laws.contains(g))
                || p.regions
                    .iter()
                    .chain([&p.capital])
                    .any(|id| region(id).is_none_or(|r| r.controller != p.country))
            {
                return Err(format!("invalid party {}", p.id));
            }
        }

        for t in &self.triggers {
            if t.after.as_ref().is_some_and(|id| {
                !self.triggers.iter().any(|prev| {
                    &prev.id == id
                        && prev.day < t.day
                        && prev.id.split_once(':').unwrap().0 == t.id.split_once(':').unwrap().0
                })
            }) {
                return Err(format!(
                    "{} requires an earlier event in the same package",
                    t.id
                ));
            }
            if t.day == 0
                || t.day > s.days
                || region(&t.region).is_none()
                || t.controller.as_ref().is_some_and(|id| !country(id))
            {
                return Err(format!("invalid trigger {}", t.id));
            }
            let valid = match &t.effect {
                Effect::Production {
                    basis_points, days, ..
                } => {
                    *days > 0
                        && days.checked_add(t.day).is_some()
                        && (-10000..=1000000).contains(basis_points)
                }
                Effect::Transfer { to, amount } => {
                    *amount > 0 && to != &t.region && region(to).is_some()
                }
                Effect::Succession => t.day < s.days,
                Effect::Split { regions, units } => {
                    t.day < s.days
                        && !regions.is_empty()
                        && unique(regions)
                        && unique(units)
                        && regions.iter().all(|id| region(id).is_some())
                        && units.iter().all(|id| {
                            self.units
                                .iter()
                                .any(|u| &u.id == id && u.loyalty.as_deref() != Some("neutral"))
                        })
                }
            };
            if !valid {
                return Err(format!("invalid effect on day {} in {}", t.day, t.id));
            }
        }
        Ok(())
    }
}

impl Politics {
    fn check(&self, scenario: &Scenario, extensions: &Extensions) -> Result<()> {
        if self.parties.is_empty()
            || self.regions.len() != scenario.regions.len()
            || self.laws.len() != 5
        {
            return Err("politics requires parties and one support row for every region".into());
        }
        let parties: BTreeMap<_, _> = self.parties.iter().map(|p| (&p.id, p)).collect();
        if parties.len() != self.parties.len() {
            return Err("duplicate political party id".into());
        }
        for party in &self.parties {
            if !super::packs::valid_key(&party.id)
                || !scenario.countries.contains(&party.country)
                || party.name.trim().is_empty()
            {
                return Err(format!("invalid political party {}", party.id));
            }
        }
        let person_map: BTreeMap<_, _> = self.persons.iter().map(|p| (&p.id, p)).collect();
        if person_map.len() != self.persons.len() {
            return Err("duplicate political person id".into());
        }
        for person in &self.persons {
            let roles: BTreeSet<_> = person.roles.iter().collect();
            if !super::packs::valid_key(&person.id)
                || !scenario.countries.contains(&person.country)
                || person.name.trim().is_empty()
                || person.active_days[0] == 0
                || person.active_days[0] > person.active_days[1]
                || person.active_days[1] > scenario.days
                || person.roles.is_empty()
                || roles.len() != person.roles.len()
                || person.daily_support > 200
                || person.party.as_ref().is_some_and(|id| {
                    !self
                        .parties
                        .iter()
                        .any(|p| &p.id == id && p.country == person.country)
                })
                || person.support_party.as_ref().is_some_and(|id| {
                    !self
                        .parties
                        .iter()
                        .any(|p| &p.id == id && p.country == person.country)
                })
                || (person.support_party.is_none() && person.daily_support > 0)
            {
                return Err(format!("invalid political person {}", person.id));
            }
        }
        let mut ap_keys = BTreeSet::new();
        let mut ap_people = BTreeSet::new();
        for ap in &self.appointments {
            let Some(person) = person_map.get(&ap.person) else {
                return Err(format!("unknown appointment person {}", ap.person));
            };
            if !scenario.countries.contains(&ap.country)
                || person.country != ap.country
                || !person.roles.contains(&ap.role)
                || person.active_days[0] > 1
                || person.active_days[1] < 1
                || !ap_keys.insert((ap.country.as_str(), ap.role))
                || !ap_people.insert(ap.person.as_str())
            {
                return Err(format!("invalid initial appointment {}", ap.person));
            }
        }
        let mut interest_ids = BTreeSet::new();
        for group in &self.interest_groups {
            if !super::packs::valid_key(&group.id)
                || !interest_ids.insert(&group.id)
                || !scenario.countries.contains(&group.country)
                || group.name.trim().is_empty()
                || group.organization > 100
                || group.ordinary_laws.iter().collect::<BTreeSet<_>>().len()
                    != group.ordinary_laws.len()
                || group.core_laws.iter().collect::<BTreeSet<_>>().len() != group.core_laws.len()
                || group
                    .ordinary_laws
                    .iter()
                    .any(|law| group.core_laws.contains(law))
            {
                return Err(format!("invalid interest group {}", group.id));
            }
        }
        let mut groups = BTreeSet::new();
        for law in &self.laws {
            if !groups.insert(law.group)
                || law.initial_level > 2
                || law.title.trim().is_empty()
                || law.renewal_window_days > 36500
                || law.required_roles.iter().collect::<BTreeSet<_>>().len()
                    != law.required_roles.len()
                || law.levels.iter().any(|level| level.trim().is_empty())
            {
                return Err("invalid or duplicate political law definition".into());
            }
        }
        let regions: BTreeMap<_, _> = scenario.regions.iter().map(|r| (&r.id, r)).collect();
        let mut seen_regions = BTreeSet::new();
        for row in &self.regions {
            let Some(region) = regions.get(&row.region) else {
                return Err(format!("unknown political support region {}", row.region));
            };
            if !seen_regions.insert(&row.region) {
                return Err(format!("duplicate political support region {}", row.region));
            }
            let mut total = u64::from(row.unaffiliated);
            for (id, amount) in &row.shares {
                let Some(party) = parties.get(id) else {
                    return Err(format!("unknown political party {id} in {}", row.region));
                };
                if party.country != region.owner {
                    return Err(format!(
                        "political party {id} does not belong to {}",
                        row.region
                    ));
                }
                total = total
                    .checked_add(u64::from(*amount))
                    .ok_or("political support overflow")?;
            }
            if total != 1_000_000 {
                return Err(format!(
                    "political support in {} must sum to 1000000",
                    row.region
                ));
            }
            let adults = extensions
                .population
                .as_ref()
                .and_then(|p| p.regions.get(&row.region))
                .map(|r| r.ages[1])
                .or_else(|| extensions.adults.get(&row.region).copied());
            if adults.is_none_or(|n| n == 0) {
                return Err(format!(
                    "politics requires adult population for {}",
                    row.region
                ));
            }
        }
        if seen_regions.len() != regions.len() {
            return Err("politics is missing regional support".into());
        }
        Ok(())
    }
}
