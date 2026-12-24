use super::*;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use game_content::map::{Feature, Raster, Signature, Style};

const SPEEDS: [u32; 4] = [0, 1, 2, 4];
const BRASS: u32 = 0xb28b52;

pub(super) fn png(images: &mut Assets<Image>, bytes: &[u8]) -> Handle<Image> {
    images.add(
        Image::from_buffer(
            bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::linear(),
            default(),
        )
        .expect("frozen map art"),
    )
}
pub(super) fn terrain(images: &mut Assets<Image>, active: bool, bytes: &[u8]) -> Handle<Image> {
    if active {
        png(images, bytes)
    } else {
        images.add(Image::default())
    }
}
pub(super) fn icons(images: &mut Assets<Image>) -> Vec<Handle<Image>> {
    macro_rules! icon {
        ($id:literal) => {
            png(
                images,
                include_bytes!(concat!("../../../../art/round30/art.actions/", $id, ".png")),
            )
        };
    }
    vec![
        icon!("pause"),
        icon!("speed_low"),
        icon!("speed_mid"),
        icon!("speed_high"),
        icon!("next_hour"),
        icon!("next_day"),
        icon!("search"),
        icon!("home_map"),
    ]
}

pub(crate) fn flag(key: &str) -> [u32; 3] {
    let h = key
        .bytes()
        .fold(2166136261u32, |a, b| (a ^ b as u32).wrapping_mul(16777619));
    const DARK: [u32; 8] = [
        0x37445c, 0x77362c, 0x295347, 0x4b3d59, 0x4b6044, 0x273548, 0x714836, 0x285369,
    ];
    const LIGHT: [u32; 8] = [
        0xb65744, 0x528b8a, 0xd09a54, 0x7d92ac, 0x87905e, 0xb77565, 0x8b7798, 0xb1a274,
    ];
    [
        DARK[(h % 8) as usize],
        0xffe3aa,
        LIGHT[((h >> 8) % 8) as usize] + (h.rotate_left(12) & 0x0f0f0f),
    ]
}

// Display-only cells. Never compile the grid into a geography or change the save digest.
pub(super) fn schematic(
    opening: game_content::Validated,
    slot: &crate::Campaign,
) -> GameResult<(Atlas, Vec<Play>)> {
    let scenario = opening.scenario();
    let n = scenario.regions.len() as u32;
    let cols = (n as f32).sqrt().ceil() as u32;
    let rows = n.div_ceil(cols);
    let unit = (576 / rows).clamp(2, 256);
    let [w, h] = [cols * unit, rows * unit];
    let mut pixels = vec![0; (w * h) as usize];
    let mut features = Vec::new();
    let mut places = Vec::new();
    for (i, r) in scenario.regions.iter().enumerate() {
        let i = i as u32;
        let x = i % cols * unit;
        let y = i / cols * unit;
        let span = if i + 1 == n { w - x } else { unit };
        for row in y..y + unit {
            let start = (row * w + x) as usize;
            pixels[start..start + span as usize].fill(i + 1);
        }
        features.push(Feature {
            id: r.id.clone(),
            rgb: i + 1,
            kind: Kind::Land,
            terrain: "grid".into(),
            multipart: false,
        });
        places.push(Place {
            id: r.id.clone(),
            region: r.id.clone(),
            anchor: [x + span / 2, y + unit / 2],
            port: None,
            priority: 2,
            base: r.id.clone(),
            names: vec![],
            aliases: vec![],
            source: String::new(),
        });
    }
    let atlas = Atlas {
        projection: "grid".into(),
        raster: Raster {
            size: [w, h],
            wrap_x: false,
            pixels,
            segments: vec![],
        },
        places,
        features,
        style: Style {
            flags: default(),
            labels: default(),
            colors: scenario
                .countries
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    (
                        k.clone(),
                        [0x7aa597, 0x869bb0, 0xc2a574, 0xb68074, 0x9985a4, 0x96a66f]
                            .get(i)
                            .copied()
                            .unwrap_or_else(|| flag(k)[2]),
                    )
                })
                .collect(),
        },
        signature: Signature {
            version: "地区示意图".into(),
            scenario: opening.digest().to_string(),
            logic: default(),
            interaction: default(),
            appearance: default(),
        },
    };
    let host = MapHost::open_campaign(opening, &slot.country, Some(&slot.file))?;
    Ok((
        atlas,
        vec![Play {
            view: host.view()?,
            host,
            save: slot.file.clone(),
            palettes: default(),
        }],
    ))
}

