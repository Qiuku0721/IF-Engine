//! Resolve all providers before applying any destructive map-layer defaults.
use super::{LockedPack, Pack, Profile, Selected, bytes};
use crate::{
    Population, Result,
    army::ArmyPack,
    battle::BattlePack,
    diplomacy::DiplomacyBook,
    joint::JointPack,
    map::{Compiled, Source, Style},
    technology::TechnologyPack,
};
use serde::de::DeserializeOwned;
use std::path::Path;

fn input<T: DeserializeOwned>(pack: &Pack, file: &str, lock: &mut LockedPack) -> Result<T> {
    let data = bytes(&pack.root, file, lock)?;
    if pack.manifest.format == Some(3) {
        let text = std::str::from_utf8(&data).map_err(|e| format!("{}/{file}: {e}", lock.id))?;
        return super::strict::parse(text).map_err(|e| format!("{}/{file}: {e}", lock.id));
    }
    serde_json::from_slice(&data).map_err(|e| format!("{}/{file}: {e}", lock.id))
}

fn claim(profile: &mut Profile, key: &str, provider: &str) -> Result<()> {
    let path = format!("map/{key}");
    if let Some(first) = profile.sources.insert(path.clone(), provider.into()) {
        return Err(format!("conflict {path}: {first} and {provider}"));
    }
    Ok(())
}

