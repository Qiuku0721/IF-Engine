use super::*;
use std::io::Cursor;

record!(Segment {
    x: u32,
    y: u32,
    vertical: bool,
    sides: [u32; 2]
});
record!(Raster {size:[u32;2],wrap_x:bool,pixels:Vec<u32>,segments:Vec<Segment>});

impl Raster {
    pub fn index(&self, x: u32, y: u32) -> u32 {
        self.pixels[(y * self.size[0] + x) as usize]
    }
    pub fn pick(&self, mut x: f64, y: f64) -> Option<u32> {
        let [w, h] = self.size;
        if self.wrap_x {
            x = x.rem_euclid(w as f64);
        }
        (x >= 0. && x < w as f64 && y >= 0. && y < h as f64)
            .then(|| self.index(x.floor() as u32, y.floor() as u32))
    }
    pub fn hash(&self) -> String {
        let mut h = blake3::Hasher::new();
        for chunk in self.pixels.chunks(4096) {
            let bytes = chunk
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>();
            h.update(&bytes);
        }
        h.finalize().to_hex().to_string()
    }
    pub fn pairs(&self) -> Set<[u32; 2]> {
        self.segments.iter().map(|s| s.sides).collect()
    }
    pub fn lengths(&self) -> Table<[u32; 2], usize> {
        let mut out = Table::new();
        for s in &self.segments {
            *out.entry(s.sides).or_default() += 1;
        }
        out
    }
    pub fn packed(&self, wide: bool) -> Result<Vec<u8>> {
        if wide {
            Ok(self.pixels.iter().flat_map(|x| x.to_le_bytes()).collect())
        } else {
            let mut bytes = Vec::with_capacity(self.pixels.len() * 2);
            for &i in &self.pixels {
                bytes.extend(
                    u16::try_from(i)
                        .map_err(|_| "index requires R32Uint")?
                        .to_le_bytes(),
                );
            }
            Ok(bytes)
        }
    }
    pub(super) fn compile(
        src: &Source,
        png: impl FnOnce(&str) -> Result<Vec<u8>>,
        features: &[Feature],
        block: u32,
    ) -> Result<(Self, Vec<String>)> {
        require(block > 0, "block must be positive")?;
        let [w, h] = src.size;
        let pixels = match &src.geometry {
            Geometry::Rgb { file } => {
                require(
                    Path::new(file)
                        .file_name()
                        .is_some_and(|s| s == file.as_str()),
                    "expected sibling PNG file",
                )?;
                decode(png(file)?, src.size, features).map_err(|e| format!("{file}: {e}"))?
            }
            Geometry::Vector { fill, polygons } => vector(src, fill, polygons, features)?,
        };
        let mut raster = Raster {
            size: src.size,
            wrap_x: src.wrap_x,
            pixels,
            segments: vec![],
        };
        let mut warnings = vec![];
        raster.components(features, &mut warnings)?;
        for top in (0..h).step_by(block as usize) {
            for left in (0..w).step_by(block as usize) {
                for y in top..h.min(top.saturating_add(block)) {
                    for x in left..w.min(left.saturating_add(block)) {
                        let a = raster.index(x, y);
                        if a == 0 {
                            continue;
                        }
                        for (nx, ny, vertical) in [(x + 1, y, true), (x, y + 1, false)] {
                            if ny >= h || (nx >= w && !src.wrap_x) {
                                continue;
                            }
                            let b = raster.index(nx % w, ny);
                            if b != 0 && b != a {
                                raster.segments.push(Segment {
                                    x: nx,
                                    y: ny,
                                    vertical,
                                    sides: [a.min(b), a.max(b)],
                                });
                            }
                        }
                    }
                }
            }
        }
        raster
            .segments
            .sort_unstable_by_key(|s| (s.y, s.x, s.vertical));
        for ([a, b], n) in raster.lengths() {
            if n < 3 {
                warnings.push(format!(
                    "short edge {} / {}: {n}",
                    features[a as usize - 1].id,
                    features[b as usize - 1].id
                ));
            }
        }
        Ok((raster, warnings))
    }
    fn components(&self, features: &[Feature], warnings: &mut Vec<String>) -> Result<()> {
        let [w, h] = self.size;
        let mut visited = vec![false; self.pixels.len()];
        let mut counts = vec![0; features.len()];
        let mut stack = vec![];
        for (i, &v) in self.pixels.iter().enumerate() {
            if v == 0 || visited[i] {
                continue;
            }
            let f = &features[v as usize - 1];
            let count = &mut counts[v as usize - 1];
            *count += 1;
            require(
                *count == 1 || f.multipart,
                format!("{} disconnected at {},{}", f.id, i as u32 % w, i as u32 / w),
            )?;
            stack.push(i);
            visited[i] = true;
            let mut n = 0;
            let mut interior = false;
            while let Some(j) = stack.pop() {
                n += 1;
                let (x, y) = (j as u32 % w, j as u32 / w);
                let mut degree = 0;
                for (a, b) in [
                    (
                        if x == 0 && self.wrap_x {
                            w - 1
                        } else {
                            x.wrapping_sub(1)
                        },
                        y,
                    ),
                    (if x + 1 == w && self.wrap_x { 0 } else { x + 1 }, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ] {
                    if a >= w || b >= h {
                        continue;
                    }
                    let t = (b * w + a) as usize;
                    if self.pixels[t] == v {
                        degree += 1;
                        if !visited[t] {
                            visited[t] = true;
                            stack.push(t);
                        }
                    }
                }
                interior |= degree == 4;
            }
            if n <= 3 || !interior {
                warnings.push(format!(
                    "tiny/thin component {} at {},{} ({n} pixels)",
                    f.id,
                    i as u32 % w,
                    i as u32 / w
                ));
            }
        }
        for (f, n) in features.iter().zip(counts) {
            require(n > 0, format!("no pixels for {}", f.id))?;
        }
        Ok(())
    }
}

fn decode(bytes: Vec<u8>, size: [u32; 2], features: &[Feature]) -> Result<Vec<u32>> {
    let mut r = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|e| e.to_string())?;
    let info = r.info();
    require(
        [info.width, info.height] == size
            && info.color_type == png::ColorType::Rgb
            && info.bit_depth == png::BitDepth::Eight
            && info.animation_control.is_none()
            && info.trns.is_none(),
        "expected lossless opaque RGB8 PNG of declared size",
    )?;
    let mut bytes = vec![0; r.output_buffer_size().ok_or("PNG too large")?];
    r.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    let mut palette = Table::from([(0, 0)]);
    for (i, f) in features.iter().enumerate() {
        palette.insert(f.rgb, i as u32 + 1);
    }
    bytes
        .chunks_exact(3)
        .enumerate()
        .map(|(i, p)| {
            let c = u32::from_be_bytes([0, p[0], p[1], p[2]]);
            palette.get(&c).copied().ok_or_else(|| {
                format!(
                    "unknown RGB {c:06X} at {},{}",
                    i as u32 % size[0],
                    i as u32 / size[0]
                )
            })
        })
        .collect()
}

