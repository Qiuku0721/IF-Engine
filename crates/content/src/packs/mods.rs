//! Local catalog and dependency closure. Discovery never activates a package.
mod store;
use super::{
    Content, LockedPack, Pack, Result, Selected, Version, assemble, check_lock, name, order,
    requirement,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
pub use store::{active, list, load, read_profile, switch};

#[derive(Default)]
pub struct Catalog {
    groups: BTreeMap<String, Vec<Pack>>,
    pub errors: Vec<String>,
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(dir)
        .and_then(|items| {
            items
                .map(|e| e.map(|e| e.path()))
                .collect::<std::io::Result<Vec<_>>>()
        })
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    paths.sort();
    Ok(paths)
}

fn file(p: &Pack) -> &str {
    // An unopened payload has only the manifest in its input lock.
    p.lock.files.keys().next().unwrap()
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<String>,
}

fn parse(spec: &str) -> Result<(&str, Choice)> {
    let (spec, manifest) = spec
        .split_once('#')
        .map_or((spec, None), |(s, m)| (s, Some(m)));
    let (id, version) = spec
        .split_once('@')
        .map_or((spec, None), |(s, v)| (s, Some(v)));
    if !name(id)
        || version.is_some_and(|v| Version::parse(v).is_err())
        || manifest.is_some_and(|m| !m.ends_with(".toml") || m.contains(['/', '\\', ':', '#']))
    {
        return Err(format!("expected ID[@VERSION][#MANIFEST.toml], got {spec}"));
    }
    Ok((
        id,
        Choice {
            version: version.map(str::to_owned),
            manifest: manifest.map(str::to_owned),
        },
    ))
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ModProfile {
    format: u32,
    pub requested: BTreeMap<String, Choice>,
    pub order: Vec<String>,
    pub manifests: BTreeMap<String, String>,
    pub packs: Vec<LockedPack>,
    pub appearance: Vec<LockedPack>,
    pub scenario: String,
}

impl ModProfile {
    /// Copy only inputs consumed by the compiler, never neighboring drafts or
    /// saves. Return the original manifest name, which is part of the lock.
    /// The caller owns an empty staging directory.
    pub fn copy_project(&self, root: &Path, stage: &Path) -> Result<PathBuf> {
        let mut requests = self.requested.keys();
        let id = requests
            .next()
            .filter(|_| requests.next().is_none())
            .ok_or("expected one project")?;
        let lock = self
            .locks()
            .find(|p| &p.id == id)
            .ok_or("missing project lock")?;
        let (root, manifest) = Pack::location(root)?;
        if self.manifests.get(id).map(String::as_str) != Some(manifest) {
            return Err(format!("{id}: unexpected project manifest {manifest}"));
        }
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        for (file, hash) in &lock.files {
            let bytes = super::read_bytes(&root, file, id)?;
            if blake3::hash(&bytes).to_hex().as_str() != hash {
                return Err(format!("{id}/{file} changed during export, check again"));
            }
            let out = stage.join(file);
            fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
            use std::io::Write;
            fs::File::create_new(&out)
                .and_then(|mut f| f.write_all(&bytes))
                .map_err(|e| format!("{}: {e}", out.display()))?;
        }
        Ok(stage.join(manifest))
    }

    fn locks(&self) -> impl Iterator<Item = &LockedPack> {
        self.packs.iter().chain(&self.appearance)
    }

    fn check(&self, content: &Content) -> Result<()> {
        let actual = content.opening.profile();
        check_lock(&self.packs, &actual.packs)?;
        check_lock(&self.appearance, &actual.appearance)?;
        if self.scenario != content.opening.digest() {
            return Err("profile scenario changed".into());
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Resolved {
    pub profile: ModProfile,
    pub content: Content,
}

impl Catalog {
    /// Resolve an explicit working copy even if another revision is installed.
    /// Consume this catalog so the override cannot affect normal selections.
    pub fn project(mut self, root: &Path) -> Result<Resolved> {
        let draft = Pack::open(root)?;
        let id = draft.manifest.id.clone();
        self.groups.insert(id.clone(), vec![draft]);
        self.resolve(&[id])
    }

    /// One directory per installed pack, including alternate TOML manifests.
    pub fn discover(root: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        for dir in entries(root)?.into_iter().filter(|p| p.is_dir()) {
            for path in entries(&dir)?
                .into_iter()
                .filter(|p| p.extension().is_some_and(|e| e == "toml"))
            {
                match Pack::open(&path) {
                    Ok(p) => catalog
                        .groups
                        .entry(p.manifest.id.clone())
                        .or_default()
                        .push(p),
                    Err(e) => catalog.errors.push(format!("{}: {e}", path.display())),
                }
            }
        }
        for group in catalog.groups.values_mut() {
            group.sort_by(|a, b| b.version.cmp(&a.version));
        }
        Ok(catalog)
    }

    pub fn inventory(&self) -> serde_json::Value {
        let packs: Vec<_> = self.groups.values().flatten().map(|p| {
            let m=&p.manifest;
            serde_json::json!({
                "id":m.id, "version":m.version, "manifest":file(p),
                "directory":p.root.file_name().and_then(|d|d.to_str()),
                "kind":if m.is_root() {"root"} else if m.appearance() {"appearance"} else {"logic"},
                "date":m.map.as_ref().map(|v|&v.date),
                "depends":m.depends, "optional":m.optional, "conflicts":m.conflicts
            })
        }).collect();
        serde_json::json!({"packs":packs,"errors":self.errors})
    }

    pub fn resolve(&self, specs: &[String]) -> Result<Resolved> {
        let mut requests = BTreeMap::new();
        for spec in specs {
            let (id, choice) = parse(spec)?;
            if requests.insert(id.to_owned(), choice).is_some() {
                return Err(format!("duplicate selection {id}"));
            }
        }
        self.build(requests, None, &BTreeSet::new())
    }

    /// Keep every retained lock unchanged unless explicitly updating.
    pub fn edit(&self, previous: &ModProfile, changes: &[String]) -> Result<Resolved> {
        let mut requests = previous.requested.clone();
        let mut disabled = BTreeSet::new();
        let mut touched = BTreeSet::new();
        for change in changes {
            let (sign, spec) = change.split_at_checked(1).ok_or("expected +ID or -ID")?;
            let (id, choice) = parse(spec)?;
            if !touched.insert(id) {
                return Err(format!("duplicate edit {id}"));
            }
            match sign {
                "+" => {
                    requests.insert(id.to_owned(), choice);
                }
                "-" if spec == id && previous.manifests.contains_key(id) => {
                    requests.remove(id);
                    disabled.insert(id.to_owned());
                }
                "-" => return Err(format!("not enabled: {spec}")),
                _ => return Err(format!("expected +ID or -ID: {change}")),
            }
        }
        self.build(requests, Some(previous), &disabled)
    }

    pub fn update(&self, previous: &ModProfile) -> Result<Resolved> {
        self.build(previous.requested.clone(), None, &BTreeSet::new())
    }

    pub fn verify(&self, previous: &ModProfile) -> Result<()> {
        let rebuilt = self.edit(previous, &[])?;
        if &rebuilt.profile != previous {
            return Err("profile selection or order changed".into());
        }
        Ok(())
    }

    fn group(&self, id: &str) -> Result<&[Pack]> {
        let group = self
            .groups
            .get(id)
            .ok_or_else(|| format!("missing pack {id}, check mods list"))?;
        if group
            .iter()
            .any(|p| p.manifest.appearance() != group[0].manifest.appearance())
        {
            return Err(format!("{id} mixes logic and appearance versions"));
        }
        Ok(group)
    }

    fn build(
        &self,
        requested: BTreeMap<String, Choice>,
        previous: Option<&ModProfile>,
        disabled: &BTreeSet<String>,
    ) -> Result<Resolved> {
        let search = Search {
            catalog: self,
            requested: &requested,
            previous,
            disabled,
        };
        let mut selected = Selected::new();
        search.solve(&mut selected, false)?;
        let order = search.solve(&mut selected, true)?;
        let content = assemble(&order, &selected, None).map_err(|e| {
            if e.contains("conflict") || e.contains("duplicate") {
                format!(
                    "{e}\n请停用冲突包之一。覆盖补丁或资源时，须直接依赖上一写入者并声明 replaces。"
                )
            } else {
                e
            }
        })?;
        content.check_map_policy()?;
        let loaded = content.opening.profile();
        if let Some(old) = previous {
            for p in loaded.packs.iter().chain(&loaded.appearance) {
                if let Some(lock) = old.locks().find(|l| l.id == p.id) {
                    check_lock(std::slice::from_ref(lock), std::slice::from_ref(p))?;
                }
            }
        }
        let profile = ModProfile {
            format: 1,
            order,
            manifests: selected
                .iter()
                .map(|(id, p)| (id.clone(), file(p).into()))
                .collect(),
            requested,
            packs: loaded.packs.clone(),
            appearance: loaded.appearance.clone(),
            scenario: content.opening.digest(),
        };
        Ok(Resolved { profile, content })
    }
}

struct Search<'a> {
    catalog: &'a Catalog,
    requested: &'a BTreeMap<String, Choice>,
    previous: Option<&'a ModProfile>,
    disabled: &'a BTreeSet<String>,
}

impl<'a> Search<'a> {
    fn solve(&self, selected: &mut Selected<'a>, visual: bool) -> Result<Vec<String>> {
        // Only reconsider choices made in this phase. A presentation constraint
        // must never roll back the previously established simulation.
        let mut stack = Vec::new();
        loop {
            let branch = self
                .next_group(selected, visual)
                .and_then(|group| match group {
                    None => order(selected).map(Some),
                    Some((id, variants)) => {
                        stack.push((id, variants.into_iter()));
                        Ok(None)
                    }
                });
            if let Ok(Some(ids)) = branch {
                return Ok(ids);
            }
            loop {
                let Some((id, variants)) = stack.last_mut() else {
                    return Err(branch.unwrap_err());
                };
                if let Some(p) = variants.next() {
                    selected.insert(id.clone(), p);
                    break;
                }
                selected.remove(id);
                stack.pop();
            }
        }
    }

    // Derive requirements afresh on each branch, so a rejected version never
    // leaves an extra dependency behind. Optional edges are checked by order().
    fn next_group(
        &self,
        selected: &Selected,
        visual: bool,
    ) -> Result<Option<(String, Vec<&'a Pack>)>> {
        let mut pending = BTreeSet::new();
        for id in self.requested.keys() {
            if !selected.contains_key(id)
                && self.catalog.group(id)?[0].manifest.appearance() == visual
            {
                pending.insert(id.clone());
            }
        }
        for (id, p) in selected.iter() {
            for dep in &p.manifest.depends {
                let (target, req) = requirement(dep)?;
                let source = format!("{id}/{} requires {dep}", file(p));
                if let Some(other) = selected.get(target) {
                    if !req.matches(&other.version) {
                        return Err(format!("{source}, found {}", other.version));
                    }
                } else {
                    if self.disabled.contains(target) {
                        return Err(format!("{source}, disable {id} first"));
                    }
                    let group = self
                        .catalog
                        .group(target)
                        .map_err(|e| format!("{source}: {e}"))?;
                    if group[0].manifest.appearance() != visual {
                        return Err(if visual {
                            format!("{source}, enable logic pack {target} explicitly")
                        } else {
                            format!("{source}, logic cannot depend on appearance")
                        });
                    }
                    pending.insert(target.to_owned());
                }
            }
        }
        let Some(id) = pending.pop_first() else {
            return Ok(None);
        };
        let choice = self.requested.get(&id).cloned().unwrap_or_default();
        let lock = self.previous.and_then(|old| {
            let p = old.locks().find(|p| p.id == id)?;
            Some((&p.version, old.manifests.get(&id)?))
        });
        let variants: Vec<_> = self
            .catalog
            .group(&id)?
            .iter()
            .filter(|p| {
                choice
                    .version
                    .as_ref()
                    .is_none_or(|v| v == &p.manifest.version)
                    && choice.manifest.as_ref().is_none_or(|m| m == file(p))
                    && lock.is_none_or(|(v, m)| v == &p.manifest.version && m == file(p))
            })
            .collect();
        if variants.is_empty() {
            let mut expected = id.clone();
            if let Some(v) = lock.map(|l| l.0).or(choice.version.as_ref()) {
                expected.push_str(&format!("@{v}"));
            }
            if let Some(m) = lock.map(|l| l.1).or(choice.manifest.as_ref()) {
                expected.push_str(&format!("#{m}"));
            }
            return Err(format!(
                "no matching {expected}. Check mods list or create a new profile"
            ));
        }
        for pair in variants.windows(2) {
            let p = pair[0];
            if p.version == pair[1].version {
                let names = variants
                    .iter()
                    .filter(|q| q.version == p.version)
                    .map(|q| format!("{id}#{} ({})", file(q), q.root.display()))
                    .collect::<Vec<_>>();
                return Err(format!(
                    "ambiguous {id} {}: select a manifest or remove duplicate copies: {}",
                    p.version,
                    names.join(", ")
                ));
            }
        }
        Ok(Some((id, variants)))
    }
}