impl Board {
    // Exercise the same controls used by pointer input, restoring the untouched
    // campaign before the renderer captures the selected country's opening.
    pub(super) fn answer_probe_events(&mut self) {
        if let Some(events) = self.host().domestic().unwrap().events {
            for e in events.pending {
                if let Some(option) = e.options.iter().find(|o| o.available) {
                    self.queue_order(
                        game_session::map_view::StrategyOrder::Event(e.instance, option.index),
                        "采纳",
                    );
                }
            }
        }
    }
    pub(super) fn check_strategy(&mut self) {
        assert!(!self.map_input(Vec2::new(400., 34.)));
        assert!(!self.map_input(Vec2::new(100., 694.)));
        assert!(!self.map_input(self.mini_bounds().center()));
        assert!(self.click_control(Vec2::new(750., 696.)));
        if !self.skin.visible() {
            assert!(self.map_input(Vec2::new(1180., 340.)));
        }
        assert!(self.click_control(Vec2::new(750., 696.)));
        let before = self.host().view().unwrap();
        let layer = self.layer;
        for i in 0..4 {
            assert!(self.click_control(Vec2::new(60. + 120. * i as f32, 695.)));
            assert_eq!(self.layer, i);
            assert!(!self.palette().is_empty());
        }
        self.layer = layer;
        for (i, speed) in SPEEDS.into_iter().enumerate() {
            assert!(self.click_control(Vec2::new(615. + 40. * i as f32, 32.)));
            assert_eq!(self.speed, speed);
        }
        if let Some(k) = before.regions.keys().next() {
            self.locate(k);
            assert_eq!(self.key(self.selected), Some(k.as_str()));
            assert_eq!(self.hit(self.map_area().center()), self.selected);
        }
        if let Some(p) = self.atlas.places.first() {
            let (key, region) = (p.id.clone(), self.index(&p.region));
            self.locate(&key);
            assert_eq!(self.selected, region);
        }
        if before
            .regions
            .values()
            .any(|r| r.owner == before.seat || r.controller == before.seat)
        {
            self.locate(&before.seat);
            let area = &before.regions[self.key(self.selected).unwrap()];
            assert!(area.owner == before.seat || area.controller == before.seat);
        }
        if !self.skin.visible() {
            assert!(self.click_control(self.mini_bounds().center()));
            assert!(
                self.cam
                    .inverse(self.map_area().center())
                    .distance(self.cam.extent * 0.5)
                    < 0.01
            );
        }
        assert!(self.click_control(Vec2::new(895., 32.)));
        assert_eq!(self.cam.scale, self.cam.fit);
        assert!(self.click_control(Vec2::new(775., 32.)));
        assert_eq!(self.view().tick, (before.tick + 1).min(before.end));
        assert!(self.click_control(Vec2::new(815., 32.)));
        let next = (before.tick + 1).min(before.end);
        let target = (next + 24 - next % 24).min(before.end);
        if self.view().tick < target {
            assert_eq!(self.speed, 0);
            assert!(self.message.contains("待决事项"), "{}", self.message);
            self.answer_probe_events();
            assert!(self.host().pending() > 0);
            assert!(self.click_control(Vec2::new(815., 32.)));
        }
        assert_eq!(self.view().tick, target, "{}", self.message);
        let game = &mut self.games[self.current];
        game.host.load(&game.save).unwrap();
        self.refresh(Ok(()), "");
        self.reset_army();
        assert_eq!(self.view(), &before);
    }
    pub(super) fn init_strategy(&mut self) {
        self.selected = self
            .view()
            .regions
            .iter()
            .find(|(_, r)| r.controller == self.view().seat)
            .or_else(|| {
                self.view()
                    .regions
                    .iter()
                    .find(|(_, r)| r.owner == self.view().seat)
            })
            .map_or(0, |(k, _)| self.index(k));
        self.message = if self.selected == 0 {
            "本席在地图上没有所属或控制区"
        } else {
            "左键选区   右键平移   滚轮缩放"
        }
        .into();
    }
    pub(super) fn begin_search(&mut self) {
        self.speed = 0;
        self.search = Some(String::new());
    }
    pub(super) fn locate(&mut self, term: &str) {
        let q = term.trim().to_lowercase();
        if q.is_empty() {
            return;
        }
        let exact = |k: &str| k.to_lowercase() == q || self.name(k).to_lowercase() == q;
        let partial =
            |k: &str| k.to_lowercase().contains(&q) || self.name(k).to_lowercase().contains(&q);
        let area = |matches: &dyn Fn(&str) -> bool| {
            self.atlas
                .features
                .iter()
                .find(|f| matches(&f.id))
                .or_else(|| {
                    self.atlas.features.iter().find(|f| {
                        self.view()
                            .regions
                            .get(&f.id)
                            .is_some_and(|r| matches(&r.owner) || matches(&r.controller))
                    })
                })
        };
        let place = self
            .atlas
            .places
            .iter()
            .find(|p| exact(&p.id) || p.base.to_lowercase() == q);
        let feature = area(&exact);
        let place = place.or_else(|| {
            if feature.is_none() {
                self.atlas
                    .places
                    .iter()
                    .find(|p| p.matches(&q) || partial(&p.id))
            } else {
                None
            }
        });
        let (id, anchor) = if let Some(p) = place {
            (self.index(&p.region), p.anchor)
        } else if let Some(f) = feature.or_else(|| area(&partial)) {
            let id = self.index(&f.id);
            let Some(a) = self
                .atlas
                .places
                .iter()
                .find(|p| p.region == f.id)
                .map(|p| p.anchor)
                .or_else(|| {
                    let w = self.atlas.raster.size[0];
                    self.atlas
                        .raster
                        .pixels
                        .iter()
                        .position(|&v| v == id)
                        .map(|i| [i as u32 % w, i as u32 / w])
                })
            else {
                self.message = "该区域没有可定位的像素".into();
                return;
            };
            (id, a)
        } else {
            self.message = "未找到城市、地区或国家".into();
            return;
        };
        self.selected = id;
        self.collapsed = false;
        self.cam.scale = self.cam.fit * 2.8;
        self.cam.offset =
            self.map_area().center() - (UVec2::from_array(anchor).as_vec2() + 0.5) * self.cam.scale;
        self.military = false;
        self.message = format!("已定位   {}", self.name(self.key(id).unwrap()));
    }
    pub(super) fn mini_bounds(&self) -> Rect {
        let scale = (Vec2::new(280., 154.) / self.cam.extent).min_element();
        Rect::from_center_size(Vec2::new(1098., 500.), self.cam.extent * scale)
    }
    pub(super) fn click_control(&mut self, p: Vec2) -> bool {
        let bounds = self.mini_bounds();
        if (702. ..802.).contains(&p.x) && p.y >= 680. {
            self.collapsed = !self.collapsed;
            return true;
        }
        if (self.collapsed || self.skin.visible()) && p.x >= 930. {
            return false;
        }
        if !self.military && bounds.contains(p) {
            let target = (p - bounds.min) / bounds.size() * self.cam.extent;
            self.cam.offset = self.map_area().center() - target * self.cam.scale;
        } else if (12. ..56.).contains(&p.y) && (596. ..916.).contains(&p.x) {
            self.search = None;
            match ((p.x - 596.) / 40.) as usize {
                i @ 0..=3 => {
                    self.speed = SPEEDS[i];
                    self.elapsed = 0.;
                }
                4 => {
                    self.speed = 0;
                    self.advance(1);
                }
                5 => {
                    self.speed = 0;
                    self.advance(24 - (self.view().tick % 24) as u32);
                }
                6 => self.begin_search(),
                _ => self.cam = CameraMap::new(self.atlas.raster.size, self.cam.wrap, true),
            }
        } else if p.y >= 678. && (20. ..500.).contains(&p.x) {
            self.layer = ((p.x - 20.) / 120.) as usize;
        } else if p.x >= 936. && p.y < 68. && self.view().army.is_some() {
            self.military = !self.military;
        } else {
            return false;
        }
        true
    }
    pub(super) fn header(&self, c: &mut Canvas) {
        let v = self.view();

        c.plate("resource_bar", [5., 3., 919., 62.], 0.6);
        c.plate("resource_bar", [5., 675., 1270., 45.], 0.6);
        if !self.collapsed {
            c.plate(
                "sidebar",
                [930., 5., 342., if self.military { 671. } else { 416. }],
                0.8,
            );
            c.plate("resource_bar", [944., 22., 315., 48.], 1.3);
            if !self.military {
                c.plate("group_box", [944., 160., 315., 185.], 1.2);
            }
            c.plate("resource_bar", [943., 586., 316., 78.], 1.2);
        }
        if let Some(q) = &self.search {
            let caption = format!("检索   {q}_");
            c.label(20., 33., fit(&caption, 392., 16.), GOLD, caption);
            c.label(434., 33., 14., PAPER, "Enter 定位   Esc 取消");
        } else {
            c.plate("flag_frame", [13., 9., 70., 50.], 2.);
            for x in [196., 303., 420., 588.] {
                c.rect(x, 14., 1., 39., BRASS);
            }
            for (key, x) in [("treasury", 201.), ("stock", 308.), ("calendar", 425.)] {
                c.picture(key, [x, 11., 21., 21.], 4.);
            }
            for (i, tint) in self
                .atlas
                .style
                .flags
                .get(&v.seat)
                .copied()
                .unwrap_or_else(|| flag(&v.seat))
                .into_iter()
                .enumerate()
            {
                c.rect(20., 16. + 12. * i as f32, 56., 12., tint);
            }
            let name = self.name(&v.seat);
            c.label(87., 34., fit(name, 104., 21.), PAPER, name);
            let stock: u128 = v
                .regions
                .values()
                .filter_map(|r| r.stock)
                .map(u128::from)
                .sum();
            for (x, title, value) in [
                (226., "可用资金", v.available.to_string()),
                (333., self.name(&v.primary), stock.to_string()),
                (449., "战局日期", format!("{} {:02}时", v.date, v.tick % 24)),
            ] {
                c.label(x, 21., fit(title, 100., 13.), DIM, title);
                c.label(
                    x,
                    43.,
                    fit(&value, if x > 400. { 140. } else { 100. }, 16.),
                    GOLD,
                    value,
                );
            }
        }
        for (i, icon) in self.icons.iter().enumerate() {
            let x = 596. + 40. * i as f32;
            c.button(
                "icon_button",
                [x, 14., 37., 40.],
                SPEEDS.get(i) == Some(&self.speed),
            );
            c.commands.spawn((
                Ink,
                Sprite {
                    image: icon.clone(),
                    custom_size: Some(Vec2::splat(27.)),
                    ..default()
                },
                point(Vec2::new(x + 18., 34.), 5.),
            ));
        }
        for (i, name) in LAYERS.iter().enumerate() {
            let name = self
                .skin
                .text(["ui:owner", "ui:control", "ui:stock", "ui:routes"][i], name);
            let x = 20. + 120. * i as f32;
            let active = self.layer == i;
            c.button("segment", [x, 680., 116., 36.], active);
            c.label(
                x + 12.,
                697.,
                fit(name, 78., 16.),
                if active { GOLD } else { PAPER },
                format!("{}  {name}", i + 1),
            );
        }
        if self.view().campaign.is_some() {
            c.button("action_button", [508., 680., 184., 36.], false);
            let alert = self
                .view()
                .campaign
                .as_ref()
                .and_then(|r| r.messages.last().filter(|m| m.day == r.day).map(|m| m.kind));
            use game_session::map_view::campaign::Notice;
            let title = match alert {
                Some(Notice::LastChance) => "G  目标期限预警",
                Some(Notice::Lost) => "G  目标失败",
                Some(Notice::Won) => "G  目标达成",
                Some(Notice::Final) => "G  查看战役结算",
                Some(Notice::Weekly) => "G  查看战局周报",
                Some(_) => "G  新战局消息",
                None => "G  国家目标与消息",
            };
            c.label(
                525.,
                697.,
                15.,
                if alert.is_some() { GREEN } else { GOLD },
                title,
            );
        } else {
            c.label(514., 697., 14., DIM, "F 检索    C 换席    N 地名");
        }
        c.button("action_button", [702., 680., 100., 36.], false);
        c.label(
            712.,
            697.,
            15.,
            GOLD,
            if self.collapsed {
                "Tab 情报"
            } else {
                "Tab 收起"
            },
        );
        if !self.collapsed {
            if !self.military {
                let bounds = self.mini_bounds();
                c.plate(
                    "minimap",
                    [
                        bounds.min.x - 8.,
                        bounds.min.y - 8.,
                        bounds.width() + 16.,
                        bounds.height() + 16.,
                    ],
                    2.,
                );
                c.rect(
                    bounds.min.x - 2.,
                    bounds.min.y - 2.,
                    bounds.width() + 4.,
                    bounds.height() + 4.,
                    BRASS,
                );
            }
            c.label(
                956.,
                602.,
                15.,
                GOLD,
                if self.speed == 0 {
                    "已暂停".into()
                } else {
                    format!("{} 小时 / 秒", self.speed)
                },
            );
            c.label(
                1070.,
                602.,
                14.,
                DIM,
                if self.remote.is_none() && self.host().pending() > 0 {
                    format!(
                        "本席待结算 {}  ·  按句点",
                        self.host()
                            .tickets()
                            .iter()
                            .filter(|t| t.receipt.is_none())
                            .count()
                    )
                } else {
                    format!("T 调速    {:.1}×", self.cam.scale / self.cam.fit)
                },
            );
            c.label(
                956.,
                624.,
                fit(&self.message, 286., 15.),
                PAPER,
                &self.message,
            );
            let status = self
                .key(self.hover)
                .map_or("空格  推进到次日", |k| self.name(k));
            c.label(956., 648., fit(status, 286., 14.), DIM, status);
        }
        c.button("action_button", [808., 680., 108., 36.], false);
        c.label(819., 697., 16., GOLD, "B  内政厅");
        c.button("action_button", [924., 680., 106., 36.], false);
        c.label(935., 697., 16., GOLD, "D  政务院");
        c.button("action_button", [1130., 680., 120., 36.], false);
        c.label(1144., 697., 16., GOLD, "K  指挥部");
        if v.army.is_some() {
            c.label(1038., 697., 15., GOLD, "I  军令");
        }
    }
}

