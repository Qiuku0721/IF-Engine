use super::{Engine, State};
use game_content::{LockedPack, Result, Validated, check_lock};
use serde::{Deserialize, Serialize};

const EXTENDED: &str = "rules-v1.0/campaign-18";
fn extended(c: &Validated) -> bool {
    c.extensions()
        .campaign
        .as_ref()
        .is_some_and(|b| b.extended())
}
const CAMPAIGN: &str = "rules-v1.0/campaign-17";
const MOD: &str = "rules-v1.0/mod-16";
fn has_library(c: &Validated) -> bool {
    c.extensions()
        .rules
        .as_ref()
        .is_some_and(|b| b.library.is_some())
}

const PREVIOUS: &str = "rules-v1.0/industry-1";
const AI: &str = "rules-v1.0/ai-14";
const INTEGRATED: &str = "rules-v1.0/integrated-15";
const DIPLOMACY: &str = "rules-v1.0/diplomacy-13";
const JOINT: &str = "rules-v1.0/joint-12";
const TECH: &str = "rules-v1.0/technology-11";
const BATTLE: &str = "rules-v1.0/land-10";
const ARMY: &str = "rules-v1.0/army-9";
const POLITICS: &str = "rules-v1.0/politics-8";
const EVENTS: &str = "rules-v1.0/events-7";
const ENGINEERING: &str = "rules-v1.0/engineering-6";
const POPULATION: &str = "rules-v1.0/population-5";
const FREIGHT: &str = "rules-v1.0/freight-4";
const FACTORY: &str = "rules-v1.0/factory-3";
const CURRENT: &str = "rules-v1.0/government-2";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveInfo {
    pub format: u32,
    pub rules: String,
    pub next_tick: u64,
    pub seed: u64,
    pub packs: Vec<LockedPack>,
    pub countries: Vec<String>,
    pub regions: Vec<String>,
    pub units: Vec<String>,
    pub parties: Vec<String>,
    pub contracts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<String>,
}

