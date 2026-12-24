use game_content::{
    Result,
    mods::{self, Catalog},
};
use std::path::Path;

const USAGE: &str = "game-cli mods
  list PACKS
  check PACKS ID...
  create PACKS STORE NAME ID...
  edit PACKS STORE FROM NEW (+ID|-ID)...
  update PACKS STORE FROM NEW
  verify PACKS STORE NAME
  profiles STORE
  show STORE [NAME]
  switch STORE NAME
ID can include an exact version and manifest: ID[@VERSION][#FILE.toml]
Editing keeps retained versions. Updating resolves again. Switch explicitly after saving.";

pub fn run(args: &[String]) -> Result<()> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let specs = |values: &[&str]| values.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let (resolved, save) = match args.as_slice() {
        [] | ["help" | "--help"] => {
            println!("{USAGE}");
            return Ok(());
        }
        ["list", root] => {
            println!("{}", Catalog::discover(Path::new(root))?.inventory());
            return Ok(());
        }
        ["profiles", dir] => {
            let store = Path::new(dir);
            let active = store
                .join("active.mods")
                .exists()
                .then(|| mods::active(store))
                .transpose()?;
            println!(
                "{}",
                serde_json::json!({"active":active,"profiles":mods::list(store)?})
            );
            return Ok(());
        }
        ["show", dir, ..] if args.len() <= 3 => {
            let store = Path::new(dir);
            let id = args
                .get(2)
                .map_or_else(|| mods::active(store), |s| Ok(s.to_string()))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&mods::read_profile(store, &id)?).unwrap()
            );
            return Ok(());
        }
        ["switch", dir, id] => {
            println!("{}", mods::switch(Path::new(dir), id)?.summary());
            return Ok(());
        }
        ["verify", root, dir, id] => {
            let previous = mods::read_profile(Path::new(dir), id)?;
            Catalog::discover(Path::new(root))?.verify(&previous)?;
            println!("profile {id} verified");
            return Ok(());
        }
        ["check", root, ids @ ..] if !ids.is_empty() => (
            Catalog::discover(Path::new(root))?.resolve(&specs(ids))?,
            None,
        ),
        ["create", root, dir, id, ids @ ..] if !ids.is_empty() => (
            Catalog::discover(Path::new(root))?.resolve(&specs(ids))?,
            Some((dir, id)),
        ),
        [op @ ("edit" | "update"), root, dir, from, id, changes @ ..]
            if (*op == "update") == changes.is_empty() =>
        {
            let previous = mods::read_profile(Path::new(dir), from)?;
            let catalog = Catalog::discover(Path::new(root))?;
            let result = if *op == "edit" {
                catalog.edit(&previous, &specs(changes))?
            } else {
                catalog.update(&previous)?
            };
            (result, Some((dir, id)))
        }
        _ => return Err(USAGE.into()),
    };
    if let Some((dir, id)) = save {
        resolved.save(Path::new(dir), id)?;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&resolved.profile).unwrap()
    );
    Ok(())
}
