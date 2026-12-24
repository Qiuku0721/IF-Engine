//! Integer texture map viewer. Geometry stays resident across dates and seats.
mod army;
mod background;
use game_session::map_view::MapJob;
mod art;
mod objectives;
mod office;
mod remote;
pub(crate) mod strategy;
use bevy::{
    asset::embedded_asset,
    camera::ScalingMode,
    input::{keyboard::KeyboardInput, mouse::MouseWheel},
    prelude::*,
    render::render_resource::TextureFormat,
    sprite::Anchor,
    sprite_render::Material2dPlugin,
};
use game_content::{
    Result as GameResult,
    map::{Atlas, Compiled, Kind, Place, Source},
};
use game_session::map_view::{MapHost, MapView};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

const ORIGIN: Vec2 = Vec2::new(20., 78.);
const SIZE: Vec2 = Vec2::new(896., 596.);
const SCREEN: Vec2 = Vec2::new(1280., 720.);
const INK: u32 = 0x14262d;
const PAPER: u32 = 0xf4ecd5;
const DIM: u32 = 0xa9bfc0;
const GOLD: u32 = 0xf4c57a;
const GREEN: u32 = 0x83dfbf;
const LAYERS: [&str; 4] = ["剧本归属", "实际控制", "物资库存", "运输服务"];

