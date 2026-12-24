//! Read-only 1936 research example. No campaign, mod installation or save path.
//! The local CShapes-derived inputs are excluded from the distributable game.
mod atlas_gpu;
use atlas_gpu::{MapMaterial, smooth_pick, texture};
use bevy::{
    asset::embedded_asset,
    camera::ScalingMode,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    input::mouse::MouseWheel,
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    sprite::{Anchor, BorderRect, SpriteImageMode, TextureSlicer},
    sprite_render::Material2dPlugin,
};
use game_content::map::Raster;
use serde_json::Value;
use std::fs;
const SCREEN: Vec2 = Vec2::new(1280., 720.);
const EXTENT: Vec2 = Vec2::new(5632., 2048.);
const VIEWS: [(&str, f32, f32, f32); 6] = [
    ("全球", 0., 13.5, 1.),
    ("西欧", 3., 48., 10.),
    ("东亚", 116., 34., 7.),
    ("东线", 32., 51., 7.),
    ("北非", 18., 30., 6.),
    ("太平洋", 173., 6., 3.),
];
const SEA: usize = 10618;
const BACKGROUND: usize = SEA + 1;
#[derive(Resource)]
struct Preview {
    raster: Raster,
    meta: Value,
    material: Handle<MapMaterial>,
    styles: Vec<Handle<Image>>,
    font: Handle<Font>,
    bar: Handle<Image>,
    card: Handle<Image>,
    button: Handle<Image>,
    zoom: f32,
    offset: Vec2,
    layer: usize,
    selected: usize,
    drag: Option<Vec2>,
    capture: bool,
}
impl Preview {
    fn preset(&mut self, i: usize) {
        let (_, lon, lat, z) = VIEWS[i];
        self.zoom = z * SCREEN.x / EXTENT.x;
        self.offset =
            SCREEN * 0.5 - Vec2::new((lon + 180.) / 360., (84. - lat) / 141.) * EXTENT * self.zoom;
        self.selected = 0;
    }
    fn hit(&self, p: Vec2) -> usize {
        if p.y < 66. || p.y >= 661. || self.selected != 0 && p.x >= 960. && p.y < 320. {
            return 0;
        }
        let id = smooth_pick(&self.raster, (p - self.offset) / self.zoom) as usize;
        if id >= SEA { 0 } else { id }
    }
}
fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "IF Engine · 1936 地理研究预览 · 非商业".into(),
            resolution: (1280, 720).into(),
            resizable: false,
            visible: !std::env::args().any(|a| a == "--capture"),
            ..default()
        }),
        ..default()
    }));
    embedded_asset!(&mut app, "atlas.wgsl");
    app.add_plugins(Material2dPlugin::<MapMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, (input, render, capture).chain())
        .run();
}
fn png(data: &[u8]) -> Image {
    Image::from_buffer(
        data,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        default(),
    )
    .unwrap()
}
fn art(key: &str) -> Option<&'static [u8]> {
    include!(concat!(env!("OUT_DIR"), "/catalog.rs"))
}
fn point(p: Vec2, z: f32) -> Transform {
    Transform::from_xyz(p.x - 640., 360. - p.y, z)
}
fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    let data = png(&fs::read("output/1936/preview.png").expect("missing local research data"))
        .try_into_dynamic()
        .unwrap()
        .to_rgb8();
    assert_eq!(data.dimensions(), (5632, 2048));
    let mut raster = Raster {
        size: [5632, 2048],
        wrap_x: true,
        segments: vec![],
        pixels: data
            .pixels()
            .map(|p| {
                let id = u16::from_be_bytes([p[0], p[1]]) as u32;
                if id == 0 { SEA as u32 } else { id }
            })
            .collect(),
    };
    assert_eq!(
        raster.hash(),
        "b3bc4465a6519005f21c6bab1e9867bb3c3f4d4e7b04b02d8a6828dea31a5bc9"
    );
    // The optional physical background has no playable ID or land edges.
    for (id, pixel) in raster.pixels.iter_mut().zip(data.pixels()) {
        if *id == SEA as u32 && pixel[2] == 255 {
            *id = BACKGROUND as u32;
        }
    }
    let meta: Value =
        serde_json::from_slice(&fs::read("output/1936/viewer.json").unwrap()).unwrap();
    let ids = images.add(texture(
        raster.size,
        raster.packed(false).unwrap(),
        TextureFormat::R16Uint,
    ));
    let rows = (BACKGROUND + 1).div_ceil(256);
    let mut styles = vec![];
    for layer in 0..3 {
        let mut buf = vec![0u32; rows * 2048];
        for i in 1..=BACKGROUND {
            let o = meta["owners"][i].as_u64().unwrap_or(0) as u32;
            let g = meta["groups"][i].as_u64().unwrap_or(0) as u32;
            let rgb = match o {
                0 => 0x8a9ba4,
                42 => 0x608abd,
                46 => 0x7e898b,
                60 => 0xb85f49,
                37 => 0xb06d6a,
                136 => 0xc5a04e,
                141 => 0xd6ab92,
                52 => 0x6a955c,
                _ => [
                    0x927658, 0x718d65, 0xb89a5a, 0x569d97, 0x87698d, 0xb28366, 0xaaa475, 0x809967,
                    0x6093ae,
                ][o as usize % 9],
            };
            let offset = i / 256 * 2048 + i % 256 * 4;
            let delta = match layer {
                0 => 0,
                1 => g * 37 % 51,
                _ => g * 37 % 34 + i as u32 * 71 % 18,
            };
            for k in 0..3 {
                buf[offset + k] = ((rgb >> (16 - 8 * k)) & 255) + delta;
            }
            buf[offset + 1024..offset + 1028].copy_from_slice(&[o, o, g, u32::from(i == SEA)]);
        }
        styles.push(images.add(texture(
            [256, rows as u32 * 2],
            buf.into_iter().flat_map(u32::to_le_bytes).collect(),
            TextureFormat::Rgba32Uint,
        )));
    }
    let landmarks = images.add(texture(
        [256, rows as u32],
        vec![0; rows * 4096],
        TextureFormat::Rgba32Uint,
    ));
    let mut img = |key: &str| images.add(png(art(key).unwrap()));
    let material = materials.add(MapMaterial {
        ids,
        landmarks,
        styles: styles[2].clone(),
        ground: img("grass"),
        ocean: img("deep_sea"),
        palm: img("palm"),
        rock: img("rock"),
        woodland: img("woodland"),
        farmland: img("farmland"),
        town: img("city"),
        marsh: img("marsh"),
        shallow: img("shallow"),
        village: img("village"),
        harbor: img("harbor"),
        selection: default(),
        camera: default(),
    });
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: 1280.,
                height: 720.,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(1280., 720.))),
        MeshMaterial2d(material.clone()),
        Transform::default(),
    ));
    let mut v = Preview {
        raster,
        meta,
        material,
        styles,
        bar: img("resource_bar"),
        card: img("sidebar"),
        button: img("segment"),
        font: fonts.add(
            Font::try_from_bytes(
                fs::read(
                    std::path::Path::new(&std::env::var_os("WINDIR").unwrap())
                        .join("Fonts/msyh.ttc"),
                )
                .unwrap(),
            )
            .unwrap(),
        ),
        zoom: 1.,
        offset: Vec2::ZERO,
        layer: 2,
        selected: 0,
        drag: None,
        capture: std::env::args().any(|a| a == "--capture"),
    };
    v.preset(1);
    if v.capture {
        v.selected = v.hit(SCREEN * 0.5);
        assert_ne!(v.selected, 0);
    }
    commands.insert_resource(v);
}
fn input(
    mut v: ResMut<Preview>,
    window: Single<&Window>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        v.selected = 0
    }
    if keys.just_pressed(KeyCode::Home) {
        v.preset(0)
    }
    for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
        .iter()
        .enumerate()
    {
        if keys.just_pressed(*k) {
            v.layer = i
        }
    }
    let delta = wheel.read().map(|e| e.y).sum::<f32>();
    let Some(p) = window.cursor_position().map(|p| p / window.size() * SCREEN) else {
        if v.drag.is_some() {
            v.drag = None;
        }
        return;
    };
    if mouse.just_pressed(MouseButton::Left) {
        if (10. ..56.).contains(&p.y) && (416. ..1052.).contains(&p.x) {
            v.preset(((p.x - 416.) / 106.) as usize)
        } else if p.y >= 668. && (14. ..368.).contains(&p.x) {
            v.layer = ((p.x - 14.) / 118.) as usize
        } else if v.selected != 0 && p.x > 960. && (66. ..320.).contains(&p.y) {
            if p.y < 130. {
                v.selected = 0
            }
        } else if (66. ..661.).contains(&p.y) {
            v.selected = v.hit(p)
        }
    }
    if !(66. ..661.).contains(&p.y) || v.selected != 0 && p.x > 960. && p.y < 320. {
        if v.drag.is_some() {
            v.drag = None;
        }
        return;
    }
    if delta != 0. {
        let world = (p - v.offset) / v.zoom;
        v.zoom = (v.zoom * 1.18f32.powf(delta)).clamp(SCREEN.x / EXTENT.x, 18.);
        v.offset = p - world * v.zoom;
    }
    if mouse.pressed(MouseButton::Right) {
        if let Some(prev) = v.drag.replace(p)
            && prev != p
        {
            v.offset += p - prev;
        }
    } else if v.drag.is_some() {
        v.drag = None
    }
    if v.is_changed() {
        v.offset.y = v.offset.y.clamp(120. - EXTENT.y * v.zoom, 600.)
    }
}
#[derive(Component)]
struct Overlay;
fn render(
    mut commands: Commands,
    v: Res<Preview>,
    mut materials: ResMut<Assets<MapMaterial>>,
    old: Query<Entity, With<Overlay>>,
) {
    if !v.is_changed() {
        return;
    }
    let mat = materials.get_mut(&v.material).unwrap();
    mat.camera = Vec4::new(v.offset.x, v.offset.y, v.zoom, 1.);
    mat.selection = UVec4::new(v.selected as u32, 0, 0, 5 + v.layer as u32);
    mat.styles = v.styles[v.layer].clone();
    for e in &old {
        commands.entity(e).despawn();
    }
    let mut plate = |image: &Handle<Image>, x: f32, y: f32, w: f32, h: f32, z: f32| {
        commands.spawn((
            Overlay,
            Sprite {
                image: image.clone(),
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
    };
    plate(&v.bar, 5., 4., 1060., 58., 1.);
    plate(&v.bar, 5., 663., 1070., 52., 1.);
    for i in 0..6 {
        plate(&v.button, 416. + 106. * i as f32, 12., 102., 42., 2.)
    }
    for i in 0..3 {
        plate(&v.button, 14. + 118. * i as f32, 670., 114., 38., 2.)
    }
    if v.selected != 0 {
        plate(&v.card, 963., 75., 305., 235., 2.)
    }
    plate(&v.bar, 1080., 663., 192., 52., 1.);
    let lat = 84. - (360. - v.offset.y) / v.zoom * 141. / EXTENT.y;
    let km_per_unit = 40075. * lat.clamp(-57., 84.).to_radians().cos() / EXTENT.x / v.zoom;
    let distance = [
        1., 2., 5., 10., 20., 50., 100., 200., 500., 1000., 2000., 5000.,
    ]
    .into_iter()
    .rev()
    .find(|n| n / km_per_unit < 155.)
    .unwrap_or(1.);
    let length = distance / km_per_unit;
    for (x, width, height) in [
        (1176., length, 2.),
        (1176. - length / 2., 2., 7.),
        (1176. + length / 2., 2., 7.),
    ] {
        commands.spawn((
            Overlay,
            Sprite::from_color(Color::srgb_u8(244, 202, 134), Vec2::new(width, height)),
            point(Vec2::new(x, 699.), 2.),
        ));
    }
    let mut text = |x: f32, y: f32, size: f32, content: &str, active: bool| {
        if (75. ..650.).contains(&y) && x < 960. {
            commands.spawn((
                Overlay,
                Sprite::from_color(
                    Color::srgba(0.03, 0.06, 0.08, 0.78),
                    Vec2::new(content.chars().count() as f32 * size + 12., 24.),
                ),
                point(
                    Vec2::new(x + content.chars().count() as f32 * size / 2., y),
                    3.,
                ),
            ));
        }
        commands.spawn((
            Overlay,
            Text2d::new(content),
            TextFont {
                font: v.font.clone(),
                font_size: size,
                ..default()
            },
            TextColor(if active {
                Color::srgb_u8(254, 198, 113)
            } else {
                Color::srgb_u8(245, 237, 213)
            }),
            Anchor::CENTER_LEFT,
            point(Vec2::new(x, y), 4.),
        ));
    };
    text(
        1123.,
        682.,
        14.,
        &format!("中心纬线  ≈ {distance} km"),
        false,
    );
    text(23., 32., 22., "1936 年 1 月 1 日", true);
    text(215., 32., 17., "全球地理研究预览", false);
    for (i, (n, ..)) in VIEWS.iter().enumerate() {
        text(434. + i as f32 * 106., 32., 17., n, false)
    }
    for (i, n) in ["疆界", "省份", "地块"].iter().enumerate() {
        text(
            32. + i as f32 * 118.,
            689.,
            17.,
            &format!("{}　{}", i + 1, n),
            i == v.layer,
        )
    }
    text(
        392.,
        689.,
        15.,
        "右键平移　滚轮缩放　左键选区　Esc 收起　Home 全球",
        false,
    );
    text(812., 689., 14., "CShapes 2.0 · CC BY-NC-SA 4.0", true);
    let mut used: Vec<Vec2> = vec![];
    for j in [
        42, 46, 37, 60, 136, 141, 1, 52, 47, 44, 39, 40, 35, 16, 142, 31, 123, 66, 65, 45, 49, 51,
        59, 55, 43, 48, 56, 140, 160, 122, 144, 138, 125, 5, 107, 100, 158, 147,
    ] {
        let a = &v.meta["anchors"][j - 1];
        let mut p = v.offset
            + Vec2::new(a[0].as_f64().unwrap() as f32, a[1].as_f64().unwrap() as f32) * v.zoom;
        let width = EXTENT.x * v.zoom;
        p.x += ((640. - p.x) / width).round() * width;
        if !(20. ..1180.).contains(&p.x)
            || !(80. ..645.).contains(&p.y)
            || v.selected != 0 && p.x > 855. && p.y < 330.
            || used
                .iter()
                .any(|q| (q.x - p.x).abs() < 104. && (q.y - p.y).abs() < 30.)
        {
            continue;
        }
        used.push(p);
        text(
            p.x + 1.,
            p.y + 1.,
            17.,
            v.meta["zh"][j].as_str().unwrap(),
            false,
        );
    }
    if v.selected != 0 {
        let j = v.selected;
        let g = &v.meta["groups"][j];
        let o = v.meta["owners"][j].as_u64().unwrap() as usize;
        text(985., 108., 18., "选区情报　　　× 收起", true);
        text(985., 148., 18., v.meta["zh"][o].as_str().unwrap(), false);
        text(985., 186., 16., &format!("省份 P{g}　·　地块 R{j}"), false);
        text(
            985.,
            223.,
            16.,
            &format!(
                "陆地接壤　{} 块",
                v.meta["adj"][j].as_array().unwrap().len()
            ),
            false,
        );
        text(985., 268., 14., "试划边界　·　未判定通行权", true);
    }
}
fn capture(mut frames: Local<u32>, mut commands: Commands, v: Res<Preview>) {
    if !v.capture {
        return;
    }
    *frames += 1;
    // Let Bevy finish all asynchronous screenshot work before changing the view.
    if *frames == 100 || *frames == 135 || *frames == 170 {
        let shot = *frames;

        commands.spawn(Screenshot::primary_window()).observe(
            move |event: On<ScreenshotCaptured>,
                  mut exit: MessageWriter<AppExit>,
                  mut preview: ResMut<Preview>| {
                event
                    .image
                    .clone()
                    .try_into_dynamic()
                    .unwrap()
                    .to_rgb8()
                    .save(match shot {
                        100 => "output/1936/bevy.png",
                        135 => "output/1936/bevy-asia.png",
                        _ => "output/1936/bevy-world.png",
                    })
                    .unwrap();
                match shot {
                    100 => {
                        preview.preset(2);
                        preview.layer = 1;
                    }
                    135 => {
                        preview.preset(0);
                        preview.layer = 0;
                    }
                    _ => {
                        exit.write(AppExit::Success);
                    }
                }
            },
        );
    }
}