pub(super) fn build(
    order: &[String],
    selected: &Selected,
    profile: &mut Profile,
) -> Result<Option<Compiled>> {
    let root = selected[&order[0]];
    let mut pending = None;
    let mut opening_lock = None;
    for id in order {
        let pack = selected[id];
        if let Some(file) = &pack.manifest.opening {
            if !root
                .manifest
                .map
                .as_ref()
                .is_some_and(|m| m.source == "earth-v1" && m.opening.is_none())
            {
                return Err(format!("{id}: opening needs earth-v1 without map.opening"));
            }
            claim(profile, "opening", &format!("{id}/{file}"))?;
            let mut lock = pack.lock.clone();
            pending = Some(input::<super::earth::Opening>(pack, file, &mut lock)?);
            opening_lock = Some(lock);
        }
    }
    let mut source = None;
    let mut army: Option<ArmyPack> = None;
    let mut battle: Option<BattlePack> = None;
    let mut technology: Option<TechnologyPack> = None;
    let mut joint: Option<JointPack> = None;
    let mut population: Option<Population> = None;
    let mut diplomacy: Option<DiplomacyBook> = None;
    for id in order {
        let pack = selected[id];
        let m = &pack.manifest;
        let mut lock = if m.opening.is_some() {
            opening_lock.take().ok_or("missing opening lock")?
        } else {
            pack.lock.clone()
        };
        if let Some(config) = &m.map {
            let src: Source = if config.source == "earth-v1" {
                if let Some(opening) = pending.take() {
                    let origin = &profile.sources["map/opening"];
                    opening
                        .bind(&config.date, Some(origin))
                        .map_err(|e| format!("{origin}: {e}"))?
                } else if let Some(file) = &config.opening {
                    let origin = format!("{id}/{file}");
                    claim(profile, "opening", &origin)?;
                    let opening: super::earth::Opening = input(pack, file, &mut lock)?;
                    opening
                        .bind(&config.date, Some(&origin))
                        .map_err(|e| format!("{origin}: {e}"))?
                } else {
                    super::earth::Opening::legacy()?.bind(&config.date, None)?
                }
            } else {
                // Preserve old byte locks, but never accept replacement geometry.
                let frozen: &[u8] = match (id.as_str(), config.source.as_str()) {
                    ("ember.isles", "isles.json") => {
                        include_bytes!("../../../../packs/ember.isles/isles.json")
                    }
                    ("sample.northsea" | "official.channel", "map.json") => {
                        include_bytes!("../../../../packs/sample.northsea/map.json")
                    }
                    ("sample.joint", "map.json") => {
                        include_bytes!("../../../../packs/sample.joint/map.json")
                    }
                    _ => {
                        return Err(format!(
                            "{id}: custom maps disabled, use world.base or earth-v1"
                        ));
                    }
                };
                if bytes(&pack.root, &config.source, &mut lock)? != frozen {
                    return Err(format!("{id}: frozen compatibility map changed"));
                }
                serde_json::from_slice(frozen).map_err(|e| e.to_string())?
            };
            let origin = format!("{id}/{}", config.source);
            claim(profile, "source", &origin)?;
            if !src.dates.contains(&config.date) {
                return Err(format!("{origin}: undeclared opening date {}", config.date));
            }
            source = Some(src);
        }
        if m.resources.is_some() {
            profile
                .resource_manifests
                .insert(id.clone(), lock.files.keys().next().unwrap().clone());
            profile.appearance.push(lock);
            continue;
        }
        if let Some(file) = &m.style {
            let src = source.as_mut().ok_or("style needs a map root")?;
            let style: Style = input(pack, file, &mut lock)?;
            src.overlay(style)
                .map_err(|e| format!("{id}/{file}: {e}"))?;
            profile.appearance.push(lock);
            continue;
        }
        if (m.army.is_some() || m.battle.is_some() || m.joint.is_some())
            && source
                .as_ref()
                .and_then(|s| s.units.as_ref())
                .is_some_and(|u| !u.is_empty())
            && !m.replace_units
        {
            return Err(format!(
                "{id}: map already defines units, specify replace_units = true"
            ));
        }
        macro_rules! layer {
            ($slot:ident, $($key:literal),+) => {
                if let Some(file) = &m.$slot {
                    let origin = format!("{id}/{file}");
                    if source.is_none() { return Err(format!("{origin}: expected a map root")); }
                    $(claim(profile, $key, &origin)?;)+
                    $slot = Some(input(pack, file, &mut lock)?);
                }
            }
        }
        layer!(army, "roster");
        layer!(battle, "roster", "battle");
        layer!(
            technology,
            "technology",
            "economy",
            "funds",
            "resources",
            "sites",
            "payments"
        );
        layer!(
            joint,
            "roster",
            "battle",
            "technology",
            "economy",
            "funds",
            "resources",
            "sites",
            "payments",
            "joint",
            "freight",
            "engineering",
            "contracts"
        );
        layer!(population, "population");
        layer!(diplomacy, "diplomacy");
        profile.packs.push(lock);
    }
    let (Some(src), Some(config)) = (source, &root.manifest.map) else {
        return Ok(None);
    };
    // Keep object ownership after the generated scenario enters the common patch pipeline.
    if let Some(industry) = technology
        .as_ref()
        .or_else(|| joint.as_ref().map(|p| &p.industry))
    {
        let provider = profile.sources["map/technology"].clone();
        for cell in &industry.cells {
            claim(
                profile,
                &format!("cells/{}@{}", cell.region, cell.resource),
                &provider,
            )?;
        }
    }
    let lock = &mut profile.packs[0];
    let mut compiled = src
        .compile_with(&config.date, config.seed, 512, |file| {
            if config.source == "earth-v1" {
                return Ok(include_bytes!("../../world/earth.png").to_vec());
            }
            let path = Path::new(&config.source).with_file_name(file);
            let relative = path
                .to_str()
                .ok_or("invalid raster path")?
                .replace('\\', "/");
            profile
                .sources
                .insert("map/geometry".into(), format!("{}/{relative}", lock.id));
            bytes(&root.root, &relative, lock)
        })
        .map_err(|e| format!("{}: {e}", profile.sources["map/source"]))?;
    let error =
        |key: &str, why: String| format!("{}: {why}", profile.sources[&format!("map/{key}")]);
    if let Some(p) = joint {
        compiled = compiled
            .with_joint_population(p, population)
            .map_err(|e| error("joint", e))?;
    } else {
        if population.is_some() {
            return Err(error(
                "population",
                "service population requires joint".into(),
            ));
        }
        if let Some(p) = army {
            compiled = compiled.with_army(p).map_err(|e| error("roster", e))?;
        }
        if let Some(p) = battle {
            compiled = compiled.with_battle(p).map_err(|e| error("battle", e))?;
        }
        if let Some(p) = technology {
            compiled = compiled
                .with_technology(p)
                .map_err(|e| error("technology", e))?;
        }
    }
    if let Some(p) = diplomacy {
        compiled = compiled
            .with_diplomacy(p)
            .map_err(|e| error("diplomacy", e))?;
    }
    Ok(Some(compiled))
}