#[path = "atlas_gpu.rs"]
mod gpu;
use gpu::{MapMaterial, smooth_pick, texture};
#[derive(Clone, Copy)]
struct CameraMap {
    viewport: Rect,
    offset: Vec2,
    scale: f32,
    fit: f32,
    extent: Vec2,
    wrap: bool,
}
impl CameraMap {
    fn new(size: [u32; 2], wrap: bool, strategy: bool) -> Self {
        let viewport = if strategy {
            Rect::from_corners(Vec2::ZERO, SCREEN)
        } else {
            Rect::from_corners(ORIGIN, ORIGIN + SIZE)
        };
        let extent = Vec2::new(size[0] as f32, size[1] as f32);
        let fit = (viewport.size() / extent).min_element();
        Self {
            viewport,
            offset: (viewport.size() - extent * fit) * 0.5,
            scale: fit,
            fit,
            extent,
            wrap,
        }
    }
    fn inverse(self, p: Vec2) -> Vec2 {
        (p - self.viewport.min - self.offset) / self.scale
    }
    fn screen(self, p: Vec2) -> Vec2 {
        let mut s = self.offset + p * self.scale;
        if self.wrap {
            let w = self.extent.x * self.scale;
            s.x += ((self.viewport.width() * 0.5 - s.x) / w).round() * w;
        }
        self.viewport.min + s
    }
    fn zoom(&mut self, p: Vec2, factor: f32) {
        let anchor = self.inverse(p);
        self.scale = (self.scale * factor).clamp(self.fit, self.fit * 12.);
        self.offset = p - self.viewport.min - anchor * self.scale;
    }
    fn pan(&mut self, d: Vec2) {
        let size = self.viewport.size();
        let margin = size * 0.18;
        self.offset = (self.offset + d).clamp(margin - self.extent * self.scale, size - margin);
    }
}
struct Play {
    host: MapHost,
    view: MapView,
    save: PathBuf,
    palettes: [Option<Vec<u8>>; 4],
}
#[derive(Resource)]
struct Board {
    remote: Option<remote::Link>,
    worker: Option<background::Driver>,
    skin: super::panels::Skin,
    demo: bool,
    office: office::Office,
    strategy: bool,
    objectives: objectives::Panel,
    collapsed: bool,
    autosave: bool,
    military: bool,
    pointer: Vec2,
    pressed: bool,
    icons: Vec<Handle<Image>>,
    mini: Handle<MapMaterial>,
    orders: army::Orders,
    atlas: Atlas,
    games: Vec<Play>,
    current: usize,
    cam: CameraMap,
    layer: usize,
    selected: u32,
    hover: u32,
    drag: Option<Vec2>,
    local: bool,
    labels: bool,
    search: Option<String>,
    message: String,
    speed: u32,
    elapsed: f32,
    material: Handle<MapMaterial>,
    font: Handle<Font>,
    dirty: bool,
    palette_layer: Option<usize>,
    bench: Option<Bench>,
}
struct Bench {
    last: Instant,
    frames: u32,
    samples: Vec<f64>,
    picks: Vec<f64>,
    bytes: usize,
}
impl Board {
    fn view(&self) -> &MapView {
        &self.games[self.current].view
    }
    fn name<'a>(&'a self, k: &'a str) -> &'a str {
        self.skin
            .text(k, self.atlas.style.labels.get(k).map_or(k, String::as_str))
    }
    fn key(&self, i: u32) -> Option<&str> {
        i.checked_sub(1)
            .and_then(|j| self.atlas.features.get(j as usize))
            .map(|f| f.id.as_str())
    }
    fn index(&self, k: &str) -> u32 {
        self.atlas
            .features
            .binary_search_by(|f| f.id.as_str().cmp(k))
            .map_or(0, |i| i as u32 + 1)
    }
    fn place(&self, p: &Place) -> Vec2 {
        self.cam.screen(Vec2::new(
            p.anchor[0] as f32 + 0.5,
            p.anchor[1] as f32 + 0.5,
        ))
    }
    fn visible(&self) -> Vec<&Place> {
        let mut candidates = self
            .atlas
            .places
            .iter()
            .filter(|p| {
                let s = self.place(p);
                self.labels
                    && self.map_input(s)
                    && (p.priority >= 2
                        || self.cam.scale > self.cam.fit * 1.45
                        || self.index(&p.region) == self.selected)
            })
            .collect::<Vec<_>>();
        candidates.sort_by_key(|p| {
            (
                self.index(&p.region) != self.selected,
                std::cmp::Reverse(p.priority),
            )
        });
        candidates
    }
    fn map_area(&self) -> Rect {
        if !self.strategy {
            return self.cam.viewport;
        }
        let right = if self.collapsed && !self.skin.visible() {
            SCREEN.x
        } else {
            930.
        };
        Rect::new(0., 65., right, 675.)
    }
    fn map_input(&self, p: Vec2) -> bool {
        let area = self.map_area();
        let exposed_corner = self.strategy && p.x >= 930. && p.y >= 0.;
        (p.cmpge(area.min).all() || exposed_corner) && p.cmplt(area.max).all()
    }
    fn hit(&self, p: Vec2) -> u32 {
        if !self.map_input(p) {
            return 0;
        }
        for place in self.visible() {
            if self.place(place).distance_squared(p) <= 64. {
                return self.index(&place.region);
            }
        }
        let q = self.cam.inverse(p);
        if self.strategy {
            return smooth_pick(&self.atlas.raster, q);
        }
        self.atlas.raster.pick(q.x as f64, q.y as f64).unwrap_or(0)
    }
    fn refresh(&mut self, result: GameResult<()>, msg: &str) {
        let view = self.host().view().expect("valid map seat");
        self.present(view, result, msg);
    }
    fn present(&mut self, view: MapView, result: GameResult<()>, msg: &str) {
        let game = &mut self.games[self.current];
        let was_finished = game.view.tick >= game.view.end;
        game.view = view;
        if self.objectives.frequency.is_some() {
            game.view.campaign = game
                .host
                .report(self.objectives.frequency)
                .expect("valid seat");
        }
        if game.view.campaign.is_some() && !was_finished && game.view.tick == game.view.end {
            self.objectives.show();
            self.office.active = false;
        }
        game.palettes = default();
        self.palette_layer = None;
        self.message = match result {
            Ok(()) => msg.to_owned(),
            Err(e) => {
                self.speed = 0;
                eprintln!("map: {e}");
                "操作失败，请检查权限、日期或存档".into()
            }
        };
        if game.view.tick >= game.view.end {
            self.speed = 0;
            self.message = "本局已结束，可读档或切换开局".into();
        }
        self.dirty = true;
    }
    fn save_key(&mut self, k: KeyCode) {
        if self.worker.is_some() {
            let path = &self.games[self.current].save;
            let job = match k {
                KeyCode::F5 => MapJob::Save,
                KeyCode::F6 => MapJob::Load(path.with_extension("auto.json")),
                KeyCode::F8 => MapJob::Load(path.with_extension("backup.json")),
                KeyCode::F9 => MapJob::Load(path.clone()),
                _ => unreachable!(),
            };
            if k != KeyCode::F5 {
                self.speed = 0;
            }
            self.dispatch(job);
            return;
        }
        let game = &mut self.games[self.current];
        match k {
            KeyCode::F5 => {
                let r = game.host.save(&game.save);
                let msg = if game.host.pending() > 0 {
                    "已保存待结算命令"
                } else {
                    "已保存当前开局"
                };
                self.refresh(r, msg);
            }
            KeyCode::F6 | KeyCode::F8 | KeyCode::F9 => {
                let path = match k {
                    KeyCode::F6 => game.save.with_extension("auto.json"),
                    KeyCode::F8 => game.save.with_extension("backup.json"),
                    _ => game.save.clone(),
                };
                let r = game.host.load(&path);
                self.speed = 0;
                let msg = if game.host.pending() > 0 {
                    "已恢复队列 · 句点结算"
                } else {
                    "已重新加载"
                };
                self.refresh(r, msg);
                self.reset_army();
            }
            _ => unreachable!(),
        }
    }
    fn queue_order(&mut self, order: game_session::map_view::StrategyOrder, label: &str) {
        if self.worker.is_some() {
            self.dispatch(MapJob::Order(Box::new(order), label.to_owned()));
            return;
        }
        let game = &mut self.games[self.current];
        let msg = match game.host.submit(order) {
            Ok(Some(t)) => format!("{label} #{} 已排队 · 句点结算", t.request),
            Ok(None) => format!("{label} 已选择政府"),
            Err(e) => format!("未入队 · {e}"),
        };
        self.refresh(Ok(()), &msg);
    }
    fn advance(&mut self, n: u32) {
        if self.host().clocked() {
            self.speed = 0;
        }
        if self.worker.is_some() {
            self.dispatch(MapJob::Advance(
                n.min((self.view().end - self.view().tick) as u32),
            ));
            return;
        }
        self.advance_clock(Some(n), 0);
    }
    fn advance_clock(&mut self, hours: Option<u32>, now: u64) {
        let n = hours.unwrap_or_default();
        let count = n.min((self.view().end - self.view().tick) as u32);
        let before = self.view().tick;
        let game = &mut self.games[self.current];
        let result = match hours {
            Some(_) => game.host.step(count),
            None => game.host.pulse(self.speed as u8, now),
        };
        let after = game.host.tick();
        if hours.is_none() && result.is_ok() && before == after {
            return;
        }
        let mut msg = "时间已推进".to_owned();
        if self.autosave
            && after / 24 != before / 24
            && let Err(e) = game.host.save(&game.save.with_extension("auto.json"))
        {
            self.speed = 0;
            msg = format!("自动保存失败 {e}");
        } else if let Err(e) = result {
            self.speed = 0;
            msg = if e.contains("decision required") {
                "待决事项 · 请检查各席事件或条约".into()
            } else {
                format!("已暂停 · {e}")
            };
        } else if let Some(summary) = office::receipts(&game.host, before) {
            msg = summary;
        }
        self.refresh(Ok(()), &msg);
        if self.formation().is_none() {
            self.reset_army();
        }
    }
    fn epoch(&mut self) {
        self.current = (self.current + 1) % self.games.len();
        self.speed = 0;
        self.hover = 0;
        self.drag = None;
        self.palette_layer = None;
        self.dirty = true;
        self.message = "已切换独立开局".into();
        self.reset_army();
    }
    fn palette(&self) -> Vec<u8> {
        let view = self.view();
        let mut line = std::collections::BTreeMap::new();
        if let Some(b) = view.army.as_ref().and_then(|a| a.battle.as_ref()) {
            for f in &b.front {
                line.insert(self.host().region_key(f.own), 4u32);
                line.insert(self.host().region_key(f.enemy), 8u32);
            }
        }
        let mut result = vec![0; (self.atlas.features.len() + 1).div_ceil(256) * 2048];
        let mut keys = std::collections::BTreeMap::new();
        let mut group = |k: &str| {
            let next = keys.len() as u32 + 1;
            *keys.entry(k.to_owned()).or_insert(next)
        };
        for (j, f) in self.atlas.features.iter().enumerate() {
            let i = j + 1;
            let t = (i / 256) * 2048 + (i % 256) * 4;
            let (color, flags, info) = if let Some(r) = view.regions.get(&f.id) {
                let mut flags = u32::from(r.owner != r.controller);
                flags |= line.get(f.id.as_str()).copied().unwrap_or_default();
                let color = match self.layer {
                    2 => {
                        if let Some(stock) = r.stock {
                            let n = stock.min(120) as u32;
                            ((222 - n) << 16) | ((208 - n / 3) << 8) | (143 + n / 4)
                        } else {
                            flags |= 2;
                            0x909d9b
                        }
                    }
                    3 => {
                        if view.routes.iter().any(|(a, b, _)| a == &f.id || b == &f.id) {
                            0xe5b36b
                        } else {
                            0xbcbfa9
                        }
                    }
                    _ => *self
                        .atlas
                        .style
                        .colors
                        .get(if self.layer == 0 {
                            &r.owner
                        } else {
                            &r.controller
                        })
                        .unwrap_or(&0xd5cca9),
                };
                (
                    color,
                    flags,
                    [group(&r.owner), group(&r.controller), group(&r.admin), 0],
                )
            } else {
                (
                    if f.kind == Kind::Sea {
                        0x739eae
                    } else {
                        0x588999
                    },
                    0,
                    [0, 0, 0, 1],
                )
            };
            result[t..t + 4].copy_from_slice(&[
                color >> 16,
                (color >> 8) & 255,
                color & 255,
                flags,
            ]);
            result[t + 1024..t + 1028].copy_from_slice(&info);
        }
        result.into_iter().flat_map(u32::to_le_bytes).collect()
    }
}
fn option(name: &str) -> Option<String> {
    std::env::args().find_map(|s| s.strip_prefix(name).map(str::to_owned))
}
fn opening(
    selected: Option<game_content::Content>,
    campaign: Option<&super::Campaign>,
) -> GameResult<(Atlas, Vec<Play>)> {
    let file = PathBuf::from(option("--atlas=").unwrap_or("packs/sample.northsea/map.json".into()));
    let explicit = selected.is_some();
    let builds = if let Some(content) = selected {
        if !content.has_atlas() {
            return strategy::schematic(content.opening, campaign.ok_or("missing campaign")?);
        }
        vec![content.into_map()?]
    } else if file.is_dir() {
        if option("--style=").is_some() {
            return Err("apply style during mapc for compiled bundles".into());
        }
        vec![Compiled::load(&file)?]
    } else {
        let mut src = Source::load(&file)?;
        if let Some(style) = option("--style=") {
            src.overlay(game_content::map::Style::load(Path::new(&style))?)?;
        }
        src.dates
            .iter()
            .map(|d| src.compile(file.parent().unwrap(), d, 512))
            .collect::<GameResult<Vec<_>>>()?
    };
    let mut first: Option<Atlas> = None;
    let mut games = vec![];
    let roster = option("--army=").or_else(|| {
        std::env::args()
            .any(|v| v == "--army" || v == "--army-smoke")
            .then(|| "packs/sample.northsea/army.json".to_owned())
    });
    let battle = option("--battle=").or_else(|| {
        std::env::args()
            .any(|s| s == "--battle" || s == "--battle-smoke")
            .then(|| "packs/sample.northsea/battle.json".to_owned())
    });
    let pack = battle
        .as_ref()
        .map(|path| game_content::battle::BattlePack::load(Path::new(path)))
        .transpose()?;
    for map in builds {
        map.check_preset()?;
        if !map.opening.profile().packs.is_empty() && (pack.is_some() || roster.is_some()) {
            return Err("declare layers in manifests before compiling locked maps".into());
        }
        let Compiled { opening, atlas, .. } = if let Some(b) = &pack {
            if b.rules.date != map.opening.scenario().start {
                continue;
            }
            map.with_battle(b.clone())?
        } else if let Some(path) = &roster {
            map.with_army(game_content::army::ArmyPack::load(Path::new(path))?)?
        } else {
            map
        };
        let d = &opening.scenario().start;
        if let Some(ref a) = first
            && a.signature.interaction != atlas.signature.interaction
        {
            return Err("incompatible epoch".into());
        }
        let lock = if opening.profile().packs.is_empty() {
            String::new()
        } else {
            format!("-{}", &opening.profile().lock_digest()[..12])
        };
        let save = PathBuf::from(format!(
            "output/map-{d}-{}{lock}.json",
            &atlas.signature.scenario[..12]
        ));
        let seat = if let Some(battle) = opening.battle() {
            Some(battle.sides[0].clone())
        } else if !explicit {
            opening
                .scenario()
                .countries
                .iter()
                .find(|k| *k == "ns:gbr")
                .cloned()
        } else {
            None
        };
        let (host, save) = if let Some(slot) = campaign {
            (
                MapHost::open_campaign(opening, &slot.country, Some(&slot.file))?,
                slot.file.clone(),
            )
        } else if explicit
            && matches!(
                std::env::args().nth(1).as_deref(),
                Some("remote" | "remote-probe")
            )
        {
            (MapHost::remote(opening), save)
        } else if explicit {
            let country = opening
                .playable()
                .next()
                .ok_or("no playable country")?
                .clone();
            (MapHost::open_campaign(opening, &country, None)?, save)
        } else {
            let mut host = MapHost::new(opening)?;
            if let Some(country) = seat {
                host.switch(&country)?;
            }
            (host, save)
        };
        let view = host.view()?;
        games.push(Play {
            host,
            view,
            save,
            palettes: default(),
        });
        first.get_or_insert(atlas);
    }
    Ok((first.ok_or("no opening dates")?, games))
}
pub fn install(app: &mut App) {
    embedded_asset!(app, "atlas.wgsl");
    app.init_resource::<art::Library>()
        .add_plugins(Material2dPlugin::<MapMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (remote::update, background::update, input, replay, draw).chain(),
        );
}
fn setup(
    mut selection: ResMut<super::Selection>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    std::fs::create_dir_all("output").unwrap();
    let demo = selection.0.is_none() && option("--atlas=").is_none();
    let strategy = selection.0.is_some();
    let skin = super::panels::Skin::new(&selection, &mut images);
    let (atlas, games) =
        opening(selection.0.take(), selection.2.as_ref()).expect("map compilation");
    let cam = CameraMap::new(atlas.raster.size, atlas.raster.wrap_x, strategy);
    let wide = atlas.features.len() > 65535;
    let ids = images.add(texture(
        atlas.raster.size,
        atlas.raster.packed(wide).unwrap(),
        if wide {
            TextureFormat::R32Uint
        } else {
            TextureFormat::R16Uint
        },
    ));
    let mut board = Board {
        skin,
        demo,
        strategy,
        remote: None,
        worker: None,
        objectives: default(),
        collapsed: false,
        autosave: selection.2.is_some()
            && std::env::args().nth(1).as_deref() == Some("campaign-play"),
        office: default(),
        military: !strategy,
        pointer: Vec2::NEG_ONE,
        pressed: false,
        icons: if strategy {
            strategy::icons(&mut images)
        } else {
            vec![]
        },
        mini: default(),
        orders: default(),
        atlas,
        games,
        current: 0,
        cam,
        layer: 0,
        selected: 0,
        hover: 0,
        drag: None,
        local: false,
        labels: true,
        speed: 0,
        elapsed: 0.,
        search: None,
        message: "选择地区查看管辖与库存".into(),
        dirty: true,
        palette_layer: None,
        font: fonts.add(
            Font::try_from_bytes(
                std::fs::read(
                    Path::new(&std::env::var_os("WINDIR").unwrap()).join("Fonts/msyh.ttc"),
                )
                .unwrap(),
            )
            .unwrap(),
        ),
        material: default(),
        bench: super::benchmark().then(|| Bench {
            last: Instant::now(),
            frames: 0,
            samples: vec![],
            picks: vec![],
            bytes: 0,
        }),
    };
    if demo {
        board.selected = board.index("ns:r_calais");
    }
    if std::env::args().any(|s| s == "--map-smoke") {
        assert_eq!(
            board.hit(
                board.place(
                    board
                        .atlas
                        .places
                        .iter()
                        .find(|p| p.region == "ns:r_calais")
                        .unwrap()
                )
            ),
            board.selected
        );
        board.epoch();
        board.layer = 1;
        board.advance(24);
        let r = &board.view().regions["ns:r_calais"];
        assert_ne!(r.owner, r.controller);
        assert!(r.stock.is_none());
    }
    board.setup_army();
    if std::env::args().any(|s| s == "--smoke-day") {
        board.advance(24);
        assert_eq!(board.view().tick, 24);
    }
    let palette = board.palette();
    let styles = images.add(texture(
        [256, palette.len() as u32 / 4096],
        palette,
        TextureFormat::Rgba32Uint,
    ));
    // Static metadata is separate from the changing political and economic palette.
    let mut sites = vec![[0u32; 4]; (board.atlas.features.len() + 1).div_ceil(256) * 256];
    for (i, f) in board.atlas.features.iter().enumerate() {
        sites[i + 1][2] = match f.terrain.as_str() {
            "ridge" | "basalt" | "mountain" | "rock" => 1,
            "shore" | "atoll" | "tropical" => 2,
            "marsh" | "wetland" => 3,
            "forest" | "woodland" => 4,
            _ => 0,
        };
    }
    for place in &board.atlas.places {
        let site = &mut sites[board.index(&place.region) as usize];
        if site[3] <= u32::from(place.priority) {
            site[0] = place.anchor[0];
            site[1] = place.anchor[1];
            site[3] = u32::from(place.priority) + 1;
        }
    }
    let landmarks = images.add(texture(
        [256, sites.len() as u32 / 256],
        sites
            .into_iter()
            .flatten()
            .flat_map(u32::to_le_bytes)
            .collect(),
        TextureFormat::Rgba32Uint,
    ));
    board.material = materials.add(MapMaterial {
        landmarks,
        village: strategy::terrain(&mut images, strategy, art::bytes("village").unwrap()),
        harbor: strategy::terrain(&mut images, strategy, art::bytes("harbor").unwrap()),
        palm: strategy::terrain(&mut images, strategy, art::bytes("palm").unwrap()),
        woodland: strategy::terrain(&mut images, strategy, art::bytes("woodland").unwrap()),
        rock: strategy::terrain(&mut images, strategy, art::bytes("rock").unwrap()),
        farmland: strategy::terrain(&mut images, strategy, art::bytes("farmland").unwrap()),
        town: strategy::terrain(&mut images, strategy, art::bytes("town").unwrap()),
        marsh: strategy::terrain(&mut images, strategy, art::bytes("marsh").unwrap()),
        shallow: strategy::terrain(&mut images, strategy, art::bytes("shallow").unwrap()),

        camera: default(),
        selection: default(),
        ids,
        styles,
        ground: strategy::terrain(
            &mut images,
            strategy,
            include_bytes!("../../../art/round35/art.terrain/grass.png"),
        ),
        ocean: strategy::terrain(
            &mut images,
            strategy,
            include_bytes!("../../../art/round35/art.terrain/deep_sea.png"),
        ),
    });
    if strategy {
        if std::env::args().nth(1).as_deref() == Some("campaign-smoke") {
            if let Ok(route) = std::env::var("IF_PLEDGE_PROBE") {
                board.check_pledges(&route);
            } else if std::env::var_os("IF_THEATER_PROBE").is_some() {
                let id = std::env::var("IF_FOCUS_REGION").unwrap();
                let p = board
                    .atlas
                    .places
                    .iter()
                    .find(|p| p.region == id)
                    .expect("region anchor");
                let pick = board
                    .atlas
                    .raster
                    .pick(p.anchor[0] as f64, p.anchor[1] as f64)
                    .unwrap();
                assert_eq!(board.key(pick), Some(id.as_str()));
                let v = board.view();
                let area = &v.regions[&id];
                eprintln!(
                    "tick={} seat={} region={} controller={} stock={:?} province={:?}",
                    v.tick,
                    v.seat,
                    id,
                    area.controller,
                    area.stock,
                    v.province(&id)
                );
            } else if let Ok(route) = std::env::var("IF_RELIEF_PROBE") {
                board.check_relief(&route);
            } else if let Ok(route) = std::env::var("IF_ROUTE_PROBE") {
                board.check_route(route.parse().unwrap());
            } else {
                board.check_strategy();
                board.check_office();
                if std::env::var_os("IF_DETAIL_PROBE").is_some() {
                    board.detail_probe();
                }
            }
        }
        if !board.office.active {
            board.init_strategy();
            if std::env::args().nth(1).as_deref() == Some("campaign-smoke")
                && let Ok(region) = std::env::var("IF_FOCUS_REGION")
            {
                let place = board
                    .atlas
                    .places
                    .iter()
                    .find(|p| p.region == region)
                    .expect("probe anchor");
                let focus = board.cam.inverse(board.place(place));
                let zoom = std::env::var("IF_FOCUS_ZOOM")
                    .ok()
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(2.6);
                board.cam.scale = board.cam.fit * zoom.clamp(1., 12.);
                board.cam.offset = board.map_area().center() - focus * board.cam.scale;
                board.selected = board.index(&region);
            }
            if std::env::args().nth(1).as_deref() == Some("campaign-smoke")
                && std::env::var_os("IF_ARMY_PROBE").is_some()
            {
                assert!(board.view().army.is_some());
                board.military = true;
            }
            if std::env::args().nth(1).as_deref() == Some("campaign-smoke")
                && let Ok(n) = std::env::var("IF_LAYER_PROBE")
            {
                board.layer = n.parse::<usize>().unwrap().min(3);
            }
        }
        // The map opens unobstructed. A selection brings up the intelligence overlay.
        if matches!(
            std::env::args().nth(1).as_deref(),
            Some("remote" | "remote-probe")
        ) {
            board.attach_room();
        }
        let focused_probe = std::env::args().nth(1).as_deref() == Some("campaign-smoke")
            && std::env::var_os("IF_FOCUS_REGION").is_some();
        board.collapsed =
            board.remote.is_none() && !(board.military || board.office.active || focused_probe);
        if board.view().campaign.as_ref().is_some_and(|r| {
            r.finished
                || (std::env::args().nth(1).as_deref() == Some("campaign-smoke")
                    && std::env::var_os("IF_GOALS_PROBE").is_some())
        }) {
            board.objectives.show();
        }
        let miniature = materials.get(&board.material).unwrap().clone();
        board.mini = materials.add(miniature);
        let bounds = board.mini_bounds();
        commands.spawn((
            Mesh2d(meshes.add(Rectangle::new(bounds.width(), bounds.height()))),
            MeshMaterial2d(board.mini.clone()),
            point(bounds.center(), 4.),
        ));
    }
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: SCREEN.x,
                height: SCREEN.y,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(cam.viewport.width(), cam.viewport.height()))),
        MeshMaterial2d(board.material.clone()),
        point(cam.viewport.center(), if strategy { 0.2 } else { 1. }),
    ));
    commands.insert_resource(ClearColor(color(INK)));
    if board.host().clocked()
        && std::env::args().nth(1).as_deref() != Some("campaign-smoke")
        && board.bench.is_none()
    {
        board.start_worker();
    }
    commands.insert_resource(board);
}

