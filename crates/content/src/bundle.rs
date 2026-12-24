//! Shared entry point for source packs, locked distributions and legacy maps.
use crate::{
    LockedPack, Profile, Result, Validated, check_lock, json_file,
    map::{Atlas, Compiled, Report},
    packs,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Content {
    pub opening: Validated,
    map: Option<(Atlas, Report)>,
}

impl From<Compiled> for Content {
    fn from(map: Compiled) -> Self {
        Self {
            opening: map.opening,
            map: Some((map.atlas, map.report)),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    format: u32,
    scenario: String,
    lock: String,
    files: BTreeMap<String, String>,
}

fn hash(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

impl Profile {
    pub fn lock_digest(&self) -> String {
        hash(&serde_json::to_vec(&self.packs).unwrap())
    }
}

impl Content {
    pub(crate) fn plain(opening: Validated) -> Self {
        Self { opening, map: None }
    }
    pub fn load(paths: &[PathBuf]) -> Result<Self> {
        Self::load_locked(paths, None)
    }
    pub fn load_locked(paths: &[PathBuf], locked: Option<&[LockedPack]>) -> Result<Self> {
        let result = match paths {
            [dir] if dir.join("manifest.json").is_file() => {
                if dir.join("manifest.toml").exists() {
                    return Err("ambiguous source and compiled manifests".into());
                }
                Self::load_dir(dir)?
            }
            [dir]
                if !dir.join("manifest.toml").exists()
                    && (dir.join("active.mods").is_file()
                        || dir.join("profile.mods").is_file()) =>
            {
                packs::mods::load(dir)?
            }
            [file] if file.is_file() && file.extension().is_none_or(|e| e != "toml") => {
                let opening = json_file::<Validated>(file)?.revalidate()?;
                if opening.geography().is_none() {
                    return Err("expected compiled map logic.json".into());
                }
                crate::map::check_geography(opening.geography().unwrap())?;
                crate::map::check_picks(&opening, None)?;
                Self::plain(opening)
            }
            _ => return packs::compile(paths, locked).and_then(Self::approved),
        };
        if let Some(expected) = locked {
            check_lock(expected, &result.opening.profile().packs)?;
        }
        Ok(result)
    }
    pub(crate) fn approved(self) -> Result<Self> {
        self.check_map_policy()?;
        Ok(self)
    }
    pub fn map_report(&self) -> Option<&Report> {
        self.map.as_ref().map(|(_, report)| report)
    }
    pub fn country_flag(&self, id: &str) -> Option<[u32; 3]> {
        self.map.as_ref()?.0.style.flags.get(id).copied()
    }
    pub fn country_labels(&self) -> Option<&BTreeMap<String, String>> {
        self.map.as_ref().map(|(atlas, _)| &atlas.style.labels)
    }

    pub(crate) fn check_map_policy(&self) -> Result<()> {
        let Some((atlas, _)) = &self.map else {
            return Ok(());
        };
        atlas.signature.check_preset(&self.opening)?;
        let profile = self.opening.profile();
        if atlas.signature.version != "earth-v1" && !profile.packs.is_empty() {
            let frozen: Vec<LockedPack> =
                serde_json::from_str(include_str!("../world/compatibility.json"))
                    .map_err(|e| e.to_string())?;
            for pack in profile.packs.iter().chain(&profile.appearance) {
                if !frozen.contains(pack) {
                    return Err(format!(
                        "{}: compatibility maps are frozen, new mods require world.base",
                        pack.id
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn has_atlas(&self) -> bool {
        self.map.is_some()
    }
    pub fn into_map(self) -> Result<Compiled> {
        let (atlas, report) = self.map.ok_or("expected a map with atlas and report")?;
        Ok(Compiled {
            opening: self.opening,
            atlas,
            report,
        })
    }

    /// Same reproducible diagnostic at every entry point. The order of packs is significant.
    pub fn summary(&self) -> String {
        let c = &self.opening;
        serde_json::json!({
            "date": c.scenario().start, "seed": c.scenario().seed, "scenario": c.digest(),
            "packs": c.profile().packs, "lock": c.profile().lock_digest(),
            "appearance": c.profile().appearance,
            "topology": c.geography().map(|g|g.topology()),
            "map": self.map.as_ref().map(|(atlas,_)| &atlas.signature)
        })
        .to_string()
    }

    pub fn export(&self, folder: &Path) -> Result<()> {
        let profile = self.opening.profile();
        if profile.packs.is_empty() {
            return Err("legacy maps have no input lock, use mapc to export them".into());
        }
        let mut index = Index {
            format: if !profile.resource_manifests.is_empty() {
                4
            } else if profile.trace.is_some() {
                3
            } else {
                2
            },
            scenario: self.opening.digest(),
            lock: profile.lock_digest(),
            files: BTreeMap::new(),
        };
        fs::create_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let mut write = |file: &str, data: serde_json::Result<Vec<u8>>| -> Result<()> {
            let bytes = data.map_err(|e| e.to_string())?;
            index.files.insert(file.to_owned(), hash(&bytes));
            fs::write(folder.join(file), bytes).map_err(|e| format!("{file}: {e}"))
        };
        // A separate envelope prevents accidental use as lock-free legacy logic.
        write(
            "content.json",
            serde_json::to_vec(&(&self.opening, profile)),
        )?;
        if let Some((atlas, report)) = &self.map {
            write("atlas.json", serde_json::to_vec(atlas))?;
            write("report.json", serde_json::to_vec_pretty(report))?;
        }
        for (digest, bytes) in &profile.resources.blobs {
            let file = format!("ui-{digest}");
            fs::write(folder.join(&file), bytes).map_err(|e| format!("{file}: {e}"))?;
            index.files.insert(file, digest.clone());
        }
        fs::write(
            folder.join("manifest.json"),
            serde_json::to_vec_pretty(&index).unwrap(),
        )
        .map_err(|e| e.to_string())
    }

    pub(crate) fn load_dir(folder: &Path) -> Result<Self> {
        let manifest = folder.join("manifest.json");
        let raw: serde_json::Value = json_file(&manifest)?;
        if raw.get("format").is_none() {
            return Compiled::load_legacy(folder).map(Self::from);
        }
        let index: Index =
            serde_json::from_value(raw).map_err(|e| format!("manifest.json: {e}"))?;
        if !matches!(index.format, 2..=4) {
            return Err(format!("unsupported compiled format {}", index.format));
        }
        let read = |file: &str| -> Result<Vec<u8>> {
            let bytes = fs::read(folder.join(file)).map_err(|e| format!("{file}: {e}"))?;
            if index.files.get(file) != Some(&hash(&bytes)) {
                return Err(format!("compiled checksum mismatch: {file}"));
            }
            Ok(bytes)
        };
        let (mut opening, mut profile): (Validated, Profile) =
            serde_json::from_slice(&read("content.json")?)
                .map_err(|e| format!("content.json: {e}"))?;
        if profile.packs.is_empty() || index.lock != profile.lock_digest() {
            return Err("compiled input lock mismatch".into());
        }
        packs::validate_profile(&profile)?;
        if (index.format == 4) == profile.resource_manifests.is_empty()
            || (index.format != 4 && profile.trace.is_some() != (index.format == 3))
        {
            return Err("compiled source trace format mismatch".into());
        }
        let appearance = profile.appearance.clone();
        profile.load_resources(|id, file| {
            let digest = appearance
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| p.files.get(file))
                .ok_or_else(|| format!("missing resource lock {id}/{file}"))?;
            read(&format!("ui-{digest}"))
        })?;
        let count = index.files.len() - profile.resources.blobs.len();
        opening.profile = profile;
        let opening = opening.revalidate()?;
        if opening.digest() != index.scenario || !opening.commands().is_empty() {
            return Err("compiled scenario mismatch".into());
        }
        if opening.geography().is_some() {
            if count != 3 {
                return Err("expected three compiled map files".into());
            }
            let atlas = serde_json::from_slice(&read("atlas.json")?)
                .map_err(|e| format!("atlas.json: {e}"))?;
            let report = serde_json::from_slice(&read("report.json")?)
                .map_err(|e| format!("report.json: {e}"))?;
            Compiled::checked(opening, atlas, report)
                .map(Self::from)
                .and_then(Self::approved)
        } else if count == 1
            && opening.profile().appearance.len() == opening.profile().resource_manifests.len()
        {
            Ok(Self::plain(opening))
        } else {
            Err("unexpected map data for ordinary scenario".into())
        }
    }
}
