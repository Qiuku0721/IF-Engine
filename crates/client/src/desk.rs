use super::map;
use bevy::{prelude::*, sprite::Anchor};
use game_session::{
    Action, Decision, EngineeringOrder, LocalSession, PeopleOrder, ProjectId, ProjectStage, View,
};
use std::{path::Path, sync::Mutex, time::Duration};

const NAMES: [&str; 3] = ["磨坊区", "北港", "河谷"];
const SLIDER: f32 = 598.;
const TRACK: f32 = 296.;
const MINT: u32 = 0x83dfbf;
const INK: u32 = 0x101d24;
const TEXT: u32 = 0xf1eddb;
const MUTED: u32 = 0xa3b7b9;
const GOLD: u32 = 0xf1c37e;

#[derive(Resource)]
pub struct Desk {
    skin: super::panels::Skin,
    session: Mutex<LocalSession>,
    view: View,
    font: Handle<Font>,
    terrain: Handle<Image>,
    synthetic: bool,
    selected: usize,
    offset: Vec2,
    pan: Option<Vec2>,
    preview: Option<u16>,
    pending: Option<Action>,
    message: String,
    dirty: bool,
    test: bool,
    pub cabinet_test: bool,
    pub factory_test: bool,
    pub freight_test: bool,
    pub population_test: bool,
    pub engineering_test: bool,
    pub events_test: bool,
    events: bool,
    event_selected: usize,
    engineering: bool,
    project_selected: usize,
    population: bool,
    freight: bool,
    ledger: bool,
    stage: u8,
    pub ready: bool,
}

impl Desk {
    fn name(&self, i: usize) -> &str {
        let k = &self.view.regions[i].name;
        self.skin.text(k, if self.synthetic { NAMES[i] } else { k })
    }
    fn send(&mut self, action: Action) {
        if self.pending.is_some() {
            return;
        }
        self.dirty = true;
        match self.session.get_mut().unwrap().send(action) {
            Ok(()) => {
                self.pending = Some(action);
                self.message = "等待会话确认…".into();
            }
            Err(e) => self.error(e),
        }
    }

    fn error(&mut self, reason: String) {
        eprintln!("session: {reason}");
        self.message = if reason.contains("checksum") || reason.contains("decode") {
            "存档损坏，可按 F8 恢复备份或 F6 读取自动存档".into()
        } else if reason.contains("pack") || reason.contains("version") || reason.contains("digest")
        {
            format!(
                "存档不兼容   {}",
                reason.chars().take(46).collect::<String>()
            )
        } else {
            "操作失败，请检查存档和运行日志".into()
        };
        self.dirty = true;
        if self.test {
            panic!("session test failed: {reason}");
        }
    }

    fn receive(&mut self) {
        if self.pending.is_none() {
            return;
        }
        let result = self.session.get_mut().unwrap().poll();
        let reply = match result {
            Ok(Some(reply)) => reply,
            Ok(None) => return,
            Err(e) => {
                self.pending = None;
                self.error(e);
                return;
            }
        };
        self.pending = None;
        self.dirty = true;
        self.view = reply.view;
        self.event_selected = self.event_selected.min(
            self.view
                .events
                .as_ref()
                .map_or(0, |r| r.pending.len().saturating_sub(1)),
        );
        self.message = match reply.result {
            Err(e) => {
                self.error(e);
                return;
            }
            Ok(Some(r)) if r.decision != Decision::Applied => {
                format!("指令被拒绝   {:?}", r.decision)
            }
            Ok(_) => match reply.action {
                Action::Event { .. } => "内阁选择已确认，结果已写入日志".into(),
                Action::Engineering(_) => "工程指令已确认".into(),
                Action::People(_) => "人口指令已确认".into(),
                Action::Budget(policy) => format!(
                    "生产上限已调整为 {}    ·    {}",
                    policy.production_limit,
                    if policy.research_first {
                        "科研优先"
                    } else {
                        "生产优先"
                    }
                ),
                Action::Repair(region, bp) => format!(
                    "{}已确认   修复占比 {}%",
                    self.name(region.0 as usize),
                    bp / 100
                ),
                Action::CloseDay if !self.view.authority.choices.is_empty() => {
                    "等待选方     /     当前进度已自动保存".into()
                }
                Action::CloseDay if self.freight => {
                    format!("第 {} 日货运已结算", self.view.next_tick / 24)
                }
                Action::CloseDay => format!("第 {} 日生产已结算", self.view.next_tick / 24),
                Action::Save => "已保存本地进度".into(),
                Action::ChooseSide(_) => {
                    self.selected = self
                        .view
                        .regions
                        .iter()
                        .position(|r| r.industry.is_some())
                        .unwrap_or(0);
                    "已接管所选政府，旧视图已清除".into()
                }
                Action::Load | Action::LoadBackup | Action::LoadAuto => {
                    self.preview = None;
                    self.selected = self
                        .view
                        .regions
                        .iter()
                        .position(|r| r.industry.is_some())
                        .unwrap_or(0);
                    "已恢复本地进度".into()
                }
            },
        };
    }

    fn select(&mut self, p: Vec2) {
        let hit = if self.synthetic {
            map::pick(p - map::ORIGIN - self.offset)
        } else {
            (0..self.view.regions.len())
                .skip(self.selected / 6 * 6)
                .take(6)
                .find(|i| {
                    let y = 230. + (i % 6) as f32 * 40.;
                    Rect::new(52., y, 524., y + 36.).contains(p)
                })
        };
        if let Some(i) = hit {
            self.selected = i;
            self.preview = None;
            self.dirty = true;
        }
    }
    fn slide(&mut self, x: f32) {
        self.preview = Some((((x - SLIDER) / TRACK).clamp(0., 1.) * 100.).round() as u16 * 100);
        self.dirty = true;
    }
    fn release(&mut self) {
        if let Some(bp) = self.preview.take() {
            let id = self.view.regions[self.selected].id;
            self.send(Action::Repair(id, bp));
        }
    }
    fn pan_by(&mut self, delta: Vec2) {
        self.offset = (self.offset + delta).clamp(-map::MARGIN, map::MARGIN);
        self.dirty = true;
    }

