//! Local presentation data. No simulation queries, scripts or command bindings.
use super::{Manifest, Profile, Result, requirement, strict, valid_key};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Cursor};

type Table<T> = BTreeMap<String, T>;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Catalog {
    locales: Table<String>,
    images: Table<String>,
    icons: Table<String>,
    panels: Table<Panel>,
    replaces: Table<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub title: String,
    pub image: Option<String>,
    pub icon: Option<String>,
    pub body: Option<String>,
    #[serde(default)]
    pub rows: Vec<PanelRow>,
    #[serde(default)]
    pub inbox: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PanelRow {
    pub label: String,
    pub value: PanelValue,
    pub unit: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelValue {
    Hour,
    Treasury,
    Regions,
    Pending,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Resources {
    pub(crate) blobs: Table<Vec<u8>>,
    pub sources: Table<String>,
    texts: Table<Table<String>>,
    pub images: Table<Picture>,
    pub icons: Table<Picture>,
    pub panels: Table<Panel>,
}

pub fn locale_tag(tag: &str) -> Result<String> {
    if tag.len() > 32
        || !tag.split('-').enumerate().all(|(i, part)| {
            (1..=8).contains(&part.len())
                && if i == 0 {
                    part.len() >= 2 && part.bytes().all(|b| b.is_ascii_alphabetic())
                } else {
                    part.bytes().all(|b| b.is_ascii_alphanumeric())
                }
        })
    {
        return Err(format!("invalid locale {tag}"));
    }
    Ok(tag.to_ascii_lowercase())
}

impl Resources {
    pub fn locales(&self) -> impl Iterator<Item = &str> {
        self.texts.keys().map(String::as_str)
    }
    /// Callers normalize the locale once with locale_tag. Never change the source object.
    pub fn text<'a>(&'a self, mut locale: &str, key: &str, fallback: &'a str) -> &'a str {
        loop {
            if let Some(value) = self.texts.get(locale).and_then(|m| m.get(key)) {
                return value;
            }
            let Some((parent, _)) = locale.rsplit_once('-') else {
                break;
            };
            locale = parent;
        }
        self.texts
            .get("zh")
            .and_then(|m| m.get(key))
            .map_or(fallback, String::as_str)
    }

    pub fn localized(&self, locale: &str) -> Table<String> {
        self.texts
            .values()
            .flat_map(|t| t.keys())
            .map(|k| (k.clone(), self.text(locale, k, k).into()))
            .collect()
    }

    fn check(&self) -> Result<()> {
        for (id, p) in &self.panels {
            let source = &self.sources[&format!("panels/{id}")];
            if p.rows.len() > 4 {
                return Err(format!("{source}: {id} exceeds four rows"));
            }
            for k in std::iter::once(&p.title).chain(&p.body).chain(
                p.rows
                    .iter()
                    .flat_map(|r| std::iter::once(&r.label).chain(&r.unit)),
            ) {
                if !self.texts.values().any(|t| t.contains_key(k)) {
                    return Err(format!("{source}: {id} missing text {k}"));
                }
            }
            for (kind, key, assets) in [
                ("image", &p.image, &self.images),
                ("icon", &p.icon, &self.icons),
            ] {
                if let Some(k) = key
                    && !assets.contains_key(k)
                {
                    return Err(format!("{source}: {id} missing {kind} {k}"));
                }
            }
        }
        Ok(())
    }
}

fn decode(data: &[u8], limit: u32) -> Result<Picture> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    if info.width > limit
        || info.height > limit
        || info.animation_control.is_some()
        || info.bit_depth == png::BitDepth::Sixteen
    {
        return Err(format!(
            "expected static PNG up to {limit}x{limit}, at most 8 bits per channel"
        ));
    }
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("PNG too large")?];
    let frame = reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    reader.finish().map_err(|e| e.to_string())?;
    let rgba = match frame.color_type {
        png::ColorType::Rgba => bytes,
        png::ColorType::Rgb => bytes
            .chunks_exact(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Grayscale => bytes.into_iter().flat_map(|g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => bytes
            .chunks_exact(2)
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        _ => return Err("unsupported PNG".into()),
    };
    Ok(Picture {
        width: frame.width,
        height: frame.height,
        rgba,
    })
}

impl Profile {
    // Both entry paths replay the same manifest and catalog from original bytes.
    pub(crate) fn load_resources(
        &mut self,
        mut read: impl FnMut(&str, &str) -> Result<Vec<u8>>,
    ) -> Result<()> {
        if self.resource_manifests.is_empty() {
            return Ok(());
        }
        let mut out = Resources::default();
        let mut seen = 0;
        let mut encoded = 0;
        let mut decoded = 0;
        let versions: Table<_> = self
            .packs
            .iter()
            .chain(&self.appearance)
            .map(|p| (p.id.clone(), p.version.clone()))
            .collect();
        for lock in &mut self.appearance {
            let id = &lock.id;
            let Some(manifest) = self.resource_manifests.get(id) else {
                continue;
            };
            seen += 1;
            let mut files = Table::new();
            let mut get = |file: &str| -> Result<Vec<u8>> {
                let bytes = read(id, file).map_err(|e| format!("{id}/{file}: {e}"))?;
                encoded += bytes.len();
                if encoded > 32 * 1024 * 1024 || files.len() >= 512 {
                    return Err(format!("{id}/{file}: resource input limit exceeded"));
                }
                let hash = blake3::hash(&bytes).to_hex().to_string();
                if lock.files.get(file).is_some_and(|h| *h != hash) {
                    return Err(format!("changed resource {id}/{file}"));
                }
                files.insert(file.to_owned(), hash.clone());
                out.blobs.entry(hash).or_insert_with(|| bytes.clone());
                Ok(bytes)
            };
            let m: Manifest =
                toml::from_str(std::str::from_utf8(&get(manifest)?).map_err(|e| e.to_string())?)
                    .map_err(|e| format!("{id}/{manifest}: {e}"))?;
            m.check()?;
            if m.id != *id || m.version != lock.version || m.api_version != lock.api_version {
                return Err(format!("resource manifest mismatch {id}"));
            }
            for dep in &m.depends {
                let (name, req) = requirement(dep)?;
                if !versions
                    .get(name)
                    .is_some_and(|v| semver::Version::parse(v).is_ok_and(|v| req.matches(&v)))
                {
                    return Err(format!("{id} requires {dep}"));
                }
            }
            let file = m.resources.as_ref().ok_or("missing resource catalog")?;
            let origin = format!("{id}/{file}");
            let mut catalog: Catalog =
                strict::parse(std::str::from_utf8(&get(file)?).map_err(|e| e.to_string())?)
                    .map_err(|e| format!("{origin}: {e}"))?;
            let mut claim = |kind: &str, key: &str, source: &str| -> Result<()> {
                let path = format!("{kind}/{key}");
                if !valid_key(key) {
                    return Err(format!("{origin}: invalid resource key {key}"));
                }
                let replaces = catalog.replaces.remove(&path);
                if let Some(previous) = out.sources.get(&path) {
                    let owner = previous.split('/').next().unwrap();
                    if replaces.as_deref() != Some(owner)
                        || !m.depends.iter().any(|d| d.split('@').next() == Some(owner))
                    {
                        return Err(format!(
                            "conflict {path}: {previous} and {id}/{source}, depend on {owner} and specify replaces"
                        ));
                    }
                } else if replaces.is_some() {
                    return Err(format!("{origin}: no earlier {path}"));
                }
                out.sources.insert(path, format!("{id}/{source}"));
                Ok(())
            };
            for (locale, path) in catalog.locales {
                let tag = locale_tag(&locale)?;
                let texts: Table<String> =
                    strict::parse(std::str::from_utf8(&get(&path)?).map_err(|e| e.to_string())?)
                        .map_err(|e| format!("{id}/{path}: {e}"))?;
                let target = out.texts.entry(tag.clone()).or_default();
                for (key, text) in texts {
                    claim(&format!("locales/{tag}"), &key, &path)?;
                    if text.trim().is_empty()
                        || text.len() > 4096
                        || text.chars().any(char::is_control)
                    {
                        return Err(format!("{id}/{path}: invalid text {key}"));
                    }
                    target.insert(key, text);
                }
            }
            for (kind, items, target, limit) in [
                ("images", catalog.images, &mut out.images, 2048),
                ("icons", catalog.icons, &mut out.icons, 256),
            ] {
                for (key, path) in items {
                    claim(kind, &key, &path)?;
                    let image = decode(&get(&path)?, limit)
                        .map_err(|e| format!("{id}/{path}: {key}: {e}"))?;
                    decoded += image.rgba.len();
                    if decoded > 64 * 1024 * 1024 {
                        return Err(format!("{origin}: decoded image limit exceeded"));
                    }
                    target.insert(key, image);
                }
            }
            for (key, panel) in catalog.panels {
                claim("panels", &key, file)?;
                out.panels.insert(key, panel);
            }
            if let Some(key) = catalog.replaces.keys().next() {
                return Err(format!("{origin}: unused replaces {key}"));
            }
            if !lock.files.keys().all(|k| files.contains_key(k)) {
                return Err(format!("unexpected resource file in lock {id}"));
            }
            lock.files = files;
        }
        if seen != self.resource_manifests.len() {
            return Err("missing appearance pack for resources".into());
        }
        out.check()?;
        self.resources = out.into();
        Ok(())
    }
}
