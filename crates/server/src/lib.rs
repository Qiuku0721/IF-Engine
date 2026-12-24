//! Direct TCP transport for trusted local networks. One boot, one room.
//! Bounded length-prefixed JSON. Socket I/O never holds the room lock.
use game_content::{Result, Validated};
use game_protocol::Cache;
pub use game_protocol::Invitation;
#[cfg(test)]
use game_protocol::{Command, Manifest};
use game_session::room::Room;
pub use game_transport::Peer;
use game_transport::{Reply, Request, configure, read, write};
use std::{
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

pub fn resolve_content(paths: &[String]) -> Result<game_content::Content> {
    game_content::Content::load(&paths.iter().map(PathBuf::from).collect::<Vec<_>>())
}
pub fn content(paths: &[String]) -> Result<Validated> {
    Ok(resolve_content(paths)?.opening)
}
pub fn random_key() -> Result<String> {
    let mut key = [0; 32];
    getrandom::fill(&mut key).map_err(|e| e.to_string())?;
    Ok(blake3::Hash::from_bytes(key).to_hex().to_string())
}
struct Host {
    room: Room,
    save: PathBuf,
    start: Instant,
}
impl Host {
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    // A failed publication must not expose an uncommitted command or hour.
    fn transact<T>(&mut self, f: impl FnOnce(&mut Room, u64) -> Result<T>) -> Result<T> {
        let mut next = self.room.clone();
        let result = f(&mut next, self.now())?;
        if next.version() != self.room.version() {
            next.save(&self.save).map_err(|e| {
                eprintln!("checkpoint failed: {e}");
                "checkpoint failed"
            })?;
        }
        self.room = next;
        Ok(result)
    }
    fn handle(&mut self, id: u64, cache: &mut Cache, req: Request) -> Result<Reply> {
        let mut ticket = None;
        let ack = match req {
            Request::Inspect(code) if code == self.room.epoch() => {
                return Ok(Reply::Lobby(
                    self.room.manifest().clone(),
                    self.room.lobby(self.now()),
                ));
            }
            Request::Join {
                code,
                invite,
                manifest,
            } if code == self.room.epoch() => {
                self.transact(|room, now| {
                    room.join(id, &invite.country, &invite.key, &manifest, now)
                })?;
                None
            }
            Request::Poll(ack) => ack,
            Request::Command { base, command } => {
                if cache.stamp.as_ref() != Some(&base) {
                    return Err("sync first".into());
                }
                ticket = self.transact(|room, now| room.command(id, base.version, command, now))?;
                Some(base)
            }
            _ => return Err("room code expired or unknown".into()),
        };
        let frame = self.room.frame(id, self.now(), cache, ack.as_ref())?;
        Ok(Reply::Update(Box::new(frame), ticket))
    }
}
fn serve_peer(mut socket: TcpStream, host: Arc<Mutex<Host>>, id: u64) {
    let mut cache = Cache::default();
    let mut sent = 0;
    if configure(&socket).is_ok() {
        while let Ok(request) = read(&mut socket, 256 * 1024) {
            let reply = host
                .lock()
                .unwrap()
                .handle(id, &mut cache, request)
                .unwrap_or_else(Reply::Error);
            let Ok(bytes) = write(&mut socket, &reply) else {
                break;
            };
            sent += bytes;
        }
    }
    let mut h = host.lock().unwrap();
    let now = h.now();
    h.room.leave(id, now);
    println!("disconnect {id} sent={sent} bytes");
}
pub fn serve(listener: TcpListener, room: Room, save: PathBuf) -> Result<()> {
    let host = Arc::new(Mutex::new(Host {
        room,
        save,
        start: Instant::now(),
    }));
    let timer = Arc::clone(&host);
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_millis(25));
            let mut h = timer.lock().unwrap();
            if h.room.due(h.now())
                && let Err(e) = h.transact(|room, now| room.pulse(now))
            {
                eprintln!("clock stopped: {e}");
                h.room.pause_on_error();
            }
        }
    });
    for (n, socket) in listener.incoming().enumerate() {
        let socket = socket.map_err(|e| e.to_string())?;
        if Arc::strong_count(&host) >= 18 {
            continue;
        }
        let shared = Arc::clone(&host);
        thread::spawn(move || serve_peer(socket, shared, n as u64 + 1));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_session::room::{Settings, proof};
    use std::fs;

    fn scratch() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../output")
            .join(format!("room-test-{}", &random_key().unwrap()[..12]))
    }
    fn test_host(c: Validated, count: usize) -> Host {
        let invites = c
            .scenario()
            .countries
            .iter()
            .take(count)
            .enumerate()
            .map(|(i, name)| (name.clone(), proof(&i.to_string())))
            .collect();
        let room = Room::new(c, invites, Settings::default(), "local".into(), None).unwrap();
        Host {
            room,
            save: scratch().join("room.json"),
            start: Instant::now(),
        }
    }
    #[test]
    fn same_scenario_does_not_substitute_for_the_original_pack_lock() {
        let packs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let original =
            game_content::load_packs(&[packs.join("base"), packs.join("sample.harvest")]).unwrap();
        let copy = scratch();
        fs::create_dir_all(&copy).unwrap();
        let harvest = packs.join("sample.harvest");
        fs::copy(harvest.join("manifest.toml"), copy.join("manifest.toml")).unwrap();
        let rules = fs::read_to_string(harvest.join("rules.json")).unwrap();
        fs::write(copy.join("rules.json"), rules + "\n").unwrap();
        let changed = content(&[
            copy.display().to_string(),
            packs.join("base").display().to_string(),
        ])
        .unwrap();
        assert_eq!(original.digest(), changed.digest());
        let error = Manifest::new(&original)
            .check(&Manifest::new(&changed))
            .unwrap_err();
        assert!(error.contains("sample.harvest/rules.json"), "{error}");
        let save = game_sim::hourly::Engine::new(original)
            .unwrap()
            .save_json()
            .unwrap();
        assert!(game_sim::hourly::Engine::restore_json(changed, &save).is_err());
    }

    #[test]
    fn legacy_map_bundle_and_server_logic_agree_without_a_pack_lock() {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.joint/map.json");
        let map = game_content::map::compile_file(&path, "1939-09-01", 4, None).unwrap();
        let folder = scratch();
        fs::create_dir_all(folder.parent().unwrap()).unwrap();
        map.export(&folder).unwrap();
        let client = game_content::map::Compiled::load(&folder).unwrap();
        let server = content(&[folder.join("logic.json").display().to_string()]).unwrap();
        let manifest = Manifest::new(&server);
        assert!(manifest.packs.is_empty());
        assert_eq!(manifest.digest, map.atlas.signature.scenario);
        manifest.check(&Manifest::new(&client.opening)).unwrap();
        // Change only the simulation seed, leaving the map topology intact.
        let mut other = serde_json::to_value(&server).unwrap();
        other["scenario"]["seed"] = 43.into();
        fs::write(
            folder.join("other.json"),
            serde_json::to_vec(&other).unwrap(),
        )
        .unwrap();
        let other = content(&[folder.join("other.json").display().to_string()]).unwrap();
        assert_eq!(server.geography(), other.geography());
        assert!(manifest.check(&Manifest::new(&other)).is_err());
    }

    #[test]
    fn map_room_requires_its_original_lock_even_for_equal_logic() {
        let packs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs");
        let source = packs.join("sample.joint");
        let c = resolve_content(&[source.display().to_string()]).unwrap();
        let legacy =
            game_content::map::compile_file(&source.join("map.json"), "1939-09-01", 4, None)
                .unwrap();
        let legacy = legacy
            .with_joint(game_content::joint::JointPack::load(&source.join("joint.json")).unwrap())
            .unwrap();
        assert_eq!(legacy.opening.digest(), c.opening.digest());
        let file = scratch();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        c.export(&file).unwrap();
        let compiled = content(&[file.display().to_string()]).unwrap();
        let checkpoint = test_host(c.opening, 2).room.checkpoint().unwrap();
        assert!(Room::restore(legacy.opening, "old".into(), &checkpoint).is_err());
        assert!(Room::restore(compiled, "new".into(), &checkpoint).is_ok());
    }

    #[test]
    fn failed_checkpoint_rolls_back_admission() {
        let c = game_content::load_packs(&[
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/base")
        ])
        .unwrap();
        let mut h = test_host(c, 2);
        let before = h.room.version();
        let m = h.room.manifest().clone();
        assert!(
            h.transact(|r, now| r.join(1, "base:alder", "0", &m, now))
                .is_err()
        );
        assert_eq!(before, h.room.version());
        assert_eq!(h.room.lobby(0)["seats"][0]["online"], false);
    }
    #[test]
    fn four_tcp_peers_reconnect_without_replaying_the_world() {
        let c = game_content::map::compile_file(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample.northsea/map.json"),
            "1939-09-01",
            128,
            None,
        )
        .unwrap()
        .opening;
        let names = &c.scenario().countries[..4];
        let manifest = Manifest::new(&c);
        let h = test_host(c.clone(), 4);
        fs::create_dir_all(h.save.parent().unwrap()).unwrap();
        let shared = Arc::new(Mutex::new(h));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut handles = vec![];
        let mut connect = |i: usize, code: &str| {
            let server = Arc::clone(&shared);
            let socket = listener.try_clone().unwrap();
            let id = handles.len() as u64 + 1;
            handles.push(thread::spawn(move || {
                serve_peer(socket.accept().unwrap().0, server, id)
            }));
            let mut p = Peer::inspect(&format!("{address}#{code}"))?;
            p.join(
                Invitation {
                    country: names[i].clone(),
                    key: i.to_string(),
                },
                manifest.clone(),
            )?;
            Ok::<Peer, String>(p)
        };
        assert!(connect(0, "expired").is_err());
        let mut peers = Vec::new();
        for i in 0..4 {
            let mut p = connect(i, "local").unwrap();
            p.command(Command::Ready(true)).unwrap();
            peers.push(p);
        }
        peers[0].poll(false).unwrap();
        peers[0].command(Command::Start).unwrap();
        let mut local = game_sim::hourly::Engine::new(c.clone()).unwrap();
        for i in (0..4).rev() {
            peers[0].poll(false).unwrap();
            peers[0].command(Command::Step).unwrap();
            local.step(&[], None).unwrap();
            peers[i].poll(false).unwrap();
            let before = peers[i].cache.data.clone();
            drop(peers.remove(i));
            let deadline = Instant::now() + Duration::from_secs(5);
            while shared.lock().unwrap().room.lobby(0)["seats"][i]["online"] == true {
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(5));
            }
            let p = connect(i, "local").unwrap();
            assert_eq!(before, p.cache.data);
            peers.insert(i, p);
        }
        drop(peers);
        for handle in handles {
            handle.join().unwrap()
        }
        let host = shared.lock().unwrap();
        assert_eq!(host.room.world().unwrap(), local.save_json().unwrap());
        let backup = fs::read(host.save.with_extension("backup.json")).unwrap();
        assert!(Room::restore(c, "restart".into(), &backup).is_ok());
    }
}
