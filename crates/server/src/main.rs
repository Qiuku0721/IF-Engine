use game_content::Result;
use game_server::{Invitation, content, random_key, serve};
use game_session::room::{Room, Settings, proof};
use serde::Deserialize;
use std::{
    fs,
    io::Write,
    net::TcpListener,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    countries: Vec<String>,
    #[serde(default)]
    settings: Settings,
    save: Option<PathBuf>,
}
fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}
fn create(path: &Path, data: &[u8]) -> Result<()> {
    fs::File::create_new(path)
        .and_then(|mut f| f.write_all(data).and_then(|_| f.sync_all()))
        .map_err(|e| format!("{}: {e}", path.display()))
}
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "content-info") {
        println!("{}", game_server::resolve_content(&args[1..])?.summary());
        return Ok(());
    }
    let [mode, address, dir, rest @ ..] = args.as_slice() else {
        return Err("new ADDRESS DIR CONFIG CONTENT... | resume ADDRESS DIR CONTENT... | export FILE DIR CONTENT...".into());
    };
    let dir = Path::new(dir);
    let path = dir.join("room.json");
    let epoch = random_key()?[..16].to_owned();
    if mode == "export" {
        let r = Room::restore(content(rest)?, epoch, &read(&path)?)?;
        return create(Path::new(address), r.world()?.as_bytes());
    }
    let listener = TcpListener::bind(address).map_err(|e| e.to_string())?;
    if mode == "new" {
        fs::create_dir(dir).map_err(|e| format!("new room requires an unused directory: {e}"))?;
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("server.lock"))
        .map_err(|e| e.to_string())?;
    lock.try_lock().map_err(|_| "room already in use")?;
    let room = match mode.as_str() {
        "new" if rest.len() >= 2 => {
            let config: Config =
                serde_json::from_slice(&read(Path::new(&rest[0]))?).map_err(|e| e.to_string())?;
            let save = config
                .save
                .map(fs::read_to_string)
                .transpose()
                .map_err(|e| e.to_string())?;
            let mut credentials = vec![];
            let mut invitations = vec![];
            for country in config.countries {
                let key = random_key()?;
                invitations.push((country.clone(), proof(&key)));
                credentials.push(Invitation { country, key });
            }
            let room = Room::new(
                content(&rest[1..])?,
                invitations,
                config.settings,
                epoch,
                save.as_deref(),
            )?;
            for (i, invite) in credentials.iter().enumerate() {
                create(
                    &dir.join(format!("seat-{i}.json")),
                    &serde_json::to_vec(invite).map_err(|e| e.to_string())?,
                )?;
            }
            room
        }
        "resume" if !rest.is_empty() => Room::restore(content(rest)?, epoch, &read(&path)?)?,
        _ => {
            return Err(
                "expected new ADDRESS DIR CONFIG CONTENT... or resume ADDRESS DIR CONTENT..."
                    .into(),
            );
        }
    };
    if mode == "new" {
        room.save(&path)?
    }
    println!(
        "room {}#{}",
        listener.local_addr().map_err(|e| e.to_string())?,
        room.epoch()
    );
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    serve(listener, room, path)
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