fn replay(mut board: ResMut<Board>, window: Single<&Window>, mut exit: MessageWriter<AppExit>) {
    let b = &mut *board;
    if b.bench.is_none() {
        return;
    }
    let start = Instant::now();
    b.selected = b.hit(ORIGIN + SIZE * 0.5);
    let pick_us = start.elapsed().as_secs_f64() * 1e6;
    if let Some(bench) = &mut b.bench {
        let now = Instant::now();
        let ms = (now - bench.last).as_secs_f64() * 1000.;
        bench.last = now;
        bench.frames += 1;
        let f = bench.frames;
        if f > 60 {
            bench.samples.push(ms);
            bench.picks.push(pick_us);
        }
        if f == 300 {
            bench.samples.sort_by(f64::total_cmp);
            bench.picks.sort_by(f64::total_cmp);
            println!(
                "regions={} hit_P95={:.2}us P99={:.3}ms",
                b.games[b.current].view.regions.len(),
                bench.picks[227],
                bench.samples[237]
            );
            println!(
                "physical={}x{}",
                window.physical_width(),
                window.physical_height()
            );
            println!(
                "map replay n=240 P95={:.3}ms visible_tiles=1 CPU_index={}B GPU_index={}B palette_upload={}B",
                bench.samples[227],
                b.atlas.raster.pixels.len() * 4,
                b.atlas.raster.pixels.len() * if b.atlas.features.len() > 65535 { 4 } else { 2 },
                bench.bytes
            );
            exit.write(AppExit::Success);
            return;
        }
        b.cam.zoom(
            ORIGIN + SIZE * 0.5,
            if f % 60 < 30 { 1.02 } else { 1. / 1.02 },
        );
        b.cam.pan(Vec2::new(1., 0.));
        if f % 30 == 0 {
            b.epoch();
            b.layer = (b.layer + 1) % 4;
        }
        b.dirty = true;
    }
}
#[allow(clippy::too_many_arguments)]
fn input(
    mut board: ResMut<Board>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut window: Single<&mut Window>,
    mut ime: MessageReader<bevy::window::Ime>,
    mut wheel: MessageReader<MouseWheel>,
    mut keyboard: MessageReader<KeyboardInput>,
    time: Res<Time>,
) {
    let b = &mut *board;
    if b.remote.is_some() {
        keyboard.clear();
        wheel.clear();
        return;
    }
    if b.bench.is_some() {
        return;
    }
    if window.ime_enabled != b.search.is_some() {
        window.ime_enabled = b.search.is_some();
        window.ime_position = Vec2::new(80., 50.) / SCREEN * window.size();
    }
    if b.strategy {
        let p = window
            .cursor_position()
            .map_or(Vec2::NEG_ONE, |p| p / window.size() * SCREEN);
        let pressed = mouse.pressed(MouseButton::Left);
        if b.office.active || !b.map_input(p) || !b.map_input(b.pointer) {
            b.dirty |= p != b.pointer || pressed != b.pressed;
        }
        b.pointer = p;
        b.pressed = pressed;
    }
    b.dirty |= b.skin.keys(&keys);
    let delta = wheel.read().map(|e| e.y).sum::<f32>();
    if b.strategy && b.search.is_none() {
        let click = window
            .cursor_position()
            .filter(|_| mouse.just_pressed(MouseButton::Left))
            .map(|p| p / window.size() * SCREEN);
        if !b.office.active && b.objective_input(&keys, click, delta) {
            keyboard.clear();
            return;
        }
        if b.office_input(&keys, click, delta) {
            keyboard.clear();
            return;
        }
    }
    if b.strategy
        && mouse.just_pressed(MouseButton::Left)
        && let Some(p) = window.cursor_position().map(|p| p / window.size() * SCREEN)
        && b.click_control(p)
    {
        b.dirty = true;
        keyboard.clear();
        return;
    }
    if let Some(q) = &mut b.search {
        for e in ime.read() {
            if let bevy::window::Ime::Commit { value, .. } = e {
                q.extend(
                    value
                        .chars()
                        .take(24usize.saturating_sub(q.chars().count())),
                );
            }
        }
        for e in keyboard.read().filter(|e| e.state.is_pressed()) {
            if let Some(t) = &e.text {
                q.extend(
                    t.chars()
                        .filter(|c| !c.is_control())
                        .take(24usize.saturating_sub(q.chars().count())),
                );
            }
        }
        if keys.just_pressed(KeyCode::Backspace) {
            q.pop();
        }
        if keys.just_pressed(KeyCode::Escape) {
            b.search = None;
        }
        if keys.just_pressed(KeyCode::Enter)
            && let Some(q) = b.search.take()
            && !q.is_empty()
        {
            b.locate(&q);
        }
        b.dirty = true;
        return;
    }
    keyboard.clear();
    if keys.just_pressed(KeyCode::KeyF) {
        b.begin_search();
        b.dirty = true;
        return;
    }
    if !mouse.pressed(MouseButton::Right) {
        b.drag = None;
    }
    if let Some(p) = window.cursor_position().map(|p| p / window.size() * SCREEN) {
        if b.map_input(p) {
            if delta != 0. {
                b.cam.zoom(p, 1.18f32.powf(delta.clamp(-4., 4.)));
                b.dirty = true;
            }
            if mouse.pressed(MouseButton::Right)
                && (mouse.just_pressed(MouseButton::Right) || b.drag.is_some())
                && let Some(prev) = b.drag.replace(p)
                && prev != p
            {
                b.cam.pan(p - prev);
                b.dirty = true;
            }
            let hit = b.hit(p);
            if hit != b.hover {
                b.hover = hit;
                b.dirty = true;
            }
            if mouse.just_pressed(MouseButton::Left) && !b.counter_click(p) {
                b.selected = hit;
                if b.strategy && !b.military {
                    b.collapsed =
                        hit == 0 || !b.view().regions.contains_key(b.key(hit).unwrap_or(""));
                    if !b.collapsed && p.x >= 900. {
                        b.cam.offset.x += b.map_area().center().x - p.x;
                    }
                }
                b.dirty = true;
            }
        } else {
            b.drag = None;
            if b.hover != 0 {
                b.hover = 0;
                b.dirty = true;
            }
            if !b.strategy
                && mouse.just_pressed(MouseButton::Left)
                && p.y >= 18.
                && p.y < 57.
                && p.x >= 432.
                && p.x < 912.
            {
                b.layer = ((p.x - 432.) / 120.) as usize;
                b.dirty = true;
            }
        }
    }
    for (i, k) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ]
    .iter()
    .enumerate()
    {
        if keys.just_pressed(*k) {
            b.layer = i;
            b.dirty = true;
        }
    }
    for k in keys.get_just_pressed() {
        if (!b.strategy || b.military || *k == KeyCode::Period) && b.army_key(*k) {
            b.dirty = true;
            continue;
        }
        let multiple = b.games.len() > 1;
        let game = &mut b.games[b.current];
        match k {
            KeyCode::KeyI if b.strategy && game.view.army.is_some() => {
                b.collapsed = false;
                b.military = !b.military
            }
            KeyCode::Tab if multiple => b.epoch(),
            KeyCode::Tab if b.strategy => b.collapsed = !b.collapsed,
            KeyCode::KeyC if b.worker.is_some() => {
                b.speed = 0;
                b.dispatch(MapJob::Cycle);
            }
            KeyCode::KeyC => {
                game.host.cycle();
                b.refresh(Ok(()), "已切换席位");
                if b.strategy {
                    b.init_strategy();
                }
                b.reset_army();
            }
            KeyCode::KeyL => b.local = !b.local,
            KeyCode::KeyN => b.labels = !b.labels,
            KeyCode::Home => {
                b.cam = CameraMap::new(b.atlas.raster.size, b.atlas.raster.wrap_x, b.strategy)
            }
            KeyCode::Period => b.advance(1),
            KeyCode::Space => b.advance(24 - (b.view().tick % 24) as u32),
            KeyCode::KeyT => {
                b.speed = match b.speed {
                    0 => 1,
                    1 => 2,
                    2 => 4,
                    _ => 0,
                };
                b.elapsed = 0.;
            }
            KeyCode::F5 | KeyCode::F6 | KeyCode::F8 | KeyCode::F9 => b.save_key(*k),
            KeyCode::KeyR => {
                if let Some(id) = b.key(b.selected).map(str::to_owned)
                    && let Some(bp) = b.view().regions.get(&id).and_then(|r| r.repair)
                {
                    let target = (bp + 1000) % 11000;
                    if b.host().clocked() {
                        if let Some(region) = b.host().region(&id) {
                            b.queue_order(
                                game_session::map_view::StrategyOrder::Repair(region, target),
                                "修复",
                            );
                        }
                    } else {
                        let r = b.games[b.current].host.repair(&id, target);
                        b.refresh(r, "修复设置已更新");
                    }
                } else {
                    b.message = "仅能调整本席控制的陆区".into();
                }
            }
            _ => continue,
        }
        b.dirty = true;
    }
    if b.worker.is_some() {
        b.drive_clock((time.elapsed_secs_f64() * 1000.) as u64);
    } else if b.host().clocked() {
        b.advance_clock(None, (time.elapsed_secs_f64() * 1000.) as u64);
    } else if b.speed > 0 {
        b.elapsed += time.delta_secs() * b.speed as f32;
        let n = b.elapsed.floor() as u32;
        if n > 0 {
            b.elapsed -= n as f32;
            b.advance(n);
        }
    }
}

