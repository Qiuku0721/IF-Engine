//! Synthetic three-region map. The same geometry drives pixels and picking.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub const ORIGIN: Vec2 = Vec2::new(32., 108.);
pub const SIZE: Vec2 = Vec2::new(512., 420.);
pub const MARGIN: Vec2 = Vec2::new(72., 72.);
pub const CENTERS: [Vec2; 3] = [
    Vec2::new(153., 205.),
    Vec2::new(365., 111.),
    Vec2::new(353., 315.),
];

fn wave(t: f32) -> f32 {
    (t * 0.032).sin() * 11. + (t * 0.077).cos() * 6. + (t * 0.24).sin() * 2.
}
fn boundaries(p: Vec2) -> (f32, f32, f32) {
    (
        p.x - 241. - 0.16 * (p.y - 195.) - wave(p.y),
        p.y - 215. - wave(p.x),
        p.x - 466. - wave(p.y * 1.6) - 38. * (p.y * 0.024).cos(),
    )
}
pub fn pick(p: Vec2) -> Option<usize> {
    let (a, b, sea) = boundaries(p);
    if sea > 0. {
        None
    } else if a < 0. {
        Some(0)
    } else if b < 0. {
        Some(1)
    } else {
        Some(2)
    }
}

#[test]
fn region_centers_and_sea_are_pickable() {
    for (i, p) in CENTERS.iter().enumerate() {
        assert_eq!(pick(*p), Some(i));
        for offset in [MARGIN, -MARGIN] {
            let screen = ORIGIN + *p + offset;
            assert!(Rect::from_corners(ORIGIN, ORIGIN + SIZE).contains(screen));
            assert_eq!(pick(screen - ORIGIN - offset), Some(i));
        }
    }
    assert_eq!(pick(Vec2::new(510., 50.)), None);
}

pub fn texture() -> Image {
    let size = (SIZE + MARGIN * 2.).as_uvec2();
    let mut pixels = Vec::with_capacity((size.x * size.y * 4) as usize);
    for y in 0..size.y {
        for x in 0..size.x {
            let p = Vec2::new(x as f32, y as f32) - MARGIN;
            let (a, b, sea) = boundaries(p);
            let area = pick(p);
            let mut rgb = match area {
                None => [23, 51, 67],
                Some(0) => [47, 94, 83],
                Some(1) => [67, 81, 91],
                _ => [92, 83, 63],
            };
            let height = (p.x * 0.029 + wave(p.y * 0.32) * 0.07).sin()
                + (p.y * 0.038).cos()
                + 0.45 * ((p.x + p.y) * 0.049).sin();
            let contour = if area.is_some() && (height * 5.).fract().abs() < 0.09 {
                10
            } else {
                0
            };
            let grid = if x % 48 == 0 || y % 48 == 0 { 7 } else { 0 };
            let grain = ((x * 73 + y * 257 + x * y * 31) % 11) as i32 - 5;
            let shade = contour + grid + grain + (height * 3.) as i32;
            if sea.abs() < 1.6 || (area.is_some() && (a.abs() < 1.3 || (a > 0. && b.abs() < 1.3))) {
                rgb = [167, 175, 149];
            }
            if (p.y - 305. + p.x * 0.46 - wave(p.x * 0.76)).abs() < 3.5 && sea < 0. {
                rgb = [44, 96, 121];
            }
            for c in rgb {
                pixels.push((c + shade).clamp(0, 255) as u8);
            }
            pixels.push(255);
        }
    }
    Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
