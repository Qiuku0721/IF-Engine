//! A single catalog of published PNGs. Only images used by the live screen are decoded.
use super::*;
use bevy::sprite::{BorderRect, SpriteImageMode, TextureSlicer};
use std::collections::HashMap;

pub(super) fn bytes(key: &str) -> Option<&'static [u8]> {
    include!(concat!(env!("OUT_DIR"), "/catalog.rs"))
}

pub(super) fn wide(key: &str) -> bool {
    bytes(key).is_some_and(|png| {
        png[16..20] == 576u32.to_be_bytes() && png[20..24] == 240u32.to_be_bytes()
    })
}

#[derive(Resource, Default)]
pub(super) struct Library {
    textures: HashMap<String, (Handle<Image>, bool)>,
    pointer: Vec2,
    pressed: bool,
}

impl Library {
    pub fn begin(&mut self, pointer: Vec2, pressed: bool) {
        self.pointer = pointer;
        self.pressed = pressed;
        self.textures.retain(|_, (_, used)| std::mem::take(used));
    }
    pub fn report(&self) {
        if std::env::var_os("IF_ART_TRACE").is_none() {
            return;
        }
        let mut names = self.textures.keys().collect::<Vec<_>>();
        names.sort();
        let size: usize = names
            .iter()
            .map(|k| {
                let b = bytes(k).unwrap();
                let dim = |i| u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
                dim(16) * dim(20) * 4
            })
            .sum();
        eprintln!("screen texture cache rgba={size} {names:?}");
    }
    fn get(&mut self, images: &mut Assets<Image>, key: &str) -> Handle<Image> {
        if let Some((h, used)) = self.textures.get_mut(key) {
            *used = true;
            return h.clone();
        }
        let h = strategy::png(
            images,
            bytes(key).unwrap_or_else(|| panic!("missing artwork {key}")),
        );
        self.textures.insert(key.to_owned(), (h.clone(), true));
        h
    }
}

impl Canvas<'_, '_, '_> {
    pub(super) fn picture(&mut self, key: &str, [x, y, w, h]: [f32; 4], z: f32) {
        let image = self.art.get(self.images, key);
        self.commands.spawn((
            Ink,
            Sprite {
                image,
                custom_size: Some(Vec2::new(w, h)),
                ..default()
            },
            point(Vec2::new(x + w / 2., y + h / 2.), z),
        ));
    }
    pub(super) fn plate(&mut self, key: &str, [x, y, w, h]: [f32; 4], z: f32) {
        let image = self.art.get(self.images, key);
        self.commands.spawn((
            Ink,
            Sprite {
                image,
                custom_size: Some(Vec2::new(w, h)),
                image_mode: SpriteImageMode::Sliced(TextureSlicer {
                    border: BorderRect::all(24.),
                    max_corner_scale: 0.58,
                    ..default()
                }),
                ..default()
            },
            point(Vec2::new(x + w / 2., y + h / 2.), z),
        ));
    }
    pub(super) fn over(&self, [x, y, w, h]: [f32; 4]) -> bool {
        Rect::new(x, y, x + w, y + h).contains(self.art.pointer)
    }
    pub(super) fn button(&mut self, key: &str, area: [f32; 4], selected: bool) {
        let state = if self.over(area) {
            if self.art.pressed {
                "_pressed"
            } else {
                "_hover"
            }
        } else if selected {
            "_selected"
        } else {
            ""
        };
        self.plate(&format!("{key}{state}"), area, 3.6);
    }
    pub(super) fn backdrop(&mut self) {
        self.picture("steel_worn", [0., 0., 1280., 720.], 0.);
        self.plate("resource_bar", [5., 3., 1270., 62.], 0.6);
        self.plate("resource_bar", [5., 675., 1270., 45.], 0.6);
    }
}