    fn exercise_freight(&mut self) {
        if self.pending.is_some() {
            return;
        }
        match self.stage {
            0 | 1 => self.send(Action::CloseDay),
            2 => {
                let orders = &self.view.orders;
                assert_eq!(orders.len(), 2);
                assert_eq!(orders.iter().map(|o| o.escrow).sum::<u64>(), 36);
                assert_eq!(
                    orders
                        .iter()
                        .flat_map(|o| &o.batches)
                        .filter(|b| b.arrival.is_some())
                        .map(|b| b.load)
                        .sum::<u64>(),
                    10
                );
                self.send(Action::Save);
            }
            3 => self.send(Action::CloseDay),
            4 => {
                assert_eq!(
                    (self.view.orders[0].accepted, self.view.orders[1].accepted),
                    (6, 2)
                );
                self.send(Action::Load);
            }
            5 => {
                assert_eq!(self.view.next_tick, 48);
                assert_eq!(self.view.orders[0].accepted, 0);
                assert_eq!(self.view.orders[1].escrow, 20);
                eprintln!(
                    "freight verified: mixed 10t, 36 held, 6+2 accepted, checkpoint restored"
                );
                self.ready = true;
            }
            _ => return,
        }
        self.stage += 1;
    }
    fn exercise_events(&mut self) {
        if self.pending.is_some() {
            return;
        }
        match self.stage {
            0 => {
                let rules = self.view.events.as_ref().unwrap();
                assert_eq!(rules.pending.len(), 1);
                assert_eq!(rules.narrative_used, 1);
                self.send(Action::Save);
            }
            1 => {
                let instance = self.view.events.as_ref().unwrap().pending[0].instance;
                self.send(Action::Event {
                    instance,
                    option: 0,
                });
            }
            2 => {
                assert_eq!(
                    self.view.engineering.as_ref().unwrap().projects[3].stage,
                    ProjectStage::Work
                );
                assert!(
                    self.view
                        .events
                        .as_ref()
                        .unwrap()
                        .recent
                        .iter()
                        .any(|r| r.outcome == "selected")
                );
                self.send(Action::Load);
            }
            3 => {
                assert_eq!(
                    self.view.engineering.as_ref().unwrap().projects[3].stage,
                    ProjectStage::Queued
                );
                assert_eq!(self.view.events.as_ref().unwrap().pending.len(), 1);
                self.ready = true;
                eprintln!(
                    "events verified: root deduplication, options, cash and project effects, pending save restored"
                );
            }
            _ => return,
        }
        self.stage += 1;
    }
    fn exercise_engineering(&mut self) {
        if self.pending.is_some() {
            return;
        }
        match self.stage {
            0 => self.send(Action::Engineering(EngineeringOrder::Start(ProjectId(3)))),
            1..=3 => self.send(Action::CloseDay),
            4 => {
                let w = self.view.engineering.as_ref().unwrap();
                assert!(
                    w.projects[..4]
                        .iter()
                        .all(|p| p.stage == ProjectStage::Done)
                );
                assert_eq!(
                    w.lines
                        .iter()
                        .find(|l| l.key.ends_with(":food_line"))
                        .unwrap()
                        .proficiency_bp,
                    3750
                );
                assert_eq!(self.view.regions[0].facility.as_ref().unwrap().machines, 9);
                assert_eq!(self.view.regions[1].facility.as_ref().unwrap().machines, 2);
                self.send(Action::Save);
            }
            5 => self.send(Action::Engineering(EngineeringOrder::Start(ProjectId(4)))),
            6 => self.send(Action::CloseDay),
            7 => self.send(Action::Load),
            8 => {
                assert_eq!(
                    self.view.engineering.as_ref().unwrap().projects[4].stage,
                    ProjectStage::Queued
                );
                assert_eq!(self.view.regions[0].facility.as_ref().unwrap().available, 9);
                self.project_selected = 3;
                self.ready = true;
                eprintln!(
                    "engineering verified: build 40/3000, repair, paid delivery, refit 3750, relocation and restore"
                );
            }
            _ => return,
        }
        self.stage += 1;
    }
    fn exercise_population(&mut self) {
        if self.pending.is_some() {
            return;
        }
        match self.stage {
            0 => self.send(Action::People(PeopleOrder::Recruit {
                unit: self.view.authority.units[0].id,
                count: 10,
            })),
            1 => {
                assert_eq!(
                    self.view.regions[0].population.as_ref().unwrap().serving,
                    40
                );
                self.send(Action::CloseDay);
            }
            2 => {
                let p = self.view.regions[0].population.as_ref().unwrap();
                assert_eq!(p.employed, [10, 50, 20, 20]);
                assert_eq!(p.needs["sample.factory:food"].demand, 6);
                self.send(Action::Save);
            }
            3 => self.send(Action::People(PeopleOrder::Demobilize {
                unit: self.view.authority.units[0].id,
                count: 10,
            })),
            4 => {
                assert_eq!(
                    self.view.regions[0].population.as_ref().unwrap().adapting,
                    10
                );
                self.send(Action::Load);
            }
            5 => {
                assert_eq!(
                    self.view.regions[0].population.as_ref().unwrap().serving,
                    40
                );
                assert_eq!(
                    self.view.regions[0].population.as_ref().unwrap().adapting,
                    0
                );
                self.ready = true;
                eprintln!(
                    "population verified: exclusive groups, recruit 10, needs 6, demobilization delay, save restored"
                );
            }
            _ => return,
        }
        self.stage += 1;
    }
    fn exercise_factory(&mut self) {
        if self.pending.is_some() {
            return;
        }
        match self.stage {
            0 => {
                let mut policy = self.view.policy.unwrap();
                policy.production_limit = 30;
                self.send(Action::Budget(policy));
            }
            1 => {
                assert_eq!(self.view.policy.unwrap().production_limit, 30);
                self.send(Action::CloseDay);
            }
            2 => {
                let cash = self.view.fiscal.as_ref().unwrap();
                assert_eq!(
                    (cash.reserved, cash.production, cash.released, cash.closing),
                    (30, 18, 12, 110)
                );
                let region = self.view.regions[0].daily.as_ref().unwrap();
                assert_eq!(region.flows["sample.factory:equipment"].produced, 1);
                assert_eq!(region.flows["base:grain"].produced, 80);
                eprintln!(
                    "factory verified: 7 resources, reserved 30, spent 18, released 12, treasury 110"
                );
                self.ready = true;
            }
            _ => return,
        }
        self.stage += 1;
    }
    fn exercise_cabinet(&mut self) {
        if self.pending.is_some() {
            return;
        }
        match self.stage {
            0 | 1 => self.send(Action::CloseDay),
            2 => {
                assert_eq!(self.view.authority.choices.len(), 2);
                assert_eq!(self.view.authority.available, 601);
                self.send(Action::ChooseSide(1));
            }
            3 => {
                assert_eq!(self.view.authority.available, 400);
                assert!(self.view.regions[0].industry.is_none());
                assert_eq!(self.selected, 2);
                self.send(Action::LoadAuto);
            }
            4 => {
                assert_eq!(self.view.authority.choices.len(), 2);
                self.ready = true;
                eprintln!("government verified: 601/400, seat changed, autosave restored");
            }
            _ => return,
        }
        self.stage += 1;
    }

    fn exercise(&mut self) {
        match self.stage {
            0 => {
                assert_eq!(
                    self.view.regions[0].industry.as_ref().unwrap().repair_bp,
                    2000
                );
                self.slide(SLIDER + TRACK * 0.4);
                self.release();
                self.stage = 1;
            }
            1 => {
                assert!(
                    self.pending.is_some(),
                    "reply arrived before interaction test"
                );
                self.pan_by(Vec2::new(14., 8.));
                self.select(map::ORIGIN + map::CENTERS[1] + self.offset);
                assert_eq!(self.selected, 1);
                self.stage = 2;
            }
            2 if self.pending.is_none() => {
                assert_eq!(self.selected, 1);
                assert!(self.view.regions[1].industry.is_none());
                assert_eq!(
                    self.view.regions[0].industry.as_ref().unwrap().repair_bp,
                    4000
                );
                self.select(map::ORIGIN + map::CENTERS[0] + self.offset);
                self.send(Action::CloseDay);
                self.stage = 3;
            }
            3 if self.pending.is_none() => {
                let mill = self.view.regions[0].industry.as_ref().unwrap();
                assert_eq!(mill.last_output, Some(66));
                assert_eq!(mill.stock, 67);
                eprintln!("session verified: 20% -> 40%, harvest output 66, stock 67");
                self.ready = true;
                self.stage = 4;
            }
            _ => {}
        }
    }
}

pub fn setup(
    mut selection: ResMut<super::Selection>,
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
) {
    let cabinet_test = std::env::args().any(|a| a == "--cabinet-smoke");
    let factory_test = std::env::args().any(|a| a == "--factory-smoke");
    let events_test = std::env::args().any(|a| a == "--events-smoke");
    let events = events_test || std::env::args().any(|a| a == "--events");
    let engineering_test = std::env::args().any(|a| a == "--engineering-smoke");
    let engineering = events || engineering_test || std::env::args().any(|a| a == "--engineering");
    let population_test = std::env::args().any(|a| a == "--population-smoke");
    let population = population_test || std::env::args().any(|a| a == "--population");
    let freight_test = std::env::args().any(|a| a == "--freight-smoke");
    let freight = freight_test || std::env::args().any(|a| a == "--freight");
    let test = events_test
        || engineering_test
        || population_test
        || freight_test
        || factory_test
        || cabinet_test
        || std::env::args().any(|a| a == "--session-smoke");
    let harvest = (test
        && !events_test
        && !engineering_test
        && !population_test
        && !cabinet_test
        && !factory_test
        && !freight_test)
        || std::env::args().any(|a| a == "--harvest");
    let delay = if test {
        Duration::from_millis(200)
    } else {
        Duration::ZERO
    };
    let skin = super::panels::Skin::new(&selection, &mut images);
    let (session, view) = if let Some(content) = selection.0.take() {
        std::fs::create_dir_all("output").expect("save directory");
        let save = format!(
            "output/session-{}-{}.json",
            &content.opening.digest()[..16],
            &content.opening.profile().lock_digest()[..12]
        );
        if let Some(slot) = selection.2.take() {
            LocalSession::resume(content.opening, slot.file, &slot.country)
                .expect("validated campaign")
        } else {
            LocalSession::from_content(content.opening, save.into()).expect("open selected content")
        }
    } else {
        let root = if Path::new("packs/base/manifest.toml").is_file() {
            Path::new(".")
        } else {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .parent()
                .unwrap()
        };
        let mut packs: Vec<_> = std::env::args()
            .filter_map(|a| a.strip_prefix("--pack=").map(|p| root.join(p)))
            .collect();
        if cabinet_test || std::env::args().any(|a| a == "--cabinet") {
            packs.push(root.join("packs/sample.cabinet"));
        }
        if !engineering
            && (population || freight || factory_test || std::env::args().any(|a| a == "--factory"))
        {
            packs.push(root.join("packs/sample.factory"));
        }
        if events {
            packs.push(root.join("packs/sample.events"));
        }
        if engineering {
            packs.push(root.join("packs/sample.engineering"));
        }
        if population && !engineering {
            packs.push(root.join("packs/sample.population"));
        }
        if freight && !engineering {
            packs.push(root.join("packs/sample.freight"));
        }
        let slot = if test {
            Some("smoke_test".to_owned())
        } else {
            std::env::args().find_map(|a| a.strip_prefix("--slot=").map(String::from))
        };
        let (session, view) =
            LocalSession::with_mods(root, harvest, &packs, delay, slot.as_deref())
                .expect("open local packs");
        (session, view)
    };
    let synthetic =
        view.regions
            .iter()
            .map(|r| r.name.as_str())
            .eq(["base:mill", "base:port", "base:vale"]);
    let windows = std::env::var_os("WINDIR").unwrap_or_default();
    let font = std::fs::read(Path::new(&windows).join("Fonts/msyh.ttc"))
        .ok()
        .and_then(|bytes| Font::try_from_bytes(bytes).ok())
        .map(|font| fonts.add(font))
        .unwrap_or_default();
    commands.spawn((
        Camera2d,
        Transform::from_xyz(if skin.expanded() { 172. } else { 0. }, 0., 0.),
    ));
    let industrial = view.policy.is_some();
    commands.insert_resource(Desk {
        skin,
        ledger: industrial,
        freight,
        freight_test,
        population_test,
        engineering_test,
        events_test,
        events,
        event_selected: 0,
        engineering: engineering && !events,
        project_selected: 0,
        population,
        factory_test,
        session: Mutex::new(session),
        view,
        font,
        terrain: images.add(map::texture()),
        synthetic,
        selected: 0,
        offset: Vec2::ZERO,
        pan: None,
        preview: None,
        pending: None,
        message: if freight {
            "按空格发运首批货物".into()
        } else if industrial {
            "按空格结算首日，查看生产与支出".into()
        } else {
            "拖动滑块，松开后提交修复比例".into()
        },
        dirty: true,
        test,
        cabinet_test,
        stage: 0,
        ready: !test,
    });
}

