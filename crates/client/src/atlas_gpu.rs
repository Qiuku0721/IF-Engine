//! Shared map material and matching CPU picking for the game and research viewer.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
    sprite_render::Material2d,
};
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(crate) struct MapMaterial {
    #[uniform(0)]
    pub(crate) camera: Vec4,
    #[uniform(1)]
    pub(crate) selection: UVec4,
    #[texture(2, sample_type = "u_int")]
    pub(crate) ids: Handle<Image>,
    #[texture(3, sample_type = "u_int")]
    pub(crate) styles: Handle<Image>,
    #[texture(4)]
    pub(crate) ground: Handle<Image>,
    #[texture(5)]
    pub(crate) ocean: Handle<Image>,
    #[texture(6)]
    pub(crate) palm: Handle<Image>,
    #[texture(7)]
    pub(crate) woodland: Handle<Image>,
    #[texture(8)]
    pub(crate) rock: Handle<Image>,
    #[texture(9)]
    pub(crate) farmland: Handle<Image>,
    #[texture(10)]
    pub(crate) town: Handle<Image>,
    #[texture(11)]
    pub(crate) marsh: Handle<Image>,
    #[texture(12)]
    pub(crate) shallow: Handle<Image>,
    #[texture(14)]
    pub(crate) village: Handle<Image>,
    #[texture(15)]
    pub(crate) harbor: Handle<Image>,
    #[texture(13, sample_type = "u_int")]
    pub(crate) landmarks: Handle<Image>,
}
impl Material2d for MapMaterial {
    fn fragment_shader() -> ShaderRef {
        concat!("embedded://", env!("CARGO_CRATE_NAME"), "/atlas.wgsl").into()
    }
}
// Match contour() in atlas.wgsl so a click follows the visible boundary.
pub(crate) fn smooth_pick(r: &game_content::map::Raster, q: Vec2) -> u32 {
    let at = |p: Vec2| r.pick(p.x.into(), p.y.into()).unwrap_or(0);
    let raw = at(q);
    let base = (q - 0.5).floor() + 0.5;
    let ids = [base, base + Vec2::X, base + Vec2::Y, base + Vec2::ONE].map(at);
    if raw == 0 || ids == [raw; 4] {
        return raw;
    }
    let weights = |t: f32| {
        let u = 1. - t;
        [
            u * u * u,
            4. - 6. * t * t + 3. * t * t * t,
            4. - 6. * u * u + 3. * u * u * u,
            t * t * t,
        ]
        .map(|w| w / 6.)
    };
    let mut scores = [0f32; 4];
    for (y, wy) in weights(q.y - base.y).into_iter().enumerate() {
        for (x, wx) in weights(q.x - base.x).into_iter().enumerate() {
            let j = at(base + Vec2::new(x as f32 - 1., y as f32 - 1.));
            for (k, id) in ids.iter().enumerate() {
                if j == *id {
                    scores[k] += wx * wy;
                }
            }
        }
    }
    // Preserve single-cell islands. A pure cubic spline gives their centre
    // only 4/9 coverage, allowing the surrounding sea to win.
    let t = q - base;
    let linear = [
        (1. - t.x) * (1. - t.y),
        t.x * (1. - t.y),
        (1. - t.x) * t.y,
        t.x * t.y,
    ];
    for (k, id) in ids.iter().enumerate() {
        for (j, w) in ids.iter().zip(linear) {
            if id == j {
                scores[k] += 0.25 * w;
            }
        }
    }
    let (mut best, mut hi) = (raw, 0.);
    for (id, score) in ids.into_iter().zip(scores) {
        if id != 0 && (score > hi || (score == hi && id == raw)) {
            best = id;
            hi = score;
        }
    }
    best
}

pub(crate) fn texture(size: [u32; 2], data: Vec<u8>, format: TextureFormat) -> Image {
    Image::new(
        Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::default(),
    )
}