impl SaveInfo {
    fn new(c: &Validated, state: &State) -> Self {
        let s = c.scenario();
        Self {
            events: c.extensions().rules.as_ref().map_or_else(Vec::new, |r| {
                r.events.iter().map(|e| e.id.clone()).collect()
            }),
            projects: c
                .extensions()
                .engineering
                .as_ref()
                .map_or_else(Vec::new, |w| {
                    w.projects.iter().map(|p| p.id.clone()).collect()
                }),
            routes: c
                .extensions()
                .freight
                .as_ref()
                .map_or_else(Vec::new, |n| n.edges.iter().map(|e| e.id.clone()).collect()),
            format: if extended(c) {
                18
            } else if state.campaign.is_some() {
                17
            } else if has_library(c) {
                16
            } else if c.army().is_some() && c.extensions().population.is_some() {
                15
            } else if state.controllers.is_some() {
                14
            } else if c.diplomacy().is_some() {
                13
            } else if c.joint().is_some() {
                12
            } else if c.technology().is_some() {
                11
            } else if c.battle().is_some() {
                10
            } else if c.army().is_some() {
                9
            } else if c.extensions().politics.is_some() {
                8
            } else if c.extensions().rules.is_some() {
                7
            } else if c.extensions().engineering.is_some() {
                6
            } else if c.extensions().population.is_some() {
                5
            } else if c.extensions().freight.is_some() {
                4
            } else if c.extensions().economy.is_some() {
                3
            } else {
                2
            },
            rules: if extended(c) {
                EXTENDED
            } else if state.campaign.is_some() {
                CAMPAIGN
            } else if has_library(c) {
                MOD
            } else if c.army().is_some() && c.extensions().population.is_some() {
                INTEGRATED
            } else if state.controllers.is_some() {
                AI
            } else if c.diplomacy().is_some() {
                DIPLOMACY
            } else if c.joint().is_some() {
                JOINT
            } else if c.technology().is_some() {
                TECH
            } else if c.battle().is_some() {
                BATTLE
            } else if c.army().is_some() {
                ARMY
            } else if c.extensions().politics.is_some() {
                POLITICS
            } else if c.extensions().rules.is_some() {
                EVENTS
            } else if c.extensions().engineering.is_some() {
                ENGINEERING
            } else if c.extensions().population.is_some() {
                POPULATION
            } else if c.extensions().freight.is_some() {
                FREIGHT
            } else if c.extensions().economy.is_some() {
                FACTORY
            } else {
                CURRENT
            }
            .into(),
            resources: if c.extensions().economy.is_some() {
                s.resources.clone()
            } else {
                vec![]
            },
            lines: c
                .extensions()
                .economy
                .as_ref()
                .map_or_else(Vec::new, |e| e.lines.iter().map(|l| l.id.clone()).collect()),
            next_tick: state.next_tick,
            seed: s.seed,
            packs: c.profile().packs.clone(),
            countries: s.countries.clone(),
            regions: s.regions.iter().map(|r| r.id.clone()).collect(),
            units: c.extensions().units.iter().map(|u| u.id.clone()).collect(),
            parties: c
                .extensions()
                .parties
                .iter()
                .map(|p| p.id.clone())
                .collect(),
            contracts: s.contracts.iter().map(|o| o.id.clone()).collect(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    version: String,
    content_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    info: Option<SaveInfo>,
    state: State,
    checksum: String,
}

fn hash(data: &impl Serialize) -> Result<String> {
    Ok(
        blake3::hash(&serde_json::to_vec(data).map_err(|e| e.to_string())?)
            .to_hex()
            .to_string(),
    )
}

impl Save {
    fn checksum(&self) -> Result<String> {
        if self.version == PREVIOUS {
            hash(&self.state)
        } else {
            hash(&(&self.version, &self.content_digest, &self.info, &self.state))
        }
    }
    fn read(json: &str) -> Result<Self> {
        let save: Self =
            serde_json::from_str(json).map_err(|e| format!("cannot decode save: {e}"))?;
        if matches!(save.version.as_str(), CAMPAIGN | EXTENDED) != save.state.campaign.is_some()
            || (!save.state.pledges.is_empty() && save.version != EXTENDED)
        {
            return Err("inconsistent campaign ledger".into());
        }
        let integrated = save.state.army.is_some() && save.state.people.is_some();
        if !matches!(save.version.as_str(), MOD | CAMPAIGN | EXTENDED)
            && (save.version == INTEGRATED) != integrated
        {
            return Err("inconsistent integrated roster".into());
        }
        if !matches!(save.version.as_str(), MOD | CAMPAIGN | EXTENDED)
            && !integrated
            && (save.version == AI) != save.state.controllers.is_some()
        {
            return Err("inconsistent controller state".into());
        }
        if !matches!(save.version.as_str(), MOD | CAMPAIGN | EXTENDED)
            && !integrated
            && save.version != AI
            && (save.version == DIPLOMACY) != save.state.diplomacy.is_some()
        {
            return Err("inconsistent diplomatic state".into());
        }
        if !matches!(save.version.as_str(), MOD | CAMPAIGN | EXTENDED)
            && !integrated
            && save.version != AI
            && save.version != DIPLOMACY
            && ((save.version == JOINT) != save.state.joint.is_some()
                || (save.version == JOINT || save.version == TECH)
                    != save.state.technology.is_some())
        {
            return Err("inconsistent technology save version".into());
        }
        if !matches!(save.version.as_str(), MOD | CAMPAIGN | EXTENDED)
            && !integrated
            && save.version != AI
            && save.version != DIPLOMACY
            && save.version != JOINT
            && save.version != TECH
            && ((save.version == BATTLE)
                != save.state.army.as_ref().is_some_and(|a| a.has_battle())
                || (save.version == ARMY || save.version == BATTLE) != save.state.army.is_some())
        {
            return Err("inconsistent army save version".into());
        }
        match (&*save.version, &save.info) {
            (EXTENDED, Some(info)) if info.format == 18 && info.rules == EXTENDED => {}
            (CAMPAIGN, Some(info)) if info.format == 17 && info.rules == CAMPAIGN => {}
            (MOD, Some(info))
                if info.format == 16 && info.rules == MOD && save.state.rules.is_some() => {}
            (PREVIOUS, None) if save.state.admin.is_empty() => {}
            (INTEGRATED, Some(info))
                if info.format == 15
                    && info.rules == INTEGRATED
                    && save.state.accounts.is_some() => {}
            (AI, Some(info)) if info.format == 14 && info.rules == AI => {}
            (DIPLOMACY, Some(info))
                if info.format == 13
                    && info.rules == DIPLOMACY
                    && save.state.army.as_ref().is_some_and(|a| a.has_battle()) => {}
            (JOINT, Some(info))
                if info.format == 12
                    && info.rules == JOINT
                    && save.state.works.is_some()
                    && save.state.transport.is_some()
                    && save.state.army.as_ref().is_some_and(|a| a.has_battle()) => {}
            (TECH, Some(info))
                if info.format == 11 && info.rules == TECH && save.state.accounts.is_some() => {}
            (BATTLE, Some(info)) if info.format == 10 && info.rules == BATTLE => {}
            (ARMY, Some(info))
                if info.format == 9 && info.rules == ARMY && save.state.army.is_some() => {}
            (POLITICS, Some(info))
                if info.format == 8 && info.rules == POLITICS && !save.state.admin.is_empty() => {}
            (EVENTS, Some(info))
                if info.format == 7 && info.rules == EVENTS && save.state.rules.is_some() => {}
            (ENGINEERING, Some(info))
                if info.format == 6
                    && info.rules == ENGINEERING
                    && save.state.works.is_some()
                    && save.state.accounts.is_some() => {}
            (POPULATION, Some(info))
                if info.format == 5
                    && info.rules == POPULATION
                    && save.state.people.is_some()
                    && save.state.accounts.is_some() => {}
            (FREIGHT, Some(info))
                if info.format == 4
                    && info.rules == FREIGHT
                    && save.state.transport.is_some()
                    && save.state.accounts.is_some()
                    && !save.state.admin.is_empty() => {}
            (FACTORY, Some(info))
                if info.format == 3
                    && info.rules == FACTORY
                    && save.state.accounts.is_some()
                    && !save.state.admin.is_empty() => {}
            (CURRENT, Some(info))
                if info.format == 2 && info.rules == CURRENT && !save.state.admin.is_empty() => {}
            _ => {
                return Err(format!(
                    "unsupported or inconsistent save version {}",
                    save.version
                ));
            }
        }
        if save.checksum != save.checksum()? {
            return Err("save checksum mismatch, try a backup".into());
        }
        Ok(save)
    }
}

impl Engine {
    pub fn rules_capability(c: &Validated) -> &'static str {
        if extended(c) {
            return EXTENDED;
        }
        if c.extensions().campaign.is_some() {
            return CAMPAIGN;
        }
        if has_library(c) {
            return MOD;
        }
        if c.army().is_some() && c.extensions().population.is_some() {
            INTEGRATED
        } else {
            AI
        }
    }
    fn version(&self) -> &'static str {
        if extended(&self.content) {
            return EXTENDED;
        }
        if self.state.campaign.is_some() {
            return CAMPAIGN;
        }
        if has_library(&self.content) {
            return MOD;
        }
        if self.state.army.is_some() && self.state.people.is_some() {
            INTEGRATED
        } else if self.state.controllers.is_some() {
            AI
        } else if self.content.diplomacy().is_some() {
            DIPLOMACY
        } else if self.content.joint().is_some() {
            JOINT
        } else if self.content.technology().is_some() {
            TECH
        } else if self.content.battle().is_some() {
            BATTLE
        } else if self.state.army.is_some() {
            ARMY
        } else if self.content.extensions().politics.is_some() {
            POLITICS
        } else if self.state.rules.is_some() {
            EVENTS
        } else if self.state.works.is_some() {
            ENGINEERING
        } else if self.state.people.is_some() {
            POPULATION
        } else if self.state.transport.is_some() {
            FREIGHT
        } else if self.state.accounts.is_some() {
            FACTORY
        } else {
            CURRENT
        }
    }
    pub fn state_digest(&self) -> Result<String> {
        hash(&(
            self.version(),
            self.content.digest(),
            &self.content.profile().packs,
            &self.state,
        ))
    }
    pub fn save_json(&self) -> Result<String> {
        self.state.validate(&self.content)?;
        let mut save = Save {
            version: self.version().into(),
            content_digest: self.content.digest(),
            info: Some(SaveInfo::new(&self.content, &self.state)),
            state: self.state.clone(),
            checksum: String::new(),
        };
        save.checksum = save.checksum()?;
        serde_json::to_string(&save).map_err(|e| e.to_string())
    }

    /// Inspect an intact header without executing a pack. V1 had no profile.
    pub fn inspect_json(json: &str) -> Result<Option<SaveInfo>> {
        Ok(Save::read(json)?.info)
    }

    pub fn restore_json(content: Validated, json: &str) -> Result<Self> {
        let mut save = Save::read(json)?;
        let mut engine = Self::new(content)?;
        if let Some(info) = &save.info {
            check_lock(&info.packs, &engine.content.profile().packs)?;
            if *info != SaveInfo::new(&engine.content, &save.state) {
                return Err("seed, time or stable object map mismatch".into());
            }
        }
        if save.content_digest != engine.content.digest() {
            return Err("scenario digest mismatch, restore the original content".into());
        }
        if save.version == PREVIOUS {
            // Old files have no extension balances. Do not manufacture new assets.
            if !engine.content.extensions().is_empty() {
                return Err("old saves cannot introduce extensions".into());
            }
            let mut admin = engine.state.admin;
            admin.cash.resize(save.state.governments.len(), 0);
            for holding in &mut admin.holdings {
                for id in [&mut holding.supplier, &mut holding.recipient] {
                    id.generation = save
                        .state
                        .governments
                        .get(id.slot as usize)
                        .ok_or("missing historical government")?
                        .generation;
                }
            }
            save.state.admin = admin;
        }
        save.state.validate(&engine.content)?;
        engine.state = save.state;
        Ok(engine)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hourly::{SeatId, Transition};
    use std::path::Path;
    #[test]
    fn pledge_timeline_and_combined_score_are_checked_after_checksum() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.compact");
        let c = game_content::load_packs(&[path]).unwrap();
        let mut engine = Engine::new(c.clone()).unwrap();
        for _ in 0..120 {
            engine.step(&[], None).unwrap();
        }
        let raw = engine.save_json().unwrap();
        for (key, value) in [
            ("/state/pledges/0/sent", 61),
            ("/state/pledges/0/received", 60),
            ("/state/pledges/1/sent", 20),
            ("/state/campaign/0/0", 3),
            ("/state/campaign/1/0", 60),
        ] {
            let mut data: serde_json::Value = serde_json::from_str(&raw).unwrap();
            *data.pointer_mut(key).unwrap() = value.into();
            let mut save: Save = serde_json::from_value(data).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{key}"
            );
        }
    }
    #[test]
    fn corridor_rejects_unearned_work_and_unbalanced_shipments() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/world.relief");
        let c = game_content::load_packs(&[p]).unwrap();
        let engine = Engine::new(c.clone()).unwrap();
        for key in [
            "foreign",
            "local",
            "delivered",
            "transit",
            "dispatched",
            "last_arrival",
            "completed",
        ] {
            let mut data: serde_json::Value =
                serde_json::from_str(&engine.save_json().unwrap()).unwrap();
            data["state"]["relief"][key] = 1.into();
            let mut save: Save = serde_json::from_value(data).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{key}"
            );
        }
    }

    #[test]
    fn library_restore_rejects_rehashed_state_sources_receipts_and_duplicate_modifiers() {
        use serde_json::json;
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = game_content::load_packs(
            &[
                "sample.joint",
                "sample.joint/population.toml",
                "sample.diplomacy",
                "sample.balance",
                "sample.foundry",
                "sample.relief",
            ]
            .map(|n| p.join(n)),
        )
        .unwrap();
        let mut e = Engine::new(c.clone()).unwrap();
        e.step(&[], None).unwrap();
        e.step_event(
            SeatId(0),
            crate::hourly::ChooseEvent {
                government: e.view(SeatId(0)).unwrap().government,
                instance: 1,
                option: 0,
                request: 1,
            },
        )
        .unwrap();
        while e.next_tick() < 24 {
            e.step(&[], None).unwrap();
        }
        let clean: serde_json::Value = serde_json::from_str(&e.save_json().unwrap()).unwrap();
        let m = &clean["state"]["rules"]["modifiers"][0];
        for (path, bad) in [
            (
                "/rules/region_state/sample.relief:route/demo:west",
                json!(2),
            ),
            (
                "/rules/records/1/source/paths/1/0",
                json!("sample.relief:reserve"),
            ),
            (
                "/rules/records/1/source/option",
                json!("sample.relief:save"),
            ),
            ("/rules/modifiers", json!([m, m])),
            ("/rules/modifiers", json!([])),
            ("/rules/modifiers/0/origin/1", json!(0)),
            ("/rules/history/0", json!({})),
            ("/rules/queue/0/due", json!(999)),
            (
                "/accounts/sites/3/last/flows/demo:food/rule_output/uncapped",
                json!(10),
            ),
            (
                "/accounts/sites/3/last/flows/demo:food/rule_output/sources",
                json!([[1, 3]]),
            ),
        ] {
            let mut value = clean.clone();
            *value["state"].pointer_mut(path).unwrap() = bad;
            let mut save: Save = serde_json::from_value(value).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{path}"
            );
        }
    }

    #[test]
    fn integrated_home_cohorts_reject_rehashed_duplicates_and_missing_losses() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.joint");
        let c = game_content::map::compile_file(&p.join("map.json"), "1939-09-01", 4, None)
            .unwrap()
            .with_joint_population(
                game_content::joint::JointPack::load(&p.join("joint.json")).unwrap(),
                Some(
                    serde_json::from_slice(&std::fs::read(p.join("population.json")).unwrap())
                        .unwrap(),
                ),
            )
            .unwrap()
            .opening;
        let mut e = Engine::new(c.clone()).unwrap();
        e.step_joint(
            SeatId(0),
            crate::hourly::SetJoint {
                request: 1,
                government: e.view(SeatId(0)).unwrap().government,
                order: serde_json::from_slice(&std::fs::read(p.join("landing.json")).unwrap())
                    .unwrap(),
            },
        )
        .unwrap();
        for _ in 1..24 {
            e.step(&[], None).unwrap();
        }
        let clean = e.save_json().unwrap();
        assert!(e.population_audit().unwrap().military_deaths > 0);
        for (path, bad) in [
            ("/people/mobilized/3", serde_json::json!(0)),
            ("/people/personnel", serde_json::json!([600, 1000, 900])),
            ("/people/ledger/4", serde_json::json!(0)),
            ("/people/regions/0/ages/1", serde_json::json!(2501)),
            ("/people", serde_json::Value::Null),
        ] {
            let mut value: serde_json::Value = serde_json::from_str(&clean).unwrap();
            *value["state"].pointer_mut(path).unwrap() = bad;
            let mut save: Save = serde_json::from_value(value).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{path}"
            );
        }
    }
    #[test]
    fn controllers_reject_forged_authority_receipts_and_plans_after_rehash() {
        use crate::hourly::{ControlOrder, Mandate, SetControl};
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.joint");
        let c = game_content::map::compile_file(&p.join("map.json"), "1939-09-01", 4, None)
            .unwrap()
            .with_joint(game_content::joint::JointPack::load(&p.join("joint.json")).unwrap())
            .unwrap()
            .opening;
        let mut e = Engine::new(c.clone()).unwrap();
        let seat = SeatId(0);
        let order = ControlOrder::National(Mandate {
            production_limit: Some(4),
            ..Default::default()
        });
        e.step_control(
            seat,
            SetControl {
                request: 1,
                government: e.view(seat).unwrap().government,
                order,
            },
        )
        .unwrap();
        for (path, value) in [
            ("/pending", 0),
            ("/history/1/0/government/generation", 2),
            ("/plan/budget/production_limit", 5),
            ("/plan/goal/region", 99),
            ("/plan/tick", 100),
            ("/history/1/1/tick", 1),
            ("/recent/0/receipt/request", 1),
            ("/active", 2),
        ] {
            if path.starts_with("/recent") {
                e.step(&[], None).unwrap();
            }
            let mut json: serde_json::Value =
                serde_json::from_str(&e.save_json().unwrap()).unwrap();
            *json["state"]["controllers"][0].pointer_mut(path).unwrap() = value.into();
            let mut save: Save = serde_json::from_value(json).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{path}"
            );
        }
    }
    #[test]
    fn diplomacy_rejects_forged_signatures_titles_and_debts_with_valid_checksum() {
        use crate::hourly::{
            Decision,
            DiplomaticOrder::*,
            SetDiplomacy,
            diplomacy::{Clause, Terms},
        };
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.joint");
        let c = game_content::map::compile_file(&dir.join("map.json"), "1939-09-01", 4, None)
            .unwrap()
            .with_joint(game_content::joint::JointPack::load(&dir.join("joint.json")).unwrap())
            .unwrap()
            .with_diplomacy(game_content::diplomacy::DiplomacyBook {
                opening_goal: None,
                require_transit: true,
                require_licenses: true,
            })
            .unwrap()
            .opening;
        let mut e = Engine::new(c.clone()).unwrap();
        let a = SeatId(0);
        let b = SeatId(1);
        let mut issue = |s, order| {
            let r = e
                .step_diplomacy(
                    s,
                    SetDiplomacy {
                        request: e.next_request(s).unwrap(),
                        government: e.view(s).unwrap().government,
                        order,
                    },
                )
                .unwrap();
            assert_eq!(r.decision, Decision::Applied);
            e.diplomacy_view(a).unwrap().unwrap().treaties[0]
                .digest
                .clone()
        };
        let digest = issue(
            a,
            Draft(Terms {
                parties: (0..2)
                    .map(|slot| crate::hourly::GovernmentId {
                        slot,
                        generation: 1,
                    })
                    .collect(),
                public: false,
                deadline: 24,
                until: None,
                clauses: vec![Clause::Payment {
                    payer: 0,
                    payee: 1,
                    total: 100,
                    installment: 50,
                    period: 24,
                }],
            }),
        );
        issue(
            a,
            Propose {
                revision: 1,
                digest: digest.clone(),
            },
        );
        issue(
            b,
            Approve {
                revision: 1,
                digest,
            },
        );
        e.step(&[], None).unwrap();
        let json = e.save_json().unwrap();
        for (key, value) in [
            ("owners/0", 0),
            ("treaties/0/signatures/1/seat", 0),
            ("treaties/0/effective", 1),
            ("debts/0/paid", 99),
            ("payments/0/amount", 90),
            ("history/0/1/1/tick", 30),
        ] {
            let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
            *v.pointer_mut(&format!("/state/diplomacy/{key}")).unwrap() = serde_json::json!(value);
            let mut forged: Save = serde_json::from_value(v).unwrap();
            forged.checksum = forged.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&forged).unwrap()).is_err(),
                "{key}"
            );
        }
    }
    #[test]
    fn joint_rejects_invalid_fuel_tracks_damage_routes_and_landing_state() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.joint");
        let c = game_content::map::compile_file(&dir.join("map.json"), "1939-09-01", 4, None)
            .unwrap()
            .with_joint(game_content::joint::JointPack::load(&dir.join("joint.json")).unwrap())
            .unwrap()
            .opening;
        let mut e = Engine::new(c.clone()).unwrap();
        for (s, name) in [(SeatId(0), "landing"), (SeatId(1), "patrol")] {
            let order = serde_json::from_str(
                &std::fs::read_to_string(dir.join(format!("{name}.json"))).unwrap(),
            )
            .unwrap();
            let cmd = crate::hourly::SetJoint {
                government: e.view(s).unwrap().government,
                request: 1,
                order,
            };
            assert_eq!(
                e.step_joint(s, cmd).unwrap().decision,
                crate::hourly::Decision::Applied
            );
        }
        for tick in 3..=7 {
            e.step(&[], None).unwrap();
            let checks: &[(&str, u64)] = match tick {
                4 => &[
                    ("missions/1/fuel", 1),
                    ("missions/1/burn", 0),
                    ("missions/1/passenger", 900),
                    ("missions/1/launch", 99),
                    ("missions/1/group/0/launched", 200),
                    ("history/0/1/1/tick", 1),
                    ("groups/demo:a_transport/dead", 10),
                    ("groups/demo:a_transport/damage", 500),
                ],
                7 => &[
                    ("tracks/0/expires", 700),
                    ("groups/demo:b_fighter/count", 500),
                ],
                _ => continue,
            };
            let json = e.save_json().unwrap();
            for (path, n) in checks {
                let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
                *v.pointer_mut(&format!("/state/joint/{path}")).unwrap() = serde_json::json!(n);
                let mut forged: Save = serde_json::from_value(v).unwrap();
                forged.checksum = forged.checksum().unwrap();
                assert!(
                    Engine::restore_json(c.clone(), &serde_json::to_string(&forged).unwrap())
                        .is_err(),
                    "{path}"
                );
            }
        }
    }
    #[test]
    fn technology_rejects_forged_progress_tooling_shipments_and_stock() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea");
        let c = game_content::map::compile_file(&root.join("map.json"), "1939-09-01", 512, None)
            .unwrap()
            .with_battle(game_content::battle::BattlePack::load(&root.join("battle.json")).unwrap())
            .unwrap()
            .with_technology(
                game_content::technology::TechnologyPack::load(&root.join("technology.json"))
                    .unwrap(),
            )
            .unwrap()
            .opening;
        let mut e = Engine::new(c.clone()).unwrap();
        let seat = SeatId(2);
        for hour in 0..245 {
            if let Some(name) = match hour {
                120 => Some("pilot"),
                168 => Some("produce"),
                240 => Some("equip"),
                _ => None,
            } {
                let order = serde_json::from_str(
                    &std::fs::read_to_string(root.join(format!("{name}.json"))).unwrap(),
                )
                .unwrap();
                let cmd = crate::hourly::SetTechnology {
                    government: e.view(seat).unwrap().government,
                    request: e.next_request(seat).unwrap(),
                    order,
                };
                assert_eq!(
                    e.step_technology(seat, cmd).unwrap().decision,
                    crate::hourly::Decision::Applied
                );
            } else {
                e.step(&[], None).unwrap();
            }
        }
        let json = e.save_json().unwrap();
        for (path, n) in [
            ("governments/2/progress/ns:fieldwork/paid", 10),
            ("governments/2/invested", 1),
            ("governments/2/assigned/day", 0),
            ("governments/2/lines/ns:shop_arras/batches", 99),
            ("made/ns:field", 1000),
            ("shipments/0/path/0", 40),
            ("shipments/0/quantity", 170),
            ("shipments/0/ready", 246),
            ("history/2/3/1/tick", 1),
        ] {
            let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
            *value
                .pointer_mut(&format!("/state/technology/{path}"))
                .unwrap() = serde_json::json!(n);
            let mut save: Save = serde_json::from_value(value).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{path}"
            );
        }
    }
    #[test]
    fn combat_rejects_forged_losses_supplies_contacts_and_control() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea");
        let c = game_content::map::compile_file(&root.join("map.json"), "1939-09-01", 512, None)
            .unwrap()
            .with_battle(game_content::battle::BattlePack::load(&root.join("battle.json")).unwrap())
            .unwrap()
            .opening;
        let mut e = Engine::new(c.clone()).unwrap();
        let seat = SeatId(2);
        let cmd = crate::hourly::SetArmy {
            request: 1,
            government: e.view(seat).unwrap().government,
            order: serde_json::from_str(
                &std::fs::read_to_string(root.join("attack.json")).unwrap(),
            )
            .unwrap(),
        };
        e.step_army(seat, cmd).unwrap();
        for tick in 1..=24 {
            if [3, 10, 24].contains(&tick) {
                let original = e.save_json().unwrap();
                let probes: &[(&str, u64)] = match tick {
                    3 => &[
                        ("units/0/movement/progress", 999999),
                        ("units/0/movement/speed", 0),
                    ],
                    10 => &[
                        ("units/0/contact/committed", 90000),
                        ("units/0/contact/ready", 99),
                        ("units/0/loss/wounded", 0),
                        ("units/0/loss/dead", 999),
                        ("units/0/stores/0", 999),
                        ("units/0/trapped", 3),
                    ],
                    _ => &[
                        ("transit/0/unit", 999),
                        ("transit/0/goods/0", 999),
                        ("decisions/0/controller/slot", 1),
                        ("decisions/0/tick", 0),
                    ],
                };
                for (path, n) in probes {
                    let mut v: serde_json::Value = serde_json::from_str(&original).unwrap();
                    *v.pointer_mut(&format!("/state/army/battle/{path}"))
                        .unwrap() = serde_json::json!(n);
                    let mut save: Save = serde_json::from_value(v).unwrap();
                    save.checksum = save.checksum().unwrap();
                    assert!(
                        Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap())
                            .is_err(),
                        "{path}"
                    );
                }
            }
            e.step(&[], None).unwrap();
        }
    }
    #[test]
    fn army_rejects_invalid_snapshots_even_with_recomputed_checksum() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea");
        let c = game_content::map::compile_file(&root.join("map.json"), "1939-09-01", 128, None)
            .unwrap()
            .with_army(game_content::army::ArmyPack::load(&root.join("army.json")).unwrap())
            .unwrap()
            .opening;
        let mut engine = Engine::new(c.clone()).unwrap();
        let seat = SeatId(
            c.scenario()
                .countries
                .iter()
                .position(|k| k == "ns:gbr")
                .unwrap() as u32,
        );
        let cmd = crate::hourly::SetArmy {
            request: 1,
            government: engine.view(seat).unwrap().government,
            order: serde_json::from_str(&std::fs::read_to_string(root.join("march.json")).unwrap())
                .unwrap(),
        };
        engine.step_army(seat, cmd).unwrap();
        let original = engine.save_json().unwrap();
        for kind in [
            "position",
            "fatigue",
            "strength",
            "legs",
            "duplicate",
            "member",
            "request",
            "missing",
        ] {
            let mut v: serde_json::Value = serde_json::from_str(&original).unwrap();
            let a = &mut v["state"]["army"];
            match kind {
                "position" => a["roster"][0]["position"] = 99999.into(),
                "fatigue" => a["roster"][0]["fatigue"] = 10001.into(),
                "strength" => a["roster"][0]["personnel"] = 1.into(),
                "legs" => a["tasks"][0]["job"]["March"]["legs"][0]["arrive"] = 5.into(),
                "duplicate" => {
                    let t = a["tasks"][0].clone();
                    a["tasks"].as_array_mut().unwrap().push(t);
                }
                "member" => a["tasks"][0]["members"][0] = 99999.into(),
                "request" => a["history"][seat.0 as usize] = serde_json::json!({}),
                _ => v["state"]["army"] = serde_json::Value::Null,
            }
            let mut save: Save = serde_json::from_value(v).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{kind}"
            );
        }
    }
    #[test]
    fn declarative_rules_reject_forged_pending_variables_and_effect_history() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = game_content::load_packs(&[
            root.join("base"),
            root.join("sample.engineering"),
            root.join("sample.events"),
        ])
        .unwrap();
        let mut e = Engine::new(c.clone()).unwrap();
        e.step(&[], None).unwrap();
        let original = e.save_json().unwrap();
        for kind in [
            "variable", "pending", "expiry", "fires", "budget", "modifier", "instance", "effect",
        ] {
            let mut v: serde_json::Value = serde_json::from_str(&original).unwrap();
            let r = &mut v["state"]["rules"];
            match kind {
                "variable" => r["variables"]["sample.events:applied"] = serde_json::json!(900),
                "pending" => {
                    let p = r["pending"][0].clone();
                    r["pending"].as_array_mut().unwrap().push(p);
                }
                "expiry" => r["pending"][0]["expires"] = serde_json::json!(80),
                "fires" => r["states"][0]["fires"] = serde_json::json!(0),
                "budget" => r["narrative"][0]["used"] = serde_json::json!(0),
                "modifier" => r["modifiers"][0]["bp"] = serde_json::json!(90000),
                "instance" => r["next_instance"] = serde_json::json!(1),
                _ => r["records"][0]["effects"] = serde_json::json!([]),
            }
            let mut save: Save = serde_json::from_value(v).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{kind}"
            );
        }
    }
    #[test]
    fn engineering_assets_costs_and_progress_reject_forged_snapshots() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = game_content::load_packs(&[root.join("base"), root.join("sample.engineering")])
            .unwrap();
        let mut engine = Engine::new(c.clone()).unwrap();
        for _ in 0..72 {
            engine.step(&[], None).unwrap();
        }
        let original = engine.save_json().unwrap();
        for kind in [
            "machines",
            "progress",
            "credit",
            "materials",
            "recipe",
            "damage",
            "history",
        ] {
            let mut data: serde_json::Value = serde_json::from_str(&original).unwrap();
            let w = &mut data["state"]["works"];
            match kind {
                "machines" => w["sites"][0]["machines"] = serde_json::json!(100),
                "progress" => w["tasks"][0]["progress"] = serde_json::json!(39),
                "credit" => w["money"][0]["credit"] = serde_json::json!(100),
                "materials" => {
                    w["loose"][0]["sample.engineering:materials"] = serde_json::json!(100)
                }
                "recipe" => w["lines"][0]["recipe"] = serde_json::json!("sample.engineering:mill2"),
                "damage" => w["sites"][0]["damage"]["combat"] = serde_json::json!(1),
                _ => w["input_centi"]["sample.engineering:materials"] = serde_json::json!(0),
            }
            let mut save: Save = serde_json::from_value(data).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{kind}"
            );
        }
    }
    #[test]
    fn population_history_and_exclusive_groups_reject_forged_balances() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = game_content::load_packs(&[
            root.join("base"),
            root.join("sample.factory"),
            root.join("sample.population"),
            root.join("sample.freight"),
        ])
        .unwrap();
        let mut engine = Engine::new(c.clone()).unwrap();
        for _ in 0..48 {
            engine.step(&[], None).unwrap();
        }
        let original = engine.save_json().unwrap();
        for kind in [
            "ages",
            "personnel",
            "eligible",
            "satisfaction",
            "workforce",
            "transport",
            "ledger",
        ] {
            let mut v: serde_json::Value = serde_json::from_str(&original).unwrap();
            let p = &mut v["state"]["people"];
            match kind {
                "ages" => p["regions"][0]["ages"][1] = serde_json::json!(2100),
                "personnel" => p["personnel"][0] = serde_json::json!(40),
                "eligible" => p["regions"][0]["employed"][1] = serde_json::json!(3000),
                "satisfaction" => {
                    p["regions"][0]["needs"]["sample.factory:food"]["satisfaction_bp"] =
                        serde_json::json!(9999)
                }
                "workforce" => {
                    v["state"]["accounts"]["sites"][0]["last"]["workforce"] =
                        serde_json::json!([0, 0])
                }
                "transport" => v["state"]["transport"]["worked"]["1"] = serde_json::json!(900),
                _ => p["ledger"][0] = serde_json::json!(4600),
            }
            let mut save: Save = serde_json::from_value(v).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{kind}"
            );
        }
    }
    #[test]
    fn inconsistent_freight_clock_and_port_usage_cannot_be_restored() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = game_content::load_packs(&[
            root.join("base"),
            root.join("sample.factory"),
            root.join("sample.freight"),
        ])
        .unwrap();
        let mut engine = Engine::new(c.clone()).unwrap();
        for _ in 0..48 {
            engine.step(&[], None).unwrap();
        }
        let json = engine.save_json().unwrap();
        for corrupt in ["escrow", "arrival", "loaded"] {
            let mut data: serde_json::Value = serde_json::from_str(&json).unwrap();
            match corrupt {
                "escrow" => {
                    data["state"]["admin"]["holdings"]
                        .as_array_mut()
                        .unwrap()
                        .iter_mut()
                        .find(|h| h["contract"] == "sample.freight:a_food")
                        .unwrap()["escrow"] = serde_json::json!(15)
                }
                "loaded" => data["state"]["transport"]["loaded"]["1"] = serde_json::json!(11),
                _ => {
                    data["state"]["transport"]["cargo"]
                        .as_array_mut()
                        .unwrap()
                        .iter_mut()
                        .find(|b| b["location"].get("Moving").is_some())
                        .unwrap()["location"]["Moving"]["arrival"] = serde_json::json!(42)
                }
            }
            let mut save: Save = serde_json::from_value(data).unwrap();
            save.checksum = save.checksum().unwrap();
            assert!(
                Engine::restore_json(c.clone(), &serde_json::to_string(&save).unwrap()).is_err(),
                "{corrupt}"
            );
        }
    }
    #[test]
    fn rejects_an_inconsistent_ledger_even_with_recomputed_checksum() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c =
            game_content::load_packs(&[root.join("base"), root.join("sample.cabinet")]).unwrap();
        let engine = Engine::new(c.clone()).unwrap();
        let mut save = Save::read(&engine.save_json().unwrap()).unwrap();
        save.state.admin.cash[0] += 1;
        save.checksum = save.checksum().unwrap();
        assert!(
            Engine::restore_json(c, &serde_json::to_string(&save).unwrap())
                .err()
                .unwrap()
                .contains("treasury")
        );
    }
    #[test]
    fn migrate_original_industry_snapshot_before_succession() {
        let c = game_content::load_packs(&[
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/base")
        ])
        .unwrap();
        let mut old = Engine::new(c.clone()).unwrap();
        let g = old.view(SeatId(0)).unwrap().government;
        for _ in 0..23 {
            old.step(&[], None).unwrap();
        }
        old.step(&[], Some(Transition::Succeed(g))).unwrap();
        old.state.admin = Default::default();
        let json = serde_json::to_string(&Save {
            version: PREVIOUS.into(),
            content_digest: c.digest(),
            info: None,
            checksum: hash(&old.state).unwrap(),
            state: old.state,
        })
        .unwrap();
        assert!(!json.contains("admin"));
        let mut migrated = Engine::restore_json(c.clone(), &json).unwrap();
        migrated.step(&[], None).unwrap();
        let new = migrated.save_json().unwrap();
        assert_eq!(Engine::inspect_json(&new).unwrap().unwrap().format, 2);
        let reloaded = Engine::restore_json(c, &new).unwrap();
        assert_eq!(reloaded.view(SeatId(0)).unwrap().government.generation, 2);
    }
}