pub fn input(
    mut desk: ResMut<Desk>,
    window: Single<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    // Exercise selection during the artificial delay, even on a slow first frame.
    if desk.test
        && !desk.cabinet_test
        && !desk.factory_test
        && !desk.freight_test
        && !desk.population_test
        && !desk.engineering_test
        && !desk.events_test
        && desk.stage == 1
    {
        desk.exercise();
    }
    desk.receive();
    if desk.skin.keys(&keys) {
        desk.dirty = true;
    }
    if desk.test {
        if desk.events_test {
            desk.exercise_events();
        } else if desk.engineering_test {
            desk.exercise_engineering();
        } else if desk.population_test {
            desk.exercise_population();
        } else if desk.freight_test {
            desk.exercise_freight();
        } else if desk.factory_test {
            desk.exercise_factory();
        } else if desk.cabinet_test {
            desk.exercise_cabinet();
        } else {
            desk.exercise();
        }
        return;
    }
    if !desk.synthetic && desk.preview.is_none() && desk.view.authority.choices.is_empty() {
        let n = desk.view.regions.len();
        if keys.just_pressed(KeyCode::PageUp) {
            desk.selected = (desk.selected + n - 1) % n;
            desk.dirty = true;
        } else if keys.just_pressed(KeyCode::PageDown) {
            desk.selected = (desk.selected + 1) % n;
            desk.dirty = true;
        }
    }
    if desk.preview.is_none() && keys.just_pressed(KeyCode::F6) {
        desk.send(Action::LoadAuto);
    }
    if desk.preview.is_none() && keys.just_pressed(KeyCode::F8) {
        desk.send(Action::LoadBackup);
    }
    if !desk.view.authority.choices.is_empty() {
        if keys.just_pressed(KeyCode::F5) {
            desk.send(Action::Save);
        }
        if keys.just_pressed(KeyCode::F9) {
            desk.send(Action::Load);
        }
        for (i, key) in [KeyCode::Digit1, KeyCode::Digit2].into_iter().enumerate() {
            let y = 236. + i as f32 * 100.;
            if keys.just_pressed(key)
                || (mouse.just_pressed(MouseButton::Left)
                    && window
                        .cursor_position()
                        .is_some_and(|p| Rect::new(590., y, 902., y + 78.).contains(p)))
            {
                desk.send(Action::ChooseSide(i));
            }
        }
        return;
    }
    if desk.view.events.is_some() && keys.just_pressed(KeyCode::KeyN) {
        desk.events = !desk.events;
        desk.engineering = false;
        desk.population = false;
        desk.dirty = true;
    }
    if desk.events {
        let inbox = desk.view.events.as_ref().unwrap();
        let len = inbox.pending.len();
        if keys.just_pressed(KeyCode::ArrowDown) && len > 0 {
            desk.event_selected = (desk.event_selected + 1) % len;
            desk.dirty = true;
        }
        if keys.just_pressed(KeyCode::ArrowUp) && len > 0 {
            desk.event_selected = (desk.event_selected + len - 1) % len;
            desk.dirty = true;
        }
        let item = desk
            .view
            .events
            .as_ref()
            .unwrap()
            .pending
            .get(desk.event_selected)
            .cloned();
        if desk.view.next_tick < desk.view.end_tick {
            if let Some(item) = item {
                let height = if item.options.len() > 4 { 33. } else { 58. };
                for (i, key) in [
                    KeyCode::Digit1,
                    KeyCode::Digit2,
                    KeyCode::Digit3,
                    KeyCode::Digit4,
                    KeyCode::Digit5,
                    KeyCode::Digit6,
                    KeyCode::Digit7,
                    KeyCode::Digit8,
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 252. + i as f32 * height;
                    if (keys.just_pressed(key)
                        || (mouse.just_pressed(MouseButton::Left)
                            && window.cursor_position().is_some_and(|p| {
                                Rect::new(54., y, 906., y + height - 8.).contains(p)
                            })))
                        && item.options.get(i).is_some_and(|o| o.available)
                    {
                        desk.send(Action::Event {
                            instance: item.instance,
                            option: i as u32,
                        });
                    }
                }
            }
            if keys.just_pressed(KeyCode::Space)
                || (mouse.just_pressed(MouseButton::Left)
                    && window
                        .cursor_position()
                        .is_some_and(|p| Rect::new(696., 554., 928., 610.).contains(p)))
            {
                desk.send(Action::CloseDay);
            }
        }
        if keys.just_pressed(KeyCode::F5) {
            desk.send(Action::Save);
        }
        if keys.just_pressed(KeyCode::F9) {
            desk.send(Action::Load);
        }
        return;
    }
    if desk.view.engineering.is_some() && keys.just_pressed(KeyCode::KeyE) {
        desk.engineering = !desk.engineering;
        desk.population = false;
        desk.ledger = true;
        desk.dirty = true;
    }
    if desk.engineering && keys.just_pressed(KeyCode::KeyP) {
        desk.engineering = false;
        desk.population = false;
        desk.dirty = true;
    }
    if desk.engineering && keys.just_pressed(KeyCode::KeyL) {
        desk.engineering = false;
        desk.freight = true;
        desk.ledger = true;
        desk.dirty = true;
    }
    if desk.engineering {
        let len = desk.view.engineering.as_ref().unwrap().projects.len();
        if keys.just_pressed(KeyCode::ArrowDown) && len > 0 {
            desk.project_selected = (desk.project_selected + 1) % len;
            desk.dirty = true;
        }
        if keys.just_pressed(KeyCode::ArrowUp) && len > 0 {
            desk.project_selected = (desk.project_selected + len - 1) % len;
            desk.dirty = true;
        }
        if mouse.just_pressed(MouseButton::Left)
            && let Some(p) = window.cursor_position()
        {
            for i in 0..len.min(6) {
                if Rect::new(48., 168. + i as f32 * 40., 912., 207. + i as f32 * 40.).contains(p) {
                    desk.project_selected = i;
                    desk.dirty = true;
                }
            }
        }
        let selected = desk
            .view
            .engineering
            .as_ref()
            .unwrap()
            .projects
            .get(desk.project_selected)
            .cloned();
        if desk.view.next_tick < desk.view.end_tick {
            if let Some(p) = selected {
                if keys.just_pressed(KeyCode::Enter) {
                    desk.send(Action::Engineering(EngineeringOrder::Start(p.id)));
                }
                if keys.just_pressed(KeyCode::KeyO) {
                    desk.send(Action::Engineering(EngineeringOrder::Pause {
                        project: p.id,
                        paused: !p.paused,
                    }));
                }
                if keys.just_pressed(KeyCode::KeyX) {
                    desk.send(Action::Engineering(EngineeringOrder::Cancel(p.id)));
                }
                if keys.just_pressed(KeyCode::KeyJ) {
                    desk.send(Action::Engineering(EngineeringOrder::Priority {
                        project: p.id,
                        priority: p.priority.saturating_add(1),
                    }));
                }
            }
            let mut policy = desk.view.engineering.as_ref().unwrap().policy;
            let before = policy;
            if keys.just_pressed(KeyCode::Minus) {
                policy.limit = policy.limit.saturating_sub(5);
            }
            if keys.just_pressed(KeyCode::Equal) {
                policy.limit = policy.limit.saturating_add(5);
            }
            if keys.just_pressed(KeyCode::KeyR) {
                policy.first = !policy.first;
            }
            if policy != before {
                desk.send(Action::Engineering(EngineeringOrder::Budget(policy)));
            }
            if keys.just_pressed(KeyCode::Space)
                || (mouse.just_pressed(MouseButton::Left)
                    && window
                        .cursor_position()
                        .is_some_and(|p| Rect::new(696., 554., 928., 610.).contains(p)))
            {
                desk.send(Action::CloseDay);
            }
        }
        if keys.just_pressed(KeyCode::F5) {
            desk.send(Action::Save);
        }
        if keys.just_pressed(KeyCode::F9) {
            desk.send(Action::Load);
        }
        return;
    }
    if desk.view.regions.iter().any(|r| r.population.is_some()) && keys.just_pressed(KeyCode::KeyP)
    {
        desk.population = !desk.population;
        desk.dirty = true;
        desk.ledger = true;
    }
    if desk.population {
        for (i, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
            .into_iter()
            .take(desk.view.regions.len())
            .enumerate()
        {
            if keys.just_pressed(key)
                || (mouse.just_pressed(MouseButton::Left)
                    && window.cursor_position().is_some_and(|p| {
                        Rect::new(54. + i as f32 * 140., 112., 184. + i as f32 * 140., 145.)
                            .contains(p)
                    }))
            {
                desk.selected = i;
                desk.dirty = true;
            }
        }
        if let Some(p) = desk.view.regions[desk.selected].population.as_ref() {
            let region = desk.view.regions[desk.selected].id;
            let mut priority = p.priority;
            if keys.just_pressed(KeyCode::KeyJ) {
                priority.rotate_left(1);
                desk.send(Action::People(PeopleOrder::Priority {
                    region,
                    sectors: priority,
                }));
            }
            if let Some(id) = desk.view.authority.units.first().map(|u| u.id) {
                if keys.just_pressed(KeyCode::KeyC) {
                    desk.send(Action::People(PeopleOrder::Recruit {
                        unit: id,
                        count: 10,
                    }));
                }
                if keys.just_pressed(KeyCode::KeyD) {
                    desk.send(Action::People(PeopleOrder::Demobilize {
                        unit: id,
                        count: 10,
                    }));
                }
            }
        }
        if keys.just_pressed(KeyCode::Space)
            || (mouse.just_pressed(MouseButton::Left)
                && window
                    .cursor_position()
                    .is_some_and(|p| Rect::new(696., 554., 928., 610.).contains(p)))
        {
            desk.send(Action::CloseDay);
        }
        if keys.just_pressed(KeyCode::F5) {
            desk.send(Action::Save);
        }
        if keys.just_pressed(KeyCode::F9) {
            desk.send(Action::Load);
        }
        return;
    }
    if let Some(mut policy) = desk.view.policy
        && desk.preview.is_none()
    {
        let clicked = |x: f32, y: f32, w: f32| {
            mouse.just_pressed(MouseButton::Left)
                && window
                    .cursor_position()
                    .is_some_and(|p| Rect::new(x, y, x + w, y + 32.).contains(p))
        };
        if !desk.view.orders.is_empty()
            && (keys.just_pressed(KeyCode::KeyL) || clicked(325., 38., 96.))
        {
            desk.freight = !desk.freight;
            desk.ledger = true;
            desk.dirty = true;
            desk.pan = None;
            return;
        }
        if keys.just_pressed(KeyCode::Tab) || clicked(434., 38., 128.) {
            desk.freight = false;
            desk.ledger = !desk.ledger;
            desk.dirty = true;
            desk.pan = None;
            return;
        }
        if desk.ledger && !desk.freight && desk.view.next_tick < desk.view.end_tick {
            let old = policy;
            if keys.just_pressed(KeyCode::Minus) || clicked(698., 138., 32.) {
                policy.production_limit = policy.production_limit.saturating_sub(5);
            }
            if keys.just_pressed(KeyCode::Equal) || clicked(800., 138., 32.) {
                policy.production_limit = policy.production_limit.saturating_add(5);
            }
            if keys.just_pressed(KeyCode::KeyR) || clicked(837., 138., 78.) {
                policy.research_first = !policy.research_first;
            }
            if old != policy {
                desk.send(Action::Budget(policy));
            }
        }
    }
    if !desk.ledger
        && let Some(p) = window.cursor_position()
    {
        let inside = Rect::from_corners(map::ORIGIN, map::ORIGIN + map::SIZE).contains(p);
        if inside && mouse.just_pressed(MouseButton::Right) {
            desk.pan = Some(p);
        }
        if let Some(last) = desk.pan
            && mouse.pressed(MouseButton::Right)
        {
            desk.pan_by(p - last);
            desk.pan = Some(p);
        }
        if mouse.just_pressed(MouseButton::Left) {
            if inside {
                desk.select(p);
            } else if desk.pending.is_none()
                && desk.view.next_tick < desk.view.end_tick
                && desk.view.regions[desk.selected].industry.is_some()
                && (p.y - 263.).abs() <= 18.
                && (SLIDER - 10. ..=SLIDER + TRACK + 10.).contains(&p.x)
            {
                desk.slide(p.x);
            } else if Rect::new(696., 554., 928., 610.).contains(p)
                && desk.view.next_tick < desk.view.end_tick
            {
                desk.send(Action::CloseDay);
            }
        }
        if desk.preview.is_some() && mouse.pressed(MouseButton::Left) {
            desk.slide(p.x);
        }
    }
    if !mouse.pressed(MouseButton::Right) {
        desk.pan = None;
    }
    if mouse.just_released(MouseButton::Left) {
        desk.release();
    }
    if desk.preview.is_some() {
        return;
    }
    if (keys.just_pressed(KeyCode::Space)
        || (desk.ledger
            && mouse.just_pressed(MouseButton::Left)
            && window
                .cursor_position()
                .is_some_and(|p| Rect::new(696., 554., 928., 610.).contains(p))))
        && desk.view.next_tick < desk.view.end_tick
    {
        desk.send(Action::CloseDay);
    }
    if keys.just_pressed(KeyCode::F5) {
        desk.send(Action::Save);
    }
    if keys.just_pressed(KeyCode::F9) {
        desk.send(Action::Load);
    }
}

#[derive(Component, Default)]
pub struct Drawing;

fn point(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x - 480., 320. - y, z)
}
fn color(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

struct Canvas<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    font: Handle<Font>,
}
impl Canvas<'_, '_, '_> {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, z: f32, c: u32) {
        self.commands.spawn((
            Drawing,
            Sprite::from_color(color(c), Vec2::new(w, h)),
            point(x + w / 2., y + h / 2., z),
        ));
    }
    fn label(&mut self, x: f32, y: f32, size: f32, c: u32, s: impl Into<String>) {
        self.commands.spawn((
            Drawing,
            Text2d::new(s),
            TextFont {
                font: self.font.clone(),
                font_size: size,
                ..default()
            },
            TextColor(color(c)),
            Anchor::CENTER_LEFT,
            point(x, y, 8.),
        ));
    }
}

