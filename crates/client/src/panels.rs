//! A read-only side panel shared by the map and the regional desk.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    sprite::Anchor,
};
use game_content::{PanelValue, Resources};
use std::{collections::BTreeMap, sync::Arc};

pub struct Skin {
    ui: Arc<Resources>,
    images: BTreeMap<(bool, String), (Handle<Image>, Vec2)>,
    locale: String,
    page: usize,
}
pub struct Facts<'a> {
    pub tick: u64,
    pub treasury: u64,
    pub regions: usize,
    pub events: Option<&'a game_session::RuleView>,
}

fn color(rgb: u32) -> Color {
    Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
const PAPER: u32 = 0xfff2d5;
const MUTED: u32 = 0xb7cdd0;
const GOLD: u32 = 0xffcd79;
const MINT: u32 = 0x89dfc6;

impl Skin {
    pub fn new(selection: &super::Selection, images: &mut Assets<Image>) -> Self {
        let ui = selection
            .0
            .as_ref()
            .map(|c| c.opening.profile().resources.clone())
            .unwrap_or_default();
        let mut handles = BTreeMap::new();
        for (icon, table) in [(false, &ui.images), (true, &ui.icons)] {
            for (key, picture) in table {
                let size = Vec2::new(picture.width as f32, picture.height as f32);
                let handle = images.add(Image::new(
                    Extent3d {
                        width: picture.width,
                        height: picture.height,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    picture.rgba.clone(),
                    TextureFormat::Rgba8UnormSrgb,
                    RenderAssetUsages::default(),
                ));
                handles.insert((icon, key.clone()), (handle, size));
            }
        }
        Self {
            ui,
            images: handles,
            locale: selection.1.clone(),
            page: 0,
        }
    }

    pub fn visible(&self) -> bool {
        self.page < self.ui.panels.len()
    }
    pub fn expanded(&self) -> bool {
        !self.ui.panels.is_empty()
    }
    pub fn keys(&mut self, keys: &ButtonInput<KeyCode>) -> bool {
        let mut changed = false;
        if keys.just_pressed(KeyCode::F2) {
            let locales = self.ui.locales().collect::<Vec<_>>();
            if !locales.is_empty() {
                let mut tag = self.locale.as_str();
                let next = loop {
                    if let Some(i) = locales.iter().position(|s| *s == tag) {
                        break (i + 1) % locales.len();
                    }
                    let Some((parent, _)) = tag.rsplit_once('-') else {
                        break 0;
                    };
                    tag = parent;
                };
                self.locale = locales[next].into();
                changed = true;
            }
        }
        if keys.just_pressed(KeyCode::F3) && self.expanded() {
            self.page = (self.page + 1) % (self.ui.panels.len() + 1);
            changed = true;
        }
        changed
    }
    pub fn text<'a>(&'a self, k: &str, fallback: &'a str) -> &'a str {
        self.ui.text(&self.locale, k, fallback)
    }
    fn label<'a>(&'a self, k: &'a str) -> &'a str {
        self.text(k, k)
    }

    pub fn draw<M: Component + Default>(
        &self,
        cmd: &mut Commands,
        font: &Handle<Font>,
        origin: Vec2,
        height: f32,
        facts: Facts,
    ) {
        let Some(p) = self.ui.panels.values().nth(self.page) else {
            return;
        };
        let point = |x, y, z| Transform::from_xyz(origin.x + x, origin.y - y, z);
        for (y, h, tint) in [
            (0., height, 0x192f39),
            (0., 3., GOLD),
            (height - 46., 1., 0x38535a),
        ] {
            cmd.spawn((
                M::default(),
                Sprite::from_color(color(tint), Vec2::new(324., h)),
                point(162., y + h / 2., 20.),
            ));
        }
        for (icon, key, area, x, y) in [
            (true, &p.icon, Vec2::splat(40.), 38., 42.),
            (false, &p.image, Vec2::new(288., 120.), 162., 138.),
        ] {
            if let Some(k) = key {
                let (handle, size) = &self.images[&(icon, k.clone())];
                let mut sprite = Sprite::from_image(handle.clone());
                sprite.custom_size = Some(*size * (area / *size).min_element());
                cmd.spawn((M::default(), sprite, point(x, y, 22.)));
            }
        }
        let mut line = |x: f32, y: f32, sz: f32, tint: u32, width: f32, value: &str| {
            let estimate = |s: &str| {
                s.chars()
                    .map(|c| if c.is_ascii() { 0.59 } else { 1. })
                    .sum::<f32>()
            };
            // Leave one pixel for rounding so a fitted row keeps its last glyph.
            let scale = sz.min((width - 1.) / estimate(value).max(1.)).max(12.);
            let mut text = String::new();
            let mut used = 0.;
            for ch in value.chars() {
                used += scale * if ch.is_ascii() { 0.59 } else { 1. };
                if used > width {
                    text.pop();
                    text.push('…');
                    break;
                }
                text.push(ch);
            }
            cmd.spawn((
                M::default(),
                Text2d::new(text),
                TextFont {
                    font: font.clone(),
                    font_size: scale,
                    ..default()
                },
                TextColor(color(tint)),
                Anchor::CENTER_LEFT,
                point(x, y, 23.),
            ));
        };
        let left = if p.icon.is_some() { 70. } else { 18. };
        line(left, 42., 21., PAPER, 306. - left, self.label(&p.title));
        let mut y = if p.image.is_some() { 224. } else { 92. };
        if let Some(body) = &p.body {
            for s in wrap(self.label(body), 34, 3) {
                line(18., y, 15., MUTED, 288., &s);
                y += 21.;
            }
            y += 16.;
        }
        let pending = facts.events.map_or(&[][..], |e| e.pending.as_slice());
        for r in &p.rows {
            let number = match r.value {
                PanelValue::Treasury => facts.treasury,
                PanelValue::Hour => facts.tick,
                PanelValue::Pending => pending.len() as u64,
                PanelValue::Regions => facts.regions as u64,
            };
            let unit = r.unit.as_ref().map_or("", |k| self.label(k));
            line(18., y, 15., MUTED, 145., self.label(&r.label));
            line(175., y, 18., MINT, 131., &format!("{number} {unit}"));
            y += 32.;
        }
        if p.inbox {
            y += 10.;
            line(18., y, 15., GOLD, 288., self.text("ui:inbox", "议案"));
            y += 27.;
            if let Some(item) = pending.first() {
                let title = (self.text(&item.key, &item.title), 17., PAPER);
                let options = item.options.iter().map(|option| {
                    (
                        self.text(&option.key, &option.title),
                        14.,
                        if option.available { MINT } else { MUTED },
                    )
                });
                for (i, (caption, size, tint)) in std::iter::once(title).chain(options).enumerate()
                {
                    if y > height - 58. {
                        break;
                    }
                    let slots = 1 + ((height - 58. - y) / 23.) as usize;
                    for row in agenda_lines(caption, slots, item.options.len() - i) {
                        line(18., y, size, tint, 288., &row);
                        y += 23.;
                    }
                }
            } else {
                line(18., y, 15., MUTED, 288., self.text("ui:empty", "暂无待办"));
            }
        }
        line(
            18.,
            height - 23.,
            14.,
            MINT,
            155.,
            &format!(
                "F2  {}  {}",
                self.text("ui:language", "语言"),
                self.locale.to_ascii_uppercase()
            ),
        );
        line(
            182.,
            height - 23.,
            14.,
            GOLD,
            124.,
            &format!(
                "F3  {}  {}/{}",
                self.text("ui:panels", "面板"),
                self.page + 1,
                self.ui.panels.len()
            ),
        );
    }
}

fn agenda_lines(caption: &str, slots: usize, remaining: usize) -> Vec<String> {
    // At 12 px the panel fits 40 Latin or 20 full-width characters.
    // Reserve a line per following choice before wrapping the current one.
    wrap(caption, 40, slots.saturating_sub(remaining).clamp(1, 3))
}

fn wrap(text: &str, width: usize, limit: usize) -> Vec<String> {
    let mut lines = vec![];
    let mut current = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let w = if ch.is_ascii() { 1 } else { 2 };
        if used + w > width {
            if lines.len() + 1 == limit {
                current.pop();
                current.push('…');
                break;
            }
            if !ch.is_whitespace()
                && ch.is_ascii()
                && let Some((prefix, word)) = current.rsplit_once(' ')
            {
                lines.push(prefix.into());
                current = word.into();
                used = current
                    .chars()
                    .map(|c| if c.is_ascii() { 1 } else { 2 })
                    .sum();
            } else {
                lines.push(std::mem::take(&mut current));
                used = 0;
            }
        }
        if used > 0 || ch != ' ' {
            current.push(ch);
            used += w;
        }
    }
    lines.push(current);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_locale_and_hiding_panel_only_changes_local_presentation() {
        let packs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let c = game_content::Content::load(&[packs.join("base"), packs.join("sample.bulletin")])
            .unwrap();
        let selection = crate::Selection(Some(c), "en-gb".into(), None);
        let mut skin = Skin::new(&selection, &mut Assets::default());
        let mut press = |key| {
            let mut keys = ButtonInput::default();
            keys.press(key);
            assert!(skin.keys(&keys));
            (skin.label("base:mill").to_owned(), skin.page)
        };
        assert_eq!(press(KeyCode::F3), ("Mill".into(), 1));
        assert_eq!(press(KeyCode::F2), ("磨坊区".into(), 1));
        assert_eq!(press(KeyCode::F3), ("磨坊区".into(), 0));
        assert_eq!(press(KeyCode::F2), ("Mill".into(), 0));
    }
    #[test]
    fn captions_wrap_words_and_fit_the_panel() {
        assert_eq!(wrap("One word. Two", 8, 3), ["One", "word.", "Two"]);
        assert_eq!(wrap("测试中文换行", 4, 2), ["测试", "中…"]);
    }
    #[test]
    fn long_agenda_choices_fit_without_hiding_later_options() {
        let text = "Spend 4 units of water cleaning the nets to double collection for 6 days";
        assert_eq!(agenda_lines(text, 4, 1).join(" "), text);
        let short = agenda_lines(text, 2, 1);
        assert_eq!(short.len(), 1);
        assert!(short[0].ends_with('…'));
        let zh = "消耗 4 份水清洗凝露网，接下来 6 天集水量翻倍";
        assert_eq!(agenda_lines(zh, 3, 1).concat(), zh);
    }
}