pub(super) fn fit(s: &str, w: f32, size: f32) -> f32 {
    size.min(
        w / s
            .chars()
            .map(|c| if c.is_ascii() { 0.62 } else { 1. })
            .sum::<f32>(),
    )
}

#[test]
fn flags_are_stable_and_use_namespaces() {
    let keys = ["ember.isles:basalt", "ns:deu", "base:birch"];
    let flags: std::collections::BTreeSet<_> = keys.iter().map(|k| flag(k)).collect();
    assert_eq!(flags.len(), keys.len());
    assert_ne!(flag("a:seat"), flag("b:seat"));
}

#[test]
fn schematic_picks_all_regions_without_inventing_simulation_edges() {
    let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let opening = game_content::Content::load(&[packs.join("base")])
        .unwrap()
        .opening;
    let folder = std::env::temp_dir().join(format!("if-schematic-{}", std::process::id()));
    let slot = crate::Campaign {
        file: folder.join("world.json"),
        country: opening.scenario().countries[1].clone(),
    };
    game_session::campaign_tick(&opening, &slot.file, &slot.country, true).unwrap();
    let (atlas, mut games) = schematic(opening.clone(), &slot).unwrap();
    let game = &mut games[0];
    assert_eq!(game.view.seat, slot.country);
    assert_eq!(atlas.places.len(), game.view.regions.len());
    for place in &atlas.places {
        let [x, y] = place.anchor;
        let index = atlas.raster.pick(x.into(), y.into()).unwrap();
        assert_eq!(atlas.features[index as usize - 1].id, place.region);
        assert!(game.view.regions[&place.region].adjacent.is_empty());
    }
    game.host.step(24).unwrap();
    game.host.save(&slot.file).unwrap();
    let (_, resumed) = schematic(opening, &slot).unwrap();
    assert_eq!(resumed[0].view, game.host.view().unwrap());
    game.host
        .load(&slot.file.with_extension("backup.json"))
        .unwrap();
    assert_eq!(game.host.view().unwrap(), game.view);
    std::fs::remove_dir_all(folder).unwrap();
}