pub fn draw(mut commands: Commands, mut desk: ResMut<Desk>, old: Query<Entity, With<Drawing>>) {
    if !desk.dirty {
        return;
    }
    desk.dirty = false;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    desk.skin.draw::<Drawing>(
        &mut commands,
        &desk.font,
        Vec2::new(480., 302.),
        604.,
        super::panels::Facts {
            tick: desk.view.next_tick,
            treasury: desk.view.authority.available,
            regions: desk.view.regions.len(),
            events: desk.view.events.as_ref(),
        },
    );
    let mut c = Canvas {
        commands: &mut commands,
        font: desk.font.clone(),
    };
    c.rect(0., 0., 960., 640., 0., INK);
    c.rect(32., 32., 6., 45., 1., MINT);
    let shipping =
        desk.freight && !desk.view.orders.is_empty() && desk.view.authority.choices.is_empty();
    c.label(
        54.,
        46.,
        if desk.view.orders.is_empty() {
            26.
        } else {
            23.
        },
        TEXT,
        desk.skin.text(
            "ui:desk",
            if !desk.synthetic {
                "地区调度"
            } else if desk.events {
                "共同走廊   /   内阁待办"
            } else if desk.engineering {
                "共同走廊   /   工程调度"
            } else if desk.population {
                "共同走廊   /   人口民生"
            } else if shipping {
                "共同走廊   /   货运调度"
            } else {
                "共同走廊   /   工业调度"
            },
        ),
    );
    c.label(
        55.,
        77.,
        13.,
        MUTED,
        if desk.events {
            "有期限的选择     ·     同一根因合并     ·     到期维持现状"
        } else if desk.engineering {
            "材料在场     ·     按实际施工计费     ·     设备实物交付"
        } else if desk.population {
            "人口守恒     ·     部门用工     ·     滚动供给"
        } else if shipping {
            "合同跟踪     ·     按实际验收数量结算"
        } else if desk.ledger {
            "工业日报     ·     当日产出次日可投料"
        } else {
            "本地推演     ·     虚构地区     /     生产与修复"
        },
    );
    let tick = desk.view.next_tick;
    let done = tick == desk.view.end_tick;
    let time = if done {
        "推演结束".into()
    } else {
        format!("第 {:02} 日     {:02}:00", tick / 24 + 1, tick % 24)
    };
    c.label(590., 57., 20., TEXT, time);
    c.label(795., 42., 14., MINT, "F5 存档    F9 读档");
    c.label(795., 70., 13., MUTED, "F6 自动    F8 备份");
    if desk.events && desk.view.authority.choices.is_empty() {
        draw_events(&mut c, &desk);
        return;
    }
    if desk.view.events.is_some() {
        c.label(54., 96., 13., MINT, "N 内阁待办与记录");
    }
    if desk.engineering && desk.view.authority.choices.is_empty() {
        draw_engineering(&mut c, &desk);
        return;
    }
    if desk.view.engineering.is_some() {
        c.label(334., 96., 13., MINT, "E 工程调度");
    }
    if desk.population && desk.view.authority.choices.is_empty() {
        draw_population(&mut c, &desk);
        return;
    }
    if desk.view.regions.iter().any(|r| r.population.is_some()) {
        c.label(334., 96., 13., MINT, "P 人口与民生");
    }
    if let Some(policy) = desk.view.policy
        && desk.view.authority.choices.is_empty()
    {
        if !desk.view.orders.is_empty() {
            c.rect(325., 38., 96., 32., 2., 0x28434a);
            c.label(
                338.,
                54.,
                14.,
                MINT,
                if shipping {
                    "生产账  L"
                } else {
                    "货运单  L"
                },
            );
        }
        c.rect(434., 38., 128., 32., 2., 0x28434a);
        c.label(
            448.,
            54.,
            14.,
            MINT,
            if desk.ledger {
                "地区图   Tab"
            } else {
                "生产账   Tab"
            },
        );
        if shipping {
            draw_freight(&mut c, &desk);
            return;
        }
        if desk.ledger {
            draw_ledger(&mut c, &desk, policy);
            return;
        }
    }
    if desk.synthetic {
        let start = map::MARGIN - desk.offset;
        c.commands.spawn((
            Drawing,
            Sprite {
                image: desk.terrain.clone(),
                rect: Some(Rect::from_corners(start, start + map::SIZE)),
                ..default()
            },
            point(288., 318., 1.),
        ));
        for (i, p) in map::CENTERS.iter().enumerate() {
            let v = map::ORIGIN + *p + desk.offset;
            let active = desk.selected == i;
            let fg = if active { INK } else { TEXT };
            c.rect(
                v.x - 51.,
                v.y - 20.,
                102.,
                40.,
                3.,
                if active { MINT } else { INK },
            );
            c.rect(
                v.x - 40.,
                v.y - 4.,
                8.,
                8.,
                4.,
                if active { INK } else { GOLD },
            );
            c.label(v.x - 21., v.y, 16., fg, desk.name(i));
        }
        c.rect(47., 124., 113., 30., 2., INK);
        c.label(60., 139., 13., MUTED, "地区示意图");
        c.rect(47., 482., 249., 30., 2., INK);
        c.label(60., 497., 13., MUTED, "左键选择地区     /     右键拖动地图");
    } else {
        c.rect(32., 108., 512., 420., 1., 0x1b2d35);
        c.label(
            60.,
            139.,
            16.,
            MINT,
            format!("地区   {} / {}", desk.selected + 1, desk.view.regions.len()),
        );
        for (i, r) in desk
            .view
            .regions
            .iter()
            .enumerate()
            .skip(desk.selected / 6 * 6)
            .take(6)
        {
            let y = 230. + (i % 6) as f32 * 40.;
            c.rect(
                52.,
                y,
                472.,
                36.,
                2.,
                if i == desk.selected { 0x31534e } else { INK },
            );
            c.label(65., y + 18., 16., TEXT, desk.skin.text(&r.name, &r.name));
        }
        c.label(
            60.,
            497.,
            13.,
            MUTED,
            "左键选择地区     /     PageUp、PageDown 切换",
        );
    }
    c.rect(564., 108., 364., 420., 1., 0x1b2d35);
    let government = &desk.view.authority;
    c.rect(47., 165., 176., 61., 2., INK);
    c.label(
        60.,
        182.,
        13.,
        MINT,
        format!(
            "政府  {:02}  /  第 {} 届",
            desk.view.government.slot + 1,
            desk.view.government.generation
        ),
    );
    c.label(
        60.,
        206.,
        13.,
        TEXT,
        format!(
            "资金 {}    单位 {}",
            government.available,
            government.units.len()
        ),
    );
    if !government.warnings.is_empty() {
        c.label(242., 191., 15., GOLD, "出现政治组织动向");
    }
    if !government.choices.is_empty() {
        c.label(590., 154., 24., GOLD, "政府分裂  /  选择立场");
        c.label(
            590.,
            197.,
            15.,
            MUTED,
            "时间已暂停。点击下方选项或按数字键。",
        );
        for (i, id) in government.choices.iter().enumerate() {
            let y = 236. + i as f32 * 100.;
            let bg = if i == 0 { MINT } else { GOLD };
            c.rect(590., y, 312., 78., 3., bg);
            c.label(
                610.,
                y + 23.,
                17.,
                INK,
                if i == 0 {
                    "1   留在原政府"
                } else {
                    "2   转入新政府"
                },
            );
            let regions = desk
                .view
                .regions
                .iter()
                .enumerate()
                .filter(|(_, r)| r.controller == *id)
                .map(|(i, _)| desk.name(i))
                .collect::<Vec<_>>()
                .join(" · ");
            c.label(610., y + 53., 14., INK, format!("控制区    {regions}"));
        }
        c.label(590., 472., 14., MUTED, "选定后将仅显示该政府的内部数据。");
        c.label(32., 581., 16., TEXT, &desk.message);
        return;
    }
    let region = &desk.view.regions[desk.selected];
    c.label(598., 150., 25., TEXT, desk.name(desk.selected));
    if desk.synthetic {
        c.label(780., 152., 14., MUTED, &region.name);
    }
    c.rect(598., 185., 296., 1., 2., 0x3c5056);
    if let Some(industry) = &region.industry {
        let pending = match desk.pending {
            Some(Action::Repair(id, value)) if id == region.id => Some(value),
            _ => None,
        };
        let shown = desk.preview.or(pending).unwrap_or(industry.repair_bp);
        let width = TRACK * f32::from(shown) / 10000.;
        c.label(598., 220., 17., TEXT, "修复占比");
        c.label(820., 219., 25., MINT, format!("{}%", shown / 100));
        c.rect(SLIDER, 260., TRACK, 6., 2., 0x445861);
        if width > 0. {
            c.rect(SLIDER, 260., width, 6., 3., MINT);
        }
        c.rect(SLIDER + width - 6., 251., 12., 24., 4., TEXT);
        c.label(
            598.,
            296.,
            14.,
            MUTED,
            format!("已确认  {}%", industry.repair_bp / 100),
        );
        c.label(
            788.,
            296.,
            14.,
            MUTED,
            format!("生产  {}%", 100 - shown / 100),
        );
        c.rect(598., 326., 296., 1., 2., 0x3c5056);
        for (x, name, value) in [
            (
                598.,
                "上日产量",
                industry.last_output.map_or("—".into(), |v| v.to_string()),
            ),
            (
                757.,
                if desk.synthetic {
                    "谷物库存"
                } else {
                    "主物资库存"
                },
                industry.stock.to_string(),
            ),
        ] {
            c.label(x, 358., 15., MUTED, name);
            c.label(x, 398., 32., TEXT, value);
        }
        c.label(
            598.,
            451.,
            15.,
            MUTED,
            format!(
                "累计修复点     {:.2}",
                industry.repair_points as f64 / 10000.
            ),
        );
        let source = if let Some((id, bp, cap)) = region.local_modifiers.first() {
            let cap = cap.map_or(String::new(), |c| format!("  上限 {c}"));
            format!("{}   {:+}%{}", id, bp / 100, cap)
        } else {
            match desk.view.last_modifiers.first() {
                Some((name, bp)) => format!("{}   {:+}%", name, bp / 100),
                None if tick < 24 => "尚未结算首日生产".into(),
                None => "上日无产量修正".into(),
            }
        };
        c.label(598., 490., 14., GOLD, source);
    } else {
        c.label(598., 232., 18., GOLD, "其他政府控制");
        c.label(598., 277., 15., MUTED, "当前席位无权查看或调整生产。");
    }
    c.label(32., 581., 16., TEXT, &desk.message);
    c.rect(
        696.,
        554.,
        232.,
        56.,
        2.,
        if done || desk.pending.is_some() {
            MUTED
        } else {
            MINT
        },
    );
    c.label(
        727.,
        581.,
        17.,
        INK,
        if done {
            "本局已结束"
        } else {
            "结算当日     Space"
        },
    );
}