// Rings and district seeds use thousandths of a pixel. Even/odd scan conversion
// at pixel centers gives shared edges a consistent half-open ownership rule.
fn vector(
    src: &Source,
    fill: &str,
    polygons: &[Polygon],
    features: &[Feature],
) -> Result<Vec<u32>> {
    let [w, h] = src.size;
    let id = |s: &str| {
        features
            .binary_search_by(|f| f.id.as_str().cmp(s))
            .map(|i| i as u32 + 1)
            .map_err(|_| format!("unknown vector feature {s}"))
    };
    let background = if fill.is_empty() { 0 } else { id(fill)? };
    let mut out = vec![background; (w * h) as usize];
    for poly in polygons {
        src.evidence(&poly.source)?;
        let seeds = poly
            .regions
            .iter()
            .map(|(key, &p)| Ok((id(key)?, p)))
            .collect::<Result<Vec<_>>>()?;
        let valid = |p: &[i32; 2]| p.iter().all(|a| a.unsigned_abs() <= 100_000_000);
        require(
            !seeds.is_empty()
                && seeds.iter().all(|(k, p)| *k != background && valid(p))
                && !poly.rings.is_empty()
                && poly
                    .rings
                    .iter()
                    .all(|r| r.len() >= 4 && r.first() == r.last() && r.iter().all(valid)),
            "invalid vector seed or unclosed ring",
        )?;
        let mut rows = vec![vec![]; h as usize];
        for edge in poly.rings.iter().flat_map(|r| r.windows(2)) {
            let [[x1, y1], [x2, y2]] = [edge[0].map(i64::from), edge[1].map(i64::from)];
            let bound = |y: i64| ((y + 499).div_euclid(1000)).clamp(0, i64::from(h));
            for y in bound(y1.min(y2))..bound(y1.max(y2)) {
                let dy = y2 - y1;
                let num = (x1 - 500) * dy + (1000 * y + 500 - y1) * (x2 - x1);
                let x = -(-num * dy.signum()).div_euclid(1000 * dy.abs());
                rows[y as usize].push(x.clamp(0, w.into()) as u32);
            }
        }
        for (y, mut hits) in rows.into_iter().enumerate() {
            hits.sort_unstable();
            require(hits.len() % 2 == 0, "odd vector intersections")?;
            for pair in hits.chunks_exact(2) {
                for x in pair[0]..pair[1] {
                    let slot = &mut out[y * w as usize + x as usize];
                    let k = seeds
                        .iter()
                        .min_by_key(|(_, p)| {
                            let dx = 1000 * i64::from(x) + 500 - i64::from(p[0]);
                            let dy = 1000 * y as i64 + 500 - i64::from(p[1]);
                            dx * dx + dy * dy
                        })
                        .unwrap()
                        .0;
                    if *slot != background && *slot != k {
                        return Err(format!("overlapping polygons at {x},{y}"));
                    }
                    *slot = k;
                }
            }
        }
    }
    Ok(out)
}