#[derive(Component, Default)]
struct Ink;
fn point(p: Vec2, z: f32) -> Transform {
    Transform::from_xyz(p.x - 640., 360. - p.y, z)
}
fn color(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
struct Canvas<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    art: &'a mut art::Library,
    images: &'a mut Assets<Image>,
    font: Handle<Font>,
}
impl Canvas<'_, '_, '_> {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.commands.spawn((
            Ink,
            Sprite::from_color(color(c), Vec2::new(w, h)),
            point(Vec2::new(x + w / 2., y + h / 2.), 3.),
        ));
    }
    fn label(&mut self, x: f32, y: f32, size: f32, c: u32, s: impl Into<String>) {
        self.commands.spawn((
            Ink,
            Text2d::new(s),
            TextFont {
                font: self.font.clone(),
                font_size: size,
                ..default()
            },
            TextColor(color(c)),
            Anchor::CENTER_LEFT,
            point(Vec2::new(x, y), 6.),
        ));
    }
    fn route(&mut self, mut a: Vec2, mut b: Vec2, area: Rect) {
        let d = b - a;
        let mut lo = 0f32;
        let mut hi = 1f32;
        for i in 0..2 {
            if d[i] == 0. {
                if a[i] < area.min[i] || a[i] > area.max[i] {
                    return;
                }
            } else {
                let x = (area.min[i] - a[i]) / d[i];
                let y = (area.max[i] - a[i]) / d[i];
                lo = lo.max(x.min(y));
                hi = hi.min(x.max(y));
            }
        }
        if lo >= hi {
            return;
        }
        b = a + d * hi;
        a += d * lo;
        self.commands.spawn((
            Ink,
            Sprite::from_color(color(0xa43e28), Vec2::new(a.distance(b), 3.)),
            point((a + b) * 0.5, 2.).with_rotation(Quat::from_rotation_z(-d.to_angle())),
        ));
        for angle in [-0.55, 0.55] {
            let v = Vec2::from_angle(-d.to_angle() + angle);
            self.commands.spawn((
                Ink,
                Sprite::from_color(color(0xa43e28), Vec2::new(12., 3.)),
                point(b - Vec2::new(v.x, -v.y) * 6., 2.)
                    .with_rotation(Quat::from_rotation_z(v.to_angle())),
            ));
        }
    }
}
fn draw(
    mut commands: Commands,
    mut board: ResMut<Board>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<Ink>>,
    mut library: ResMut<art::Library>,
) {
    let b = &mut *board;
    if !b.dirty {
        return;
    }
    b.dirty = false;
    let m = materials.get_mut(&b.material).unwrap();
    m.camera = Vec4::new(
        b.cam.offset.x,
        b.cam.offset.y,
        b.cam.scale,
        f32::from(b.cam.wrap),
    );
    m.selection = UVec4::new(
        b.selected,
        b.hover,
        if b.office.active { 2 } else { 0 },
        if b.strategy { 1 + b.layer as u32 } else { 0 },
    );
    if b.palette_layer != Some(b.layer) {
        b.palette_layer = Some(b.layer);
        let palette = if let Some(cache) = &b.games[b.current].palettes[b.layer] {
            cache.clone()
        } else {
            let bytes = b.palette();
            b.games[b.current].palettes[b.layer] = Some(bytes.clone());
            bytes
        };
        if images.get(&m.styles).unwrap().data.as_ref() != Some(&palette) {
            if let Some(bench) = &mut b.bench {
                bench.bytes += palette.len();
            }
            images.get_mut(&m.styles).unwrap().data = Some(palette);
        }
    }
    if b.strategy {
        let mini = materials.get_mut(&b.mini).unwrap();
        mini.camera = Vec4::new(
            b.cam.offset.x,
            b.cam.offset.y,
            b.cam.scale,
            f32::from(b.cam.wrap),
        );
        mini.selection = UVec4::new(
            b.selected,
            0,
            if b.remote.is_some()
                || b.collapsed
                || b.military
                || b.office.active
                || b.objectives.open
            {
                2
            } else {
                1
            },
            1,
        );
    }
    for e in old.iter() {
        commands.entity(e).despawn();
    }
    library.begin(b.pointer, b.pressed);
    let mut c = Canvas {
        art: &mut library,
        images: &mut images,
        commands: &mut commands,
        font: b.font.clone(),
    };
    let v = b.view();
    if let Some(link) = &b.remote {
        link.draw(b, &mut c);
    } else if b.strategy {
        if b.office.active {
            b.draw_office(&mut c);
            c.art.report();
            return;
        }
        if b.objectives.open && b.view().campaign.is_some() {
            b.draw_objectives(&mut c);
            c.art.report();
            return;
        }
        b.header(&mut c);
    } else {
        c.label(
            20.,
            34.,
            26.,
            PAPER,
            b.skin.text(
                "ui:map",
                if b.battle().is_some() {
                    "陆战演练"
                } else if b.demo {
                    "北海沿岸"
                } else {
                    "区域地图"
                },
            ),
        );
        c.label(
            155.,
            35.,
            16.,
            GREEN,
            format!(
                "{}   {:02} {}    /    {}",
                v.date,
                v.tick % 24,
                b.skin.text("ui:hours", "时"),
                b.name(&v.seat)
            ),
        );
        for (i, title) in LAYERS.iter().enumerate() {
            let title = b.skin.text(
                ["ui:owner", "ui:control", "ui:stock", "ui:routes"][i],
                title,
            );
            let x = 432. + 120. * i as f32;
            let on = i == b.layer;
            c.rect(x, 18., 115., 39., if on { GOLD } else { 0x233c45 });
            c.label(
                x + 12.,
                37.,
                16.,
                if on { INK } else { DIM },
                format!("{}  {title}", i + 1),
            );
        }
        c.rect(936., 18., 324., 656., 0x1e353e);
    }
    if b.remote.is_none() && !b.collapsed {
        if b.military && v.army.is_some() {
            b.army_panel(&mut c);
        } else {
            c.label(
                958.,
                46.,
                16.,
                GREEN,
                if b.strategy {
                    if v.army.is_some() {
                        "选区情报     /     I   切换军令".into()
                    } else {
                        format!("选区情报     /     {}", v.start)
                    }
                } else {
                    format!("开局   {}     {}/{}", v.start, b.current + 1, b.games.len())
                },
            );
            c.rect(958., 71., 280., 1., 0x40555b);
            let mut info = vec![];
            if let Some(k) = b.key(b.selected) {
                let place = b.atlas.places.iter().find(|p| p.region == k);
                if b.strategy {
                    let terrain = &b.atlas.features[b.selected as usize - 1].terrain;
                    let tile = match terrain.as_str() {
                        "sea" | "ocean" => "deep_sea",
                        "ridge" | "basalt" | "mountain" => "rock",
                        "shore" | "atoll" => "palm",
                        "marsh" => "marsh",
                        "forest" => "woodland",
                        _ => "farmland",
                    };
                    c.plate("image_frame", [1151., 78., 95., 77.], 2.);
                    c.picture(tile, [1157., 84., 83., 65.], 2.4);
                }
                c.label(
                    958.,
                    106.,
                    strategy::fit(b.name(k), if b.strategy { 180. } else { 280. }, 27.),
                    PAPER,
                    b.name(k),
                );
                let port = b
                    .atlas
                    .places
                    .iter()
                    .filter(|p| p.region == k)
                    .find_map(|p| p.port.as_deref())
                    .map(|sea| format!("港口 · {}", b.name(sea)));
                c.label(
                    958.,
                    141.,
                    strategy::fit(
                        port.as_deref().unwrap_or(k),
                        if b.strategy { 184. } else { 280. },
                        16.,
                    ),
                    GOLD,
                    if b.strategy {
                        if let Some(label) = &port {
                            label.as_str()
                        } else if b.atlas.projection != "grid" {
                            match b.atlas.features[b.selected as usize - 1].terrain.as_str() {
                                "shore" => "海岸",
                                "ridge" => "山脊",
                                "atoll" => "环礁",
                                "marsh" => "湿地",
                                "basalt" => "火山岩地",
                                "water" | "sea" => "海域",
                                "generic" => "陆地",
                                other => other,
                            }
                        } else {
                            "地区示意图"
                        }
                    } else {
                        place.map_or(k, |p| p.display(&v.start, "local"))
                    },
                );
                if let Some(r) = v.regions.get(k) {
                    info.push(format!(
                        "归属    {}       控制    {}",
                        b.name(&r.owner),
                        b.name(&r.controller)
                    ));
                    if let Some(province) = v.province(k) {
                        info.push(format!(
                            "行政 {} · 本席控制 {}/{} 块",
                            b.name(province.id),
                            province.controlled,
                            province.members.len()
                        ));
                        let label = if province.total_stock().is_some() {
                            "区内总库存"
                        } else {
                            "区内可见库存"
                        };
                        info.push(format!(
                            "{label} {} · 未知 {} 块",
                            province.visible_stock, province.unknown
                        ));
                    } else {
                        info.push(
                            if r.admin.is_empty() {
                                "剧本未提供地理边界"
                            } else {
                                "共用行政占位 · 未划分省份"
                            }
                            .into(),
                        );
                    }
                    info.push(format!(
                        "接壤    {} 区     {}    {}",
                        r.adjacent.len(),
                        b.name(&v.primary),
                        r.stock.map_or("未知".into(), |n| n.to_string())
                    ));
                    info.push(r.repair.map_or("仅控制方可查看生产".into(), |bp| {
                        format!("修复    {}%      R  调整 10%", bp / 100)
                    }));
                    if let Some((a, z, n)) = v.routes.iter().find(|(a, z, _)| a == k || z == k) {
                        info.push(format!("{} → {}    {n} 吨/日", b.name(a), b.name(z)));
                    } else if !r.claims.is_empty() {
                        info.push(format!(
                            "主张    {}",
                            r.claims
                                .iter()
                                .map(|k| b.name(k))
                                .collect::<Vec<_>>()
                                .join("、")
                        ));
                    } else if r.units > 0 {
                        info.push(format!("本席驻区单位    {}", r.units));
                    }
                } else {
                    info.push("水域    无陆地库存".into());
                }
            } else {
                c.label(958., 110., 23., PAPER, "选择地图上的区域");
            }
            for (i, line) in info.iter().enumerate() {
                c.label(
                    958.,
                    185. + (if info.len() > 5 { 27. } else { 32. }) * i as f32,
                    strategy::fit(line, 280., 17.),
                    PAPER,
                    line,
                );
            }
            c.rect(958., 341., 280., 1., 0x40555b);
            c.label(
                958.,
                369.,
                16.,
                GOLD,
                match b.layer {
                    2 => "浅黄 → 深绿    0 至 120+ 吨",
                    3 => "橙色港区    箭头指向收货地",
                    _ => "实线  归属界     虚线  控制界",
                },
            );
            c.label(
                958.,
                396.,
                15.,
                DIM,
                if b.layer == 2 {
                    "反斜纹为未知库存"
                } else {
                    "斜纹表示归属与控制不同"
                },
            );
            if !b.strategy {
                for (i, line) in [
                    "Tab  切开局      C  切席位",
                    "空格  结算日     T  暂停 / 调速",
                    "F  搜城市          L  切换地名",
                    "N  显隐地名      Home  全景",
                    "F5  保存            F9  读档",
                ]
                .iter()
                .enumerate()
                {
                    c.label(958., 442. + 30. * i as f32, 16., PAPER, *line);
                }
            }
        }
    }
    if !b.strategy {
        c.rect(958., 585., 280., 1., 0x40555b);
        c.label(
            958.,
            613.,
            15.,
            GREEN,
            if b.speed == 0 {
                "已暂停".into()
            } else {
                format!("每秒推进 {} 小时", b.speed)
            },
        );
        c.label(958., 645., 15., DIM, &b.message);
        c.label(
            20.,
            697.,
            15.,
            DIM,
            format!(
                "{}      {:.1}×      {}",
                b.skin.text("ui:controls", "滚轮缩放   右键平移   左键选区"),
                b.cam.scale / b.cam.fit,
                b.key(b.hover).map_or("", |k| b.name(k))
            ),
        );
        c.label(
            677.,
            697.,
            14.,
            DIM,
            if b.battle().is_some() {
                b.skin.text("ui:front", "红线为交战边界  ·  虚构演练")
            } else if b.demo {
                b.skin
                    .text("ui:coast", "现代简化岸线  ·  演示分区与经济数据")
            } else {
                b.skin.text("ui:coast", &b.atlas.signature.version)
            },
        );
    }
    b.skin.draw::<Ink>(
        c.commands,
        &b.font,
        Vec2::new(296., 342.),
        656.,
        super::panels::Facts {
            tick: v.tick,
            treasury: v.available,
            regions: v.regions.len(),
            events: v.events.as_ref(),
        },
    );
    if b.layer == 3 {
        let locate = |id: &str| {
            b.atlas
                .places
                .iter()
                .find(|p| p.region == id)
                .map(|p| b.place(p))
        };
        for (a, z, _) in &v.routes {
            if let (Some(start), Some(end)) = (locate(a), locate(z)) {
                c.route(start, end, b.map_area());
            }
        }
    }
    let places = b.visible();
    let mut used = places
        .iter()
        .map(|p| Rect::from_center_size(b.place(p), Vec2::splat(12.)))
        .collect::<Vec<_>>();
    b.counters(&mut c, &mut used);
    let markers = b.markers();
    for p in places {
        let pos = b.place(p);
        let selected = b.index(&p.region) == b.selected;
        let text = if b.local {
            p.display(&v.start, "local")
        } else {
            b.skin.text(&p.id, p.display(&v.start, "zh"))
        };
        let w = text
            .chars()
            .map(|c| if c.is_ascii() { 10. } else { 16. })
            .sum::<f32>()
            + 14.;
        let x = pos.x;
        let y = pos.y;
        let covered = markers
            .iter()
            .any(|(_, s, _)| (pos - *s).abs().cmple(Vec2::new(26., 17.)).all());
        if !covered {
            if b.strategy
                && selected
                && b.map_input(pos - Vec2::splat(17.))
                && b.map_input(pos + Vec2::splat(17.))
            {
                c.picture("target_ring_selected", [x - 17., y - 17., 34., 34.], 2.5);
            }
            c.rect(x - 4., y - 4., 8., 8., INK);
            c.rect(x - 2., y - 2., 4., 4., if selected { GOLD } else { PAPER });
        }
        for dx in [10., -w - 10., 32., -w - 32., 56., -w - 56.] {
            let r = Rect::from_corners(Vec2::new(x + dx, y - 12.), Vec2::new(x + dx + w, y + 12.));
            if !b.map_input(r.min)
                || !b.map_input(r.max)
                || used.iter().any(|old| !old.intersect(r).is_empty())
            {
                continue;
            }
            used.push(r);
            if b.strategy {
                c.plate(
                    if selected {
                        "place_label_selected"
                    } else {
                        "place_label"
                    },
                    [r.min.x, r.min.y, w, 24.],
                    3.7,
                );
            } else {
                c.rect(r.min.x, r.min.y, w, 24., if selected { GOLD } else { INK });
            }
            c.label(
                r.min.x + 7.,
                y,
                15.,
                if selected {
                    if b.strategy { GOLD } else { INK }
                } else {
                    PAPER
                },
                text,
            );
            break;
        }
    }
    c.art.report();
    if let Some(q) = &b.search
        && !b.strategy
    {
        c.rect(20., 10., 402., 52., INK);
        c.label(24., 36., 16., GOLD, format!("搜索  {q}_    Enter 确认"));
    }
}

