//! Immutable snapshots. Only the small active selector is replaced on switch.
use super::{Content, ModProfile, Resolved, Result, entries, name};
use crate::packs::strict;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

fn folder(store: &Path, id: &str) -> Result<PathBuf> {
    if !name(id) {
        return Err(format!(
            "invalid profile name {id}, use lowercase package IDs"
        ));
    }
    Ok(store.join(format!("set-{id}")))
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let fail = |e: String| format!("{}: {e}", path.display());
    let text = fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
    strict::parse(&text).map_err(|e| fail(e.to_string()))
}

fn write(path: &Path, value: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    fs::File::create_new(path)
        .and_then(|mut f| {
            f.write_all(&bytes)?;
            f.sync_all()
        })
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn temporary(store: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    store.join(format!(
        ".mods-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

fn checksum(dir: &Path) -> Result<String> {
    let mut hash = blake3::Hasher::new();
    for file in ["profile.mods", "bundle/manifest.json"] {
        let bytes = fs::read(dir.join(file)).map_err(|e| format!("{file}: {e}"))?;
        hash.update(blake3::hash(&bytes).as_bytes());
    }
    Ok(hash.finalize().to_hex().to_string())
}

fn snapshot(dir: &Path) -> Result<(ModProfile, Content)> {
    let expected: String = read(&dir.join("snapshot.json"))?;
    if checksum(dir)? != expected {
        return Err(format!("{}: profile checksum mismatch", dir.display()));
    }
    let profile: ModProfile = read(&dir.join("profile.mods"))?;
    let ids: BTreeSet<_> = profile.order.iter().collect();
    if profile.format != 1
        || ids.len() != profile.order.len()
        || profile.requested.is_empty()
        || profile.requested.keys().any(|id| !ids.contains(id))
        || profile.manifests.keys().any(|id| !ids.contains(id))
        || profile.order.len() != profile.manifests.len()
        || profile.locks().count() != profile.order.len()
        || profile.locks().any(|p| {
            !profile
                .manifests
                .get(&p.id)
                .is_some_and(|f| p.files.contains_key(f))
        })
    {
        return Err("invalid mod profile or unsupported format".into());
    }
    for locks in [&profile.packs, &profile.appearance] {
        let sequence = profile
            .order
            .iter()
            .filter(|id| locks.iter().any(|p| &p.id == *id));
        if sequence.ne(locks.iter().map(|p| &p.id)) {
            return Err("profile load order mismatch".into());
        }
    }
    let content = Content::load_dir(&dir.join("bundle"))?;
    profile.check(&content)?;
    Ok((profile, content))
}

impl Resolved {
    pub fn save(&self, store: &Path, id: &str) -> Result<()> {
        let dest = folder(store, id)?;
        if dest.exists() {
            return Err(format!("profile {id} already exists, choose a new name"));
        }
        if ["manifest.toml", "manifest.json", "profile.mods"]
            .iter()
            .any(|f| store.join(f).exists())
        {
            return Err("choose a separate profile store outside a pack or bundle".into());
        }
        fs::create_dir_all(store).map_err(|e| e.to_string())?;
        let stage = temporary(store);
        fs::create_dir(&stage).map_err(|e| e.to_string())?;
        let result = (|| {
            self.content.export(&stage.join("bundle"))?;
            write(&stage.join("profile.mods"), &self.profile)?;
            write(&stage.join("snapshot.json"), &checksum(&stage)?)?;
            snapshot(&stage)?;
            fs::rename(&stage, &dest).map_err(|e| format!("{}: {e}", dest.display()))
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(stage);
        }
        result
    }
}

pub fn list(store: &Path) -> Result<Vec<String>> {
    Ok(entries(store)?
        .iter()
        .filter(|dir| dir.join("profile.mods").is_file())
        .filter_map(|dir| {
            dir.file_name()?
                .to_str()?
                .strip_prefix("set-")
                .filter(|s| name(s))
                .map(String::from)
        })
        .collect())
}

pub fn active(store: &Path) -> Result<String> {
    let id: String = read(&store.join("active.mods"))?;
    folder(store, &id)?;
    Ok(id)
}

pub fn read_profile(store: &Path, id: &str) -> Result<ModProfile> {
    Ok(snapshot(&folder(store, id)?)?.0)
}

pub fn switch(store: &Path, id: &str) -> Result<Content> {
    let (_, content) = snapshot(&folder(store, id)?)?;
    let tmp = temporary(store);
    write(&tmp, &id)?;
    fs::rename(&tmp, store.join("active.mods")).map_err(|e| {
        let _ = fs::remove_file(tmp);
        format!("activate {id}: {e}")
    })?;
    Ok(content)
}

pub fn load(dir: &Path) -> Result<Content> {
    if dir.join("profile.mods").is_file() {
        return Ok(snapshot(dir)?.1);
    }
    Ok(snapshot(&folder(dir, &active(dir)?)?)?.1)
}