fn factory_name(id: &str) -> &str {
    match id.split_once(':').map_or(id, |(_, key)| key) {
        "grain" => "谷物",
        "ore" => "矿石",
        "metal" => "金属",
        "fuel" => "燃料",
        "food" => "食品",
        "equipment" => "通用设备",
        "materials" => "建材",
        "steel" => "冶金",
        "construction" => "建材制造",
        "a" => "设备线 A",
        "b" => "设备线 B",
        "food_line" => "食品加工",
        "budget" => "预算",
        "maintenance" => "备件",
        "power" => "电力",
        "machines" => "机器",
        "jobs" => "岗位",
        _ => id.split_once(':').map_or(id, |(_, name)| name),
    }
}
fn draw_ledger(c: &mut Canvas, desk: &Desk, policy: game_session::Policy) {
    let view = &desk.view;
    let region = &view.regions[desk.selected];
    let report = region.daily.as_ref();
    c.rect(32., 108., 522., 420., 1., 0x1b2d35);
    c.rect(570., 108., 358., 420., 1., 0x1b2d35);
    c.label(
        54.,
        146.,
        21.,
        TEXT,
        format!("{}    /    物资收支", desk.name(desk.selected)),
    );
    c.label(
        397.,
        147.,
        14.,
        MUTED,
        report.map_or("等待结算".into(), |r| {
            format!("第 {:02} 日   ·   日报", r.day)
        }),
    );
    for (x, title) in [
        (54., "物资"),
        (175., "期初"),
        (
            246.,
            if view.orders.is_empty() {
                "投入"
            } else {
                "投料/运出"
            },
        ),
        (319., "产出"),
        (389., "消费"),
        (473., "结存"),
    ] {
        c.label(x, 193., 14., MUTED, title);
    }
    c.rect(54., 211., 475., 1., 2., 0x41535a);
    if let Some(r) = report {
        for (i, (name, flow)) in r.flows.iter().take(7).enumerate() {
            let y = 237. + i as f32 * 37.;
            c.label(54., y, 16., TEXT, factory_name(name));
            for (x, n, tint) in [
                (175., u128::from(flow.opening), TEXT),
                (
                    246.,
                    u128::from(flow.inputs)
                        + u128::from(flow.maintenance)
                        + u128::from(flow.shipped)
                        + u128::from(flow.transport_fuel),
                    GOLD,
                ),
                (319., u128::from(flow.produced), MINT),
                (389., u128::from(flow.consumed), TEXT),
                (473., u128::from(flow.closing), TEXT),
            ] {
                c.label(x, y, 16., if n == 0 { MUTED } else { tint }, n.to_string());
            }
        }
        c.rect(54., 478., 475., 1., 2., 0x41535a);
        c.label(
            54.,
            502.,
            14.,
            MUTED,
            format!(
                "岗位日  {}          设备日  {}          电力  {}",
                r.jobs_used, r.machine_days, r.power_used
            ),
        );
    } else {
        c.label(
            54.,
            268.,
            16.,
            MUTED,
            if region.industry.is_some() {
                "结算后显示各类物资的收支"
            } else {
                "当前政府无权查看此地区的库存"
            },
        );
    }
    c.label(590., 154., 16., TEXT, "生产限额");
    for (x, w, txt) in [
        (698., 32., "−"),
        (800., 32., "+"),
        (
            837.,
            78.,
            if policy.research_first {
                "科研优先"
            } else {
                "生产优先"
            },
        ),
    ] {
        c.rect(x, 138., w, 32., 2., 0x325155);
        c.label(x + 10., 154., 14., MINT, txt);
    }
    c.label(750., 154., 16., TEXT, policy.production_limit.to_string());
    c.label(590., 201., 14., MUTED, "国库余额");
    c.label(680., 200., 24., MINT, view.authority.available.to_string());
    if let Some(f) = &view.fiscal {
        c.label(
            590.,
            239.,
            14.,
            TEXT,
            format!(
                "收入 +{}    付款 −{}    维持 −{}    科研 −{}",
                f.income,
                f.paid,
                f.service + f.upkeep,
                f.research
            ),
        );
        c.label(
            590.,
            270.,
            14.,
            GOLD,
            format!(
                "预留 {}         生产支出 {}         释放 {}",
                f.reserved, f.production, f.released
            ),
        );
    }
    c.rect(590., 294., 316., 1., 2., 0x41535a);
    c.label(590., 318., 14., MUTED, "生产线");
    c.label(730., 318., 14., MUTED, "批次");
    c.label(800., 318., 14., MUTED, "结果");
    if let Some(r) = report {
        for (i, line) in r
            .lines
            .iter()
            .filter(|l| !l.id.starts_with("raw/"))
            .take(5)
            .enumerate()
        {
            let y = 353. + i as f32 * 34.;
            c.label(590., y, 15., TEXT, factory_name(&line.id));
            c.label(
                730.,
                y,
                15.,
                TEXT,
                format!("{} / {}", line.batches, line.requested),
            );
            if let Some(reason) = &line.constraint {
                c.label(800., y, 14., GOLD, format!("{}不足", factory_name(reason)));
            } else {
                c.label(800., y, 14., MINT, "完成");
            }
        }
    }
    c.label(32., 568., 15., TEXT, &desk.message);
    c.label(
        32.,
        596.,
        13.,
        MUTED,
        "− / +  调整限额      R  切换优先级      Tab  地区图",
    );
    let done = view.next_tick >= view.end_tick;
    c.rect(
        696.,
        554.,
        232.,
        56.,
        2.,
        if done || desk.pending.is_some() {
            MUTED
        } else {
            MINT
        },
    );
    c.label(
        727.,
        581.,
        17.,
        INK,
        if done {
            "本局已结束"
        } else {
            "结算当日     Space"
        },
    );
}

