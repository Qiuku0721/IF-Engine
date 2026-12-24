//! Single-seat, request-driven local session for the industrial allocation demo.
pub mod room;
mod storage;
pub use game_content::EngineeringBudget;
use game_content::{Result, Validated, load_packs};
use game_sim::hourly::{
    ChooseEvent, Engine, SeatId, SetBudget, SetEngineering, SetPeople, SetRepair,
};
pub use game_sim::hourly::{
    Decision, EngineeringOrder, PeopleOrder, Policy, ProjectId, ProjectStage, Receipt, RegionId,
    RuleView, UnitId, View,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
    time::Duration,
};

fn seat_for(content: &Validated, country: &str) -> Result<SeatId> {
    if content.computer(country) {
        return Err("computer seat is reserved".into());
    }
    content
        .scenario()
        .countries
        .iter()
        .position(|key| key == country)
        .map(|i| SeatId(i as u32))
        .ok_or_else(|| format!("unknown country {country}"))
}

/// Validate the selected seat and snapshot before creating a renderer window.
pub fn campaign_tick(content: &Validated, path: &Path, country: &str, new: bool) -> Result<u64> {
    Ok(campaign_status(content, path, country, new)?.0)
}
pub fn campaign_status(
    content: &Validated,
    path: &Path,
    country: &str,
    new: bool,
) -> Result<(u64, usize)> {
    let seat = seat_for(content, country)?;
    if !new {
        let host = map_view::MapHost::open_campaign(content.clone(), country, Some(path))?;
        return Ok((host.tick(), host.pending()));
    }
    let engine = Engine::new(content.clone())?;
    let tick = engine.view(seat)?.next_tick;
    fs::create_dir(path.parent().ok_or("missing campaign directory")?)
        .map_err(|e| format!("cannot create campaign: {e}"))?;
    storage::save(&engine, path)?;
    Ok((tick, 0))
}

const LOCAL: SeatId = SeatId(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Repair(RegionId, u16),
    Budget(Policy),
    People(PeopleOrder),
    Engineering(EngineeringOrder),
    Event { instance: u64, option: u32 },
    CloseDay,
    Save,
    Load,
    LoadBackup,
    LoadAuto,
    ChooseSide(usize),
}

#[derive(Debug)]
pub struct Update {
    pub action: Action,
    pub result: Result<Option<Receipt>>,
    pub view: View,
}

struct Host {
    seat: SeatId,
    engine: Engine,
    content: Validated,
    save: PathBuf,
}