#[test]
fn smooth_pick_preserves_islands_and_wraps() {
    let mut r = game_content::map::Raster {
        size: [5, 5],
        wrap_x: true,
        pixels: vec![1; 25],
        segments: vec![],
    };
    r.pixels[10] = 2;
    for x in [0.5, 5.5, -4.5] {
        assert_eq!(smooth_pick(&r, Vec2::new(x, 2.5)), 2);
        assert_eq!(smooth_pick(&r, Vec2::new(x + 0.49, 2.99)), 1);
    }
}

#[test]
fn m07_cursor_anchor_at_four_dpi_scales() {
    for dpi in [1., 1.25, 1.5, 2.] {
        let mut c = CameraMap::new([957, 637], false, false);
        c.pan(Vec2::new(21., -10.));
        let p = Vec2::new(437., 338.) * dpi;
        let logical = p / (SCREEN * dpi) * SCREEN;
        let anchor = c.inverse(logical);
        for scale in [2., 1.5, 0.7, 1.3] {
            c.zoom(logical, scale);
            assert!((c.screen(anchor) * dpi - p).length() < 1.);
        }
        assert!(!c.viewport.contains(Vec2::new(945., 122.)));
        let mut full = CameraMap::new([5632, 2048], true, true);
        assert_eq!(full.viewport.size(), SCREEN);
        let cursor = Vec2::new(1170., 546.);
        let world = full.inverse(cursor);
        full.zoom(cursor, 3.);
        assert!(full.screen(world).distance(cursor) < 0.01);
    }
}