fn draw_freight(c: &mut Canvas, desk: &Desk) {
    let view = &desk.view;
    let orders = &view.orders;
    let moving = orders
        .iter()
        .flat_map(|o| &o.batches)
        .filter(|b| b.arrival.is_some())
        .map(|b| u128::from(b.load))
        .sum::<u128>();
    let waiting = orders
        .iter()
        .flat_map(|o| &o.batches)
        .filter(|b| b.arrival.is_none())
        .map(|b| u128::from(b.load))
        .sum::<u128>();
    let escrow = orders.iter().map(|o| u128::from(o.escrow)).sum::<u128>();
    let settled = orders.iter().map(|o| u128::from(o.settled)).sum::<u128>();
    c.rect(32., 108., 896., 124., 1., 0x1b2d35);
    let phase = if orders.iter().all(|o| o.complete) {
        2
    } else if orders
        .iter()
        .flat_map(|o| &o.batches)
        .any(|b| b.location == "sample.freight:sea_out" || b.location == "base:port")
    {
        1
    } else {
        0
    };
    for (i, (x, name)) in [(56., "磨坊区"), (418., "北港"), (809., "河谷")]
        .into_iter()
        .enumerate()
    {
        if i != 2 {
            let end = if i == 0 { 418. } else { 809. };
            c.rect(
                x + 92.,
                174.,
                end - x - 103.,
                4.,
                2.,
                if i <= phase { MINT } else { 0x435962 },
            );
            c.label(
                x + 144.,
                152.,
                13.,
                MUTED,
                if i == 0 {
                    "铁路    24 h"
                } else {
                    "海运    24 h"
                },
            );
        }
        c.rect(
            x,
            156.,
            82.,
            40.,
            3.,
            if i == phase { MINT } else { 0x30464e },
        );
        c.label(
            x + 14.,
            176.,
            17.,
            if i == phase { INK } else { TEXT },
            name,
        );
    }
    c.label(56., 130., 14., MUTED, "运输路线    /    每日 23 时发运");
    c.label(56., 214., 13., MUTED, "货源仓库");
    c.label(389., 214., 13., GOLD, "装载上限  10 吨 / 日");
    c.label(813., 214., 13., MUTED, "到货验收");
    for (i, o) in orders.iter().take(2).enumerate() {
        let x = 32. + i as f32 * 456.;
        c.rect(x, 248., 440., 216., 1., 0x1b2d35);
        c.label(x + 22., 280., 20., TEXT, factory_name(&o.resource));
        c.label(
            x + 156.,
            280.,
            15.,
            MUTED,
            format!("验收  {} / {}", o.accepted, o.requested),
        );
        let status = if o.frozen {
            "合同冻结"
        } else if o.cancelled {
            "已撤销"
        } else if o.complete && o.late > 0 {
            "逾期完成"
        } else if o.complete {
            "已履约"
        } else if o.batches.iter().any(|b| b.detained) {
            "扣留中"
        } else if o.overdue {
            "已逾期"
        } else if o.sent == 0 {
            "待发运"
        } else {
            "运输中"
        };
        c.label(
            x + 332.,
            280.,
            15.,
            if o.complete { MINT } else { GOLD },
            status,
        );
        c.rect(x + 22., 308., 394., 1., 2., 0x435962);
        for (j, b) in o.batches.iter().take(2).enumerate() {
            let y = 335. + j as f32 * 34.;
            let location = match b.location.as_str() {
                "sample.freight:rail_in" => "铁路在途",
                "sample.freight:sea_out" => "海上在途",
                "base:port" => "北港待转",
                "base:vale" => "河谷待验",
                _ => "等待处理",
            };
            c.label(x + 22., y, 15., TEXT, location);
            c.label(
                x + 126.,
                y,
                15.,
                MINT,
                if o.resource.ends_with(":equipment") {
                    format!("{} 套   /   {} 吨", b.quantity, b.load)
                } else {
                    format!("{} 吨", b.load)
                },
            );
            c.label(
                x + 282.,
                y,
                14.,
                MUTED,
                b.eta.map_or("到达时间待定".into(), |t| {
                    format!("预计第 {} 日 {:02} 时", t / 24 + 1, t % 24)
                }),
            );
        }
        if o.batches.is_empty() {
            c.label(
                x + 22.,
                351.,
                15.,
                MUTED,
                if o.complete {
                    "货物已入库，款项已结清"
                } else {
                    match o.reason.as_deref() {
                        Some("escrow") => "买方资金不足",
                        Some("route") => "暂无可用路线",
                        Some("deadline") => "预计逾期，等待批准",
                        Some("stock") => "货源不足",
                        _ => "等待下一次发运",
                    }
                },
            );
        }
        c.rect(x + 22., 400., 394., 1., 2., 0x435962);
        c.label(
            x + 22.,
            431.,
            15.,
            TEXT,
            format!(
                "已发 {}          托管 {}          已结算 {}",
                o.sent, o.escrow, o.settled
            ),
        );
    }
    c.label(32.,506.,17.,MINT,format!("在途  {moving} 吨          待转或待验  {waiting} 吨          托管  {escrow}          已结算  {settled}"));
    c.label(32., 567., 15., TEXT, &desk.message);
    c.label(
        32.,
        596.,
        13.,
        MUTED,
        "L  切换生产账      Tab  地区图      预计时间不预占后续运力",
    );
    let done = view.next_tick >= view.end_tick;
    c.rect(
        696.,
        554.,
        232.,
        56.,
        2.,
        if done || desk.pending.is_some() {
            MUTED
        } else {
            MINT
        },
    );
    c.label(
        727.,
        581.,
        17.,
        INK,
        if done {
            "本局已结束"
        } else {
            "结算当日     Space"
        },
    );
}