impl Host {
    fn perform(&mut self, action: Action) -> Result<Option<Receipt>> {
        if matches!(
            action,
            Action::Repair(..)
                | Action::Budget(_)
                | Action::People(_)
                | Action::Engineering(_)
                | Action::Event { .. }
                | Action::CloseDay
        ) && !self.engine.view(self.seat)?.authority.choices.is_empty()
        {
            return Err("choose a government first".into());
        }
        match action {
            Action::Event { instance, option } => {
                let cmd = ChooseEvent {
                    request: self.engine.next_request(self.seat)?,
                    government: self.engine.view(self.seat)?.government,
                    instance,
                    option,
                };
                let receipt = self.engine.step_event(self.seat, cmd)?;
                let view = self.engine.view(self.seat)?;
                if view.next_tick.is_multiple_of(24) || !view.authority.choices.is_empty() {
                    storage::save(&self.engine, &self.save.with_extension("auto.json"))?;
                }
                return Ok(Some(receipt));
            }
            Action::Engineering(order) => {
                let cmd = SetEngineering {
                    request: self.engine.next_request(self.seat)?,
                    government: self.engine.view(self.seat)?.government,
                    order,
                };
                let receipt = self.engine.step_engineering(self.seat, cmd)?;
                let view = self.engine.view(self.seat)?;
                if view.next_tick.is_multiple_of(24) || !view.authority.choices.is_empty() {
                    storage::save(&self.engine, &self.save.with_extension("auto.json"))?;
                }
                return Ok(Some(receipt));
            }
            Action::People(order) => {
                let cmd = SetPeople {
                    request: self.engine.next_request(self.seat)?,
                    government: self.engine.view(self.seat)?.government,
                    order,
                };
                let receipt = self.engine.step_people(self.seat, cmd)?;
                let view = self.engine.view(self.seat)?;
                if view.next_tick.is_multiple_of(24) || !view.authority.choices.is_empty() {
                    storage::save(&self.engine, &self.save.with_extension("auto.json"))?;
                }
                return Ok(Some(receipt));
            }
            Action::Budget(policy) => {
                let cmd = SetBudget {
                    request: self.engine.next_request(self.seat)?,
                    government: self.engine.view(self.seat)?.government,
                    policy,
                };
                let receipt = self.engine.step_budget(self.seat, cmd)?;
                if !self.engine.view(self.seat)?.authority.choices.is_empty() {
                    storage::save(&self.engine, &self.save.with_extension("auto.json"))?;
                }
                return Ok(Some(receipt));
            }
            Action::Repair(region, value_bp) => {
                let cmd = SetRepair {
                    request: self.engine.next_request(self.seat)?,
                    government: self.engine.view(self.seat)?.government,
                    region,
                    value_bp,
                };
                let receipt = self.engine.step(&[(self.seat, cmd)], None)?.last().copied();
                if !self.engine.view(self.seat)?.authority.choices.is_empty() {
                    storage::save(&self.engine, &self.save.with_extension("auto.json"))?;
                }
                return Ok(receipt);
            }
            Action::CloseDay => {
                let hours = 24 - self.engine.view(self.seat)?.next_tick % 24;
                for _ in 0..hours {
                    self.engine.step(&[], None)?;
                    if !self.engine.view(self.seat)?.authority.choices.is_empty() {
                        break;
                    }
                }
                storage::save(&self.engine, &self.save.with_extension("auto.json"))?;
            }
            Action::Save => storage::save(&self.engine, &self.save)?,
            Action::Load | Action::LoadBackup | Action::LoadAuto => {
                let path = match action {
                    Action::LoadBackup => self.save.with_extension("backup.json"),
                    Action::LoadAuto => self.save.with_extension("auto.json"),
                    _ => self.save.clone(),
                };
                self.engine = storage::load(&self.content, &path)?;
            }
            Action::ChooseSide(index) => {
                let view = self.engine.view(self.seat)?;
                let target = view
                    .authority
                    .choices
                    .get(index)
                    .ok_or("no pending side selection")?;
                self.engine.choose_side(self.seat, *target)?;
            }
        }
        Ok(None)
    }
}

/// One outstanding action per connection. No queue of commands can straddle
/// a load or authority change. Each reply replaces the entire previous view.
pub struct LocalSession {
    actions: SyncSender<Action>,
    replies: Receiver<Update>,
    busy: bool,
}

impl LocalSession {
    pub fn demo(root: &Path, harvest: bool, delay: Duration) -> Result<(Self, View)> {
        Self::with_mods(root, harvest, &[], delay, None)
    }

    pub fn with_mods(
        root: &Path,
        harvest: bool,
        extra: &[PathBuf],
        delay: Duration,
        slot: Option<&str>,
    ) -> Result<(Self, View)> {
        let mut paths = vec![root.join("packs/base")];
        paths.extend_from_slice(extra);
        if harvest {
            paths.push(root.join("packs/sample.harvest"));
        }
        let content = load_packs(&paths)?;
        let folder = root.join("output");
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let file = if !extra.is_empty() {
            let key = content
                .profile()
                .packs
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>()
                .join("-");
            format!("industry-{key}.json")
        } else if harvest {
            "industry-harvest.json".to_owned()
        } else {
            "industry.json".to_owned()
        };
        let file = match slot {
            Some(id)
                if id.is_empty()
                    || id.len() > 32
                    || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') =>
            {
                return Err("use a 1-32 character slot name (A-Z, a-z, 0-9, _)".into());
            }
            Some(id) => format!("slot-{id}-{file}"),
            None => file,
        };
        Self::start(content, folder.join(file), delay)
    }