fn draw_population(c: &mut Canvas, desk: &Desk) {
    for i in 0..desk.view.regions.len().min(3) {
        let name = desk.name(i);
        let x = 54. + i as f32 * 140.;
        c.rect(
            x,
            112.,
            130.,
            33.,
            2.,
            if i == desk.selected { MINT } else { 0x28434a },
        );
        c.label(
            x + 12.,
            129.,
            16.,
            if i == desk.selected { INK } else { TEXT },
            format!("{}  {}", i + 1, name),
        );
    }
    c.label(700., 129., 14., MINT, "P 返回生产账");
    c.rect(32., 164., 896., 364., 1., 0x1b2d35);
    if let Some(p) = &desk.view.regions[desk.selected].population {
        c.label(
            54.,
            188.,
            19.,
            TEXT,
            format!(
                "存活人口 {}     未成年 {}   劳动年龄 {}   老年 {}",
                p.ages.iter().sum::<u64>(),
                p.ages[0],
                p.ages[1],
                p.ages[2]
            ),
        );
        c.label(
            54.,
            220.,
            15.,
            MUTED,
            format!(
                "依法参与 {}    未参与 {}    服役 {}    暂不能工作 {}    待返岗 {}    失业 {}",
                p.eligible, p.inactive, p.serving, p.unavailable, p.adapting, p.unemployed
            ),
        );
        for (i, name) in ["农业 / 采掘", "工业", "运输", "行政"].iter().enumerate() {
            let x = 54. + i as f32 * 215.;
            c.label(x, 265., 16., MUTED, *name);
            c.label(x, 299., 26., MINT, p.employed[i].to_string());
        }
        let priority = p
            .priority
            .map(|i| ["农业", "工业", "运输", "行政"][i as usize])
            .join(" → ");
        c.label(
            54.,
            337.,
            15.,
            TEXT,
            format!("岗位优先顺序  {priority}    J 轮换顺序"),
        );
        for (x, label) in [
            (54., "物资"),
            (175., "日需"),
            (255., "已满足"),
            (335., "缺口"),
            (435., "库存天数"),
            (575., "窗口满足度"),
        ] {
            c.label(x, 373., 14., MUTED, label);
        }
        for (i, (k, n)) in p.needs.iter().enumerate() {
            let y = 405. + i as f32 * 30.;
            let tint = if n.unmet > 0 { GOLD } else { MINT };
            c.label(54., y, 16., tint, factory_name(k));
            for (x, value) in [
                (175., n.demand),
                (255., n.consumed),
                (335., n.unmet),
                (435., n.stock_days),
            ] {
                c.label(x, y, 16., tint, value.to_string());
            }
            c.label(
                575.,
                y,
                16.,
                tint,
                format!(
                    "{}.{:02}%",
                    n.satisfaction_bp / 100,
                    n.satisfaction_bp % 100
                ),
            );
        }
        if p.needs.is_empty() {
            c.label(54., 412., 16., MUTED, "结算首日后生成民生日报");
        }
        c.label(
            54.,
            499.,
            14.,
            MUTED,
            "C 为本政府首支单位征兵 10 人    D 复员 10 人    /    转岗、复员和伤员恢复均有等待期",
        );
    } else {
        c.label(54., 210., 18., GOLD, "其他政府控制，人口内部信息不可见");
    }
    c.label(32., 581., 15., TEXT, &desk.message);
    c.rect(
        696.,
        554.,
        232.,
        56.,
        2.,
        if desk.pending.is_some() { MUTED } else { MINT },
    );
    c.label(724., 581., 17., INK, "结算当日     Space");
}

fn project_name(key: &str) -> &str {
    if key.ends_with("p01_build") {
        "扩建磨坊"
    } else if key.ends_with("p02_repair") {
        "修复事故损坏"
    } else if key.ends_with("p03_procure") {
        "采购设备并安装"
    } else if key.ends_with("p04_refit") {
        "食品线同类换型"
    } else if key.ends_with("p05_relocate") {
        "食品线迁往北港"
    } else if key.ends_with("p06_cross_refit") {
        "食品线跨类改造"
    } else {
        key
    }
}