    fn start(content: Validated, save: PathBuf, delay: Duration) -> Result<(Self, View)> {
        Self::launch(content, save, delay, true, None)
    }

    /// Start exactly at the authored opening without adding demo packs or commands.
    pub fn from_content(content: Validated, save: PathBuf) -> Result<(Self, View)> {
        Self::launch(content, save, Duration::ZERO, false, None)
    }
    pub fn resume(content: Validated, save: PathBuf, country: &str) -> Result<(Self, View)> {
        Self::launch(content, save, Duration::ZERO, false, Some(country))
    }
    fn launch(
        content: Validated,
        save: PathBuf,
        delay: Duration,
        demo: bool,
        resume: Option<&str>,
    ) -> Result<(Self, View)> {
        let mut host = Host {
            seat: match resume {
                Some(key) => seat_for(&content, key)?,
                None if content.computer(&content.scenario().countries[0]) => seat_for(
                    &content,
                    content.playable().next().ok_or("missing playable seat")?,
                )?,
                None => LOCAL,
            },
            engine: if resume.is_some() {
                storage::load(&content, &save)?
            } else {
                Engine::new(content.clone())?
            },
            content,
            save,
        };
        if demo {
            let initial = host.engine.view(host.seat)?;
            let mill = initial
                .regions
                .iter()
                .find(|r| r.name == "base:mill" && r.industry.is_some())
                .ok_or("demo requires control of base:mill")?;
            host.perform(Action::Repair(mill.id, 2000))?;
        }
        let view = host.engine.view(host.seat)?;
        let (actions, input) = mpsc::sync_channel(1);
        let (output, replies) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("local-session".into())
            .spawn(move || {
                while let Ok(action) = input.recv() {
                    if !delay.is_zero() {
                        thread::sleep(delay);
                    }
                    let result = host.perform(action);
                    let view = host.engine.view(host.seat).expect("validated local seat");
                    if output
                        .send(Update {
                            action,
                            result,
                            view,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok((
            Self {
                actions,
                replies,
                busy: false,
            },
            view,
        ))
    }

    pub fn send(&mut self, action: Action) -> Result<()> {
        if self.busy {
            return Err("waiting for confirmation".into());
        }
        self.actions.try_send(action).map_err(|e| e.to_string())?;
        self.busy = true;
        Ok(())
    }

    pub fn poll(&mut self) -> Result<Option<Update>> {
        match self.replies.try_recv() {
            Ok(update) => {
                self.busy = false;
                Ok(Some(update))
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err("local session stopped".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wait(session: &mut LocalSession) -> Update {
        let start = std::time::Instant::now();
        loop {
            if let Some(update) = session.poll().unwrap() {
                return update;
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(2));
        }
    }
    #[test]
    fn campaign_restores_selected_country_and_progress() {
        let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        for (index, pack) in ["base", "ember.isles", "sample.northsea/channel.toml"]
            .iter()
            .enumerate()
        {
            let c = game_content::Content::load(&[packs.join(pack)])
                .unwrap()
                .opening;
            let dir =
                std::env::temp_dir().join(format!("if-campaign-{}-{index}", std::process::id()));
            let path = dir.join("world.json");
            let country = c.scenario().countries[1].clone();
            assert!(campaign_tick(&c, &path, "missing", true).is_err());
            assert_eq!(campaign_tick(&c, &path, &country, true).unwrap(), 0);
            assert!(campaign_tick(&c, &path, &country, true).is_err());
            if c.geography().is_some() {
                let mut host = map_view::MapHost::new(c.clone()).unwrap();
                host.switch(&country).unwrap();
                host.load(&path).unwrap();
                host.step(24).unwrap();
                let saved = host.view().unwrap();
                assert_eq!(saved.seat, country);
                host.save(&path).unwrap();
                let mut restored = map_view::MapHost::new(c.clone()).unwrap();
                restored.load(&path).unwrap();
                restored.switch(&country).unwrap();
                assert_eq!(restored.view().unwrap(), saved);
            } else {
                let (mut session, view) =
                    LocalSession::resume(c.clone(), path.clone(), &country).unwrap();
                assert_eq!(
                    view,
                    Engine::new(c.clone()).unwrap().view(SeatId(1)).unwrap()
                );
                session.send(Action::CloseDay).unwrap();
                let day = wait(&mut session);
                day.result.unwrap();
                session.send(Action::Save).unwrap();
                wait(&mut session).result.unwrap();
                let (_, restored) =
                    LocalSession::resume(c.clone(), path.clone(), &country).unwrap();
                assert_eq!(restored, day.view);
            }
            assert_eq!(campaign_tick(&c, &path, &country, false).unwrap(), 24);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn explicit_session_has_no_demo_turn_and_preserves_its_lock() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = load_packs(&[root.join("base"), root.join("sample.cabinet")]).unwrap();
        let path =
            std::env::temp_dir().join(format!("explicit-session-{}.json", std::process::id()));
        let expected = Engine::new(c.clone()).unwrap();
        let (mut session, initial) = LocalSession::from_content(c, path.clone()).unwrap();
        assert_eq!(initial, expected.view(LOCAL).unwrap());
        assert_eq!(initial.next_tick, 0);
        session.send(Action::Save).unwrap();
        wait(&mut session).result.unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            expected.save_json().unwrap()
        );
        session.send(Action::Load).unwrap();
        assert_eq!(wait(&mut session).view, initial);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn event_choice_pending_save_and_effects_restore_through_the_session() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = load_packs(&[
            root.join("base"),
            root.join("sample.engineering"),
            root.join("sample.events"),
        ])
        .unwrap();
        let path = std::env::temp_dir().join(format!("events-session-{}.json", std::process::id()));
        let (mut session, initial) = LocalSession::start(c, path.clone(), Duration::ZERO).unwrap();
        let item = initial.events.as_ref().unwrap().pending[0].instance;
        session.send(Action::Save).unwrap();
        wait(&mut session).result.unwrap();
        session
            .send(Action::Event {
                instance: item,
                option: 0,
            })
            .unwrap();
        let chosen = wait(&mut session);
        assert_eq!(chosen.result.unwrap().unwrap().decision, Decision::Applied);
        assert_eq!(
            chosen.view.engineering.unwrap().projects[3].stage,
            ProjectStage::Work
        );
        session.send(Action::Load).unwrap();
        assert_eq!(wait(&mut session).view, initial);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn engineering_actions_and_project_save_restore_use_the_session() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = load_packs(&[root.join("base"), root.join("sample.engineering")]).unwrap();
        let path =
            std::env::temp_dir().join(format!("engineering-session-{}.json", std::process::id()));
        let (mut session, _) = LocalSession::start(c, path.clone(), Duration::ZERO).unwrap();
        let mut action = |value| {
            session.send(value).unwrap();
            wait(&mut session)
        };
        action(Action::Engineering(EngineeringOrder::Start(ProjectId(3))))
            .result
            .unwrap();
        for _ in 0..3 {
            action(Action::CloseDay).result.unwrap();
        }
        let saved = action(Action::Save).view;
        assert!(
            saved.engineering.as_ref().unwrap().projects[..4]
                .iter()
                .all(|p| p.stage == ProjectStage::Done)
        );
        action(Action::Engineering(EngineeringOrder::Start(ProjectId(4))))
            .result
            .unwrap();
        assert_eq!(action(Action::Load).view, saved);
        fs::remove_file(path.with_extension("auto.json")).unwrap();
        fs::remove_file(path.with_extension("auto.backup.json")).unwrap();
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn population_actions_and_saves_round_trip_through_the_session() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = load_packs(&[
            root.join("base"),
            root.join("sample.factory"),
            root.join("sample.population"),
        ])
        .unwrap();
        let path =
            std::env::temp_dir().join(format!("population-session-{}.json", std::process::id()));
        let (mut session, _) = LocalSession::start(c, path.clone(), Duration::ZERO).unwrap();
        let mut action = |order| {
            session.send(order).unwrap();
            wait(&mut session)
        };
        action(Action::People(PeopleOrder::Recruit {
            unit: UnitId(0),
            count: 10,
        }))
        .result
        .unwrap();
        let day = action(Action::CloseDay).view;
        assert_eq!(day.regions[0].population.as_ref().unwrap().serving, 40);
        action(Action::Save).result.unwrap();
        let out = action(Action::People(PeopleOrder::Demobilize {
            unit: UnitId(0),
            count: 10,
        }));
        assert_eq!(
            out.view.regions[0].population.as_ref().unwrap().adapting,
            10
        );
        assert_eq!(action(Action::Load).view, day);
        fs::remove_file(path.with_extension("auto.json")).unwrap();
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn backup_recovers_without_mutating_the_running_game_or_original() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = load_packs(&[root.join("base"), root.join("sample.cabinet")]).unwrap();
        let dir = std::env::temp_dir().join(format!("session-save-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("session.json");
        let (mut session, initial) = LocalSession::start(c, path.clone(), Duration::ZERO).unwrap();
        let mut run = |action| {
            session.send(action).unwrap();
            wait(&mut session)
        };
        run(Action::Save).result.unwrap();
        let first = run(Action::CloseDay).view;
        run(Action::Save).result.unwrap();
        let choices = run(Action::CloseDay).view;
        assert_eq!(choices.authority.choices.len(), 2);
        assert!(run(Action::CloseDay).result.is_err());
        let switched = run(Action::ChooseSide(1)).view;
        assert_eq!(switched.authority.available, 400);
        assert_eq!(run(Action::LoadAuto).view, choices);
        assert_eq!(run(Action::Load).view, first);
        fs::write(&path, [255, 254, 0, 255]).unwrap();
        let failed = run(Action::Load);
        assert!(failed.result.is_err());
        assert_eq!(failed.view, first);
        assert_eq!(run(Action::LoadBackup).view, initial);
        run(Action::Save).result.unwrap();
        assert_eq!(
            fs::read(path.with_extension("damaged.json")).unwrap(),
            [255, 254, 0, 255]
        );
        assert_eq!(run(Action::LoadBackup).view, initial);
        assert_eq!(run(Action::Load).view, initial);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn delayed_reply_restore_and_harvest() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        for harvest in [false, true] {
            let mut paths = vec![root.join("base")];
            if harvest {
                paths.push(root.join("sample.harvest"));
            }
            let content = load_packs(&paths).unwrap();
            let path = std::env::temp_dir()
                .join(format!("industry-{}-{harvest}.json", std::process::id()));
            let (mut local, view) =
                LocalSession::start(content.clone(), path.clone(), Duration::from_millis(200))
                    .unwrap();
            assert_eq!(view.regions[0].industry.as_ref().unwrap().repair_bp, 2000);
            local.send(Action::Repair(RegionId(0), 4000)).unwrap();
            assert!(local.poll().unwrap().is_none());
            assert!(local.send(Action::CloseDay).is_err());
            let response = wait(&mut local);
            assert_eq!(
                response.result.unwrap().unwrap().decision,
                Decision::Applied
            );
            assert_eq!(
                response.view.regions[0]
                    .industry
                    .as_ref()
                    .unwrap()
                    .repair_bp,
                4000
            );
            local.send(Action::Save).unwrap();
            wait(&mut local).result.unwrap();
            local.send(Action::CloseDay).unwrap();
            let day = wait(&mut local).view;
            assert_eq!(day.next_tick, 24);
            let mill = day.regions[0].industry.as_ref().unwrap();
            assert_eq!(mill.last_output, Some(if harvest { 66 } else { 60 }));
            assert_eq!(mill.repair_points, 4000);
            assert_eq!(day.last_modifiers.len(), usize::from(harvest));
            drop(local);
            let (mut local, _) =
                LocalSession::start(content, path.clone(), Duration::ZERO).unwrap();
            local.send(Action::Load).unwrap();
            assert_eq!(wait(&mut local).view, response.view);
            local.send(Action::CloseDay).unwrap();
            assert_eq!(wait(&mut local).view, day);
            fs::remove_file(path.with_extension("auto.json")).unwrap();
            fs::remove_file(path).unwrap();
        }
    }
}
pub mod map_view;