fn event_outcome(value: &str) -> &str {
    match value {
        "applied" => "自动效果已执行",
        "opened" => "已记录或进入待办",
        "selected" => "已确认选择",
        "last day reminder" => "最后一日提醒",
        "expired, status quo retained" => "已到期，保留现状",
        "alert expired" => "提醒已归档",
        "conditions not met" => "条件已解除",
        "controller changed" => "控制权变化，待办失效",
        _ => value,
    }
}
fn draw_events(c: &mut Canvas, desk: &Desk) {
    let view = desk.view.events.as_ref().unwrap();
    c.label(
        54.,
        124.,
        17.,
        TEXT,
        format!(
            "常规议题 {} / {}     当前待办 {}     N 返回经营",
            view.narrative_used,
            view.narrative_limit,
            view.pending.len()
        ),
    );
    let selected = view.pending.get(desk.event_selected);
    if let Some(item) = selected {
        c.rect(
            48.,
            157.,
            864.,
            if item.options.len() > 4 { 371. } else { 314. },
            1.,
            0x1b2d35,
        );
        c.label(65., 190., 23., TEXT, desk.skin.text(&item.key, &item.title));
        c.label(
            65.,
            225.,
            14.,
            if item.last_reminder { GOLD } else { MUTED },
            format!(
                "第 {} 日结束前处理    {}    ↑↓ 切换待办",
                item.expires / 24,
                if item.last_reminder {
                    "最后一日"
                } else {
                    "不选择则维持现状"
                }
            ),
        );
        let height = if item.options.len() > 4 { 33. } else { 58. };
        for (i, option) in item.options.iter().take(8).enumerate() {
            let y = 252. + i as f32 * height;
            c.rect(
                60.,
                y,
                840.,
                height - 8.,
                2.,
                if option.available { 0x284b50 } else { 0x24343d },
            );
            c.label(
                75.,
                y + 16.,
                if height < 40. { 14. } else { 17. },
                if option.available { MINT } else { MUTED },
                format!("{}   {}", i + 1, desk.skin.text(&option.key, &option.title)),
            );
            if height > 40. {
                c.label(
                    75.,
                    y + 37.,
                    12.,
                    MUTED,
                    option
                        .reason
                        .as_deref()
                        .unwrap_or("将按当前实际条件执行，失败则整项不扣账"),
                );
            }
        }
        if item.options.is_empty() {
            c.label(
                65.,
                281.,
                17.,
                GOLD,
                "持续提醒，无需确认。条件解除或到期后归档。",
            );
        }
    } else {
        c.rect(48., 157., 864., 170., 1., 0x1b2d35);
        c.label(65., 205., 23., MINT, "当前没有需要选择的议题");
        c.label(
            65.,
            255.,
            16.,
            MUTED,
            "例行产量、工程验收和到货自动记入记录，可继续经营。",
        );
    }
    let start = if selected.is_some() { 495. } else { 370. };
    for (i, entry) in view
        .recent
        .iter()
        .take(if selected.is_some_and(|p| p.options.len() > 4) {
            0
        } else if selected.is_some() {
            2
        } else {
            5
        })
        .enumerate()
    {
        c.label(
            54.,
            start + i as f32 * 22.,
            13.,
            MUTED,
            format!(
                "第 {} 日  {}  {}",
                entry.tick / 24 + 1,
                desk.skin
                    .text(&entry.event, &entry.title)
                    .chars()
                    .take(22)
                    .collect::<String>(),
                event_outcome(&entry.outcome)
            ),
        );
    }
    c.label(32., 581., 15., TEXT, &desk.message);
    c.rect(
        696.,
        554.,
        232.,
        56.,
        2.,
        if desk.pending.is_some() || desk.view.next_tick == desk.view.end_tick {
            MUTED
        } else {
            MINT
        },
    );
    c.label(724., 581., 17., INK, "结算当日     Space");
}
fn project_stage(stage: ProjectStage) -> &'static str {
    match stage {
        ProjectStage::Queued => "待启动",
        ProjectStage::Work => "施工",
        ProjectStage::Dismantle => "拆卸",
        ProjectStage::Transit => "运输",
        ProjectStage::Install => "安装",
        ProjectStage::Done => "已验收",
        ProjectStage::Cancelled => "已取消",
    }
}
fn project_reason(reason: Option<&str>) -> &str {
    match reason {
        None => "—",
        Some("paused") => "已暂停",
        Some("delivery") => "等待到货",
        Some("materials") => "现场材料",
        Some("budget") => "预算 / 资金",
        Some("construction capacity") => "施工能力",
        Some("construction workers") => "劳动力",
        Some("control") => "通行 / 控制权",
        Some("damage") => "损坏数量",
        Some(v) => v,
    }
}
fn draw_engineering(c: &mut Canvas, desk: &Desk) {
    let w = desk.view.engineering.as_ref().unwrap();
    c.label(
        54.,
        124.,
        17.,
        TEXT,
        format!(
            "工程日限额 {}    {}    资金余数 {}.{:02}",
            w.policy.limit,
            if w.policy.first {
                "工程优先"
            } else {
                "生产优先"
            },
            w.credit_centi / 100,
            w.credit_centi % 100
        ),
    );
    c.label(650., 124., 13., MINT, "E 生产    P 人口    L 货运");
    for (x, label) in [
        (54., "项目"),
        (285., "阶段"),
        (395., "工作量"),
        (515., "已耗资金"),
        (650., "优先级"),
        (752., "暂停原因"),
    ] {
        c.label(x, 154., 14., MUTED, label);
    }
    for (i, p) in w.projects.iter().take(6).enumerate() {
        let y = 168. + i as f32 * 40.;
        let selected = desk.project_selected == i;
        c.rect(
            48.,
            y,
            864.,
            38.,
            1.,
            if selected { 0x284b50 } else { 0x1b2d35 },
        );
        let tint = if p.stage == ProjectStage::Done {
            MINT
        } else if p.blocked.is_some() {
            GOLD
        } else {
            TEXT
        };
        c.label(60., y + 19., 16., tint, project_name(&p.key));
        c.label(
            285.,
            y + 19.,
            15.,
            tint,
            if p.paused {
                "已暂停"
            } else {
                project_stage(p.stage)
            },
        );
        c.label(
            395.,
            y + 19.,
            15.,
            TEXT,
            format!("{} / {}", p.progress, p.required),
        );
        c.label(
            515.,
            y + 19.,
            15.,
            TEXT,
            format!("{}.{:02}", p.spent_centi / 100, p.spent_centi % 100),
        );
        c.label(650., y + 19., 15., MUTED, p.priority.to_string());
        c.label(
            752.,
            y + 19.,
            14.,
            GOLD,
            project_reason(p.blocked.as_deref()),
        );
    }
    c.rect(48., 420., 864., 108., 1., 0x1b2d35);
    let selected = w.projects.get(desk.project_selected);
    if let Some(p) = selected {
        let materials = p
            .materials_centi
            .iter()
            .filter(|(_, n)| **n > 0)
            .map(|(k, n)| format!("{} {}.{:02}", factory_name(k), n / 100, n % 100))
            .collect::<Vec<_>>()
            .join("、");
        c.label(
            62.,
            440.,
            14.,
            TEXT,
            format!(
                "现场余料 {}    尚需施工费 {}.{:02}    待发设备 {}",
                if materials.is_empty() {
                    "无"
                } else {
                    &materials
                },
                p.remaining_cash_centi / 100,
                p.remaining_cash_centi % 100,
                p.detached_equipment
            ),
        );
    }
    if let Some(preview) = selected.and_then(|p| p.refit.as_ref()) {
        let inputs = |map: &std::collections::BTreeMap<String, u64>| {
            map.iter()
                .map(|(k, n)| format!("{} {}", factory_name(k), n))
                .collect::<Vec<_>>()
                .join("、")
        };
        c.label(
            62.,
            467.,
            14.,
            MINT,
            format!(
                "停工 {} 日   熟练 {}.{:02}% → {}.{:02}%   原料 {} → {}",
                preview.days,
                preview.proficiency_before / 100,
                preview.proficiency_before % 100,
                preview.proficiency_after / 100,
                preview.proficiency_after % 100,
                inputs(&preview.inputs_before),
                inputs(&preview.inputs_after)
            ),
        );
    } else {
        let facilities = desk
            .view
            .regions
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                r.facility.as_ref().map(|f| {
                    format!(
                        "{}  设备 {} / {} 可用",
                        desk.name(i),
                        f.machines,
                        f.available
                    )
                })
            })
            .collect::<Vec<_>>()
            .join("     ");
        c.label(62., 467., 14., MINT, facilities);
    }
    c.label(
        62.,
        495.,
        13.,
        MUTED,
        "↑↓ 选项目   Enter 启动   O 暂停/恢复   X 取消仅退余料   J 提优先级",
    );
    c.label(
        62.,
        516.,
        12.,
        MUTED,
        "− / + 工程限额    R 工程/生产顺序    换型 3/7 日，搬迁拆装各 3 日",
    );
    c.label(32., 581., 15., TEXT, &desk.message);
    c.rect(
        696.,
        554.,
        232.,
        56.,
        2.,
        if desk.pending.is_some() || desk.view.next_tick == desk.view.end_tick {
            MUTED
        } else {
            MINT
        },
    );
    c.label(724., 581., 17., INK, "结算当日     Space");
}
