//! Interactive JSON-lines client. While stdin is idle keep the connection alive.
use game_content::Result;
use game_protocol::{Command, Manifest};
use game_transport::Peer;
use std::{
    io::{self, BufRead, Write},
    sync::mpsc,
    thread,
    time::Duration,
};
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "content-info") {
        println!("{}", resolve_content(&args[1..])?.summary());
        return Ok(());
    }
    if let [mode, address, paths @ ..] = args.as_slice()
        && mode == "compare"
        && !paths.is_empty()
    {
        let local = Manifest::new(&content(paths)?);
        let peer = Peer::inspect(address)?;
        let issues = differences(&peer.manifest, &local);
        println!(
            "{}",
            serde_json::json!({"manifest":peer.manifest,"room":peer.lobby,"issues":issues})
        );
        return Ok(());
    }
    let mut peer = Peer::inspect(
        args.first()
            .ok_or("expected host:port#code [INVITATION CONTENT...]")?,
    )?;
    if args.len() == 1 {
        println!(
            "{}",
            serde_json::json!({"manifest":peer.manifest,"room":peer.lobby})
        );
        return Ok(());
    }
    let invite = serde_json::from_slice(&std::fs::read(&args[1]).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    peer.join(invite, Manifest::new(&content(&args[2..])?))?;
    let (send, recv) = mpsc::sync_channel(8);
    thread::spawn(move || {
        for line in io::stdin()
            .lock()
            .lines()
            .map_while(std::result::Result::ok)
        {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let mut result = Ok(None);
    loop {
        println!(
            "{}",
            serde_json::json!({"result":result,"view":peer.cache.data})
        );
        io::stdout().flush().map_err(|e| e.to_string())?;
        let line = loop {
            match recv.recv_timeout(Duration::from_secs(2)) {
                Ok(s) => break s,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                Err(mpsc::RecvTimeoutError::Timeout) => peer.poll(false)?,
            }
        };
        result = match line.trim() {
            "quit" => return Ok(()),
            "poll" | "" => peer.poll(false).map(|_| None),
            "full" => peer.poll(true).map(|_| None),
            cmd => serde_json::from_str::<Command>(cmd)
                .map_err(|e| e.to_string())
                .and_then(|cmd| peer.command(cmd)),
        };
        if result.is_err() {
            peer.poll(true)?;
        }
    }
}
fn content(paths: &[String]) -> Result<game_content::Validated> {
    Ok(resolve_content(paths)?.opening)
}
fn resolve_content(paths: &[String]) -> Result<game_content::Content> {
    game_content::Content::load(
        &paths
            .iter()
            .map(std::path::PathBuf::from)
            .collect::<Vec<_>>(),
    )
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}

// Explain all actionable differences before asking for an invitation.
// Peer::join independently checks the authoritative manifest on its own socket.
fn differences(room: &Manifest, local: &Manifest) -> Vec<String> {
    let Err(reason) = room.check(local) else {
        return vec![];
    };
    let mut issues = vec![];
    macro_rules! compare {
        ($field:ident, $label:literal) => {
            if room.$field != local.$field {
                issues.push(format!(
                    concat!($label, "  房间 {}  /  本地 {}"),
                    room.$field, local.$field
                ));
            }
        };
    }
    compare!(protocol, "协议");
    compare!(game, "游戏版本");
    compare!(rules, "规则");
    compare!(api, "内容 API");
    for p in &room.packs {
        let Some(q) = local.packs.iter().find(|q| q.id == p.id) else {
            issues.push(format!("缺包  {} @ {}", p.id, p.version));
            continue;
        };
        if (p.api_version, &p.version) != (q.api_version, &q.version) {
            issues.push(format!(
                "{}  房间 {} API {}  /  本地 {} API {}",
                p.id, p.version, p.api_version, q.version, q.api_version
            ));
        }
        for file in p
            .files
            .keys()
            .chain(q.files.keys().filter(|k| !p.files.contains_key(*k)))
        {
            if p.files.get(file) != q.files.get(file) {
                issues.push(format!("文件不同  {}/{file}", p.id));
            }
        }
    }
    for p in &local.packs {
        if !room.packs.iter().any(|q| q.id == p.id) {
            issues.push(format!("本地多出  {} @ {}", p.id, p.version));
        }
    }
    if room.packs.len() == local.packs.len()
        && room
            .packs
            .iter()
            .all(|p| local.packs.iter().any(|q| q.id == p.id))
        && room
            .packs
            .iter()
            .zip(&local.packs)
            .any(|(p, q)| p.id != q.id)
    {
        issues.push("加载顺序不同".into());
    }
    compare!(digest, "剧本摘要");
    if issues.is_empty() {
        issues.push(reason);
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_content::LockedPack;
    fn manifest() -> Manifest {
        Manifest {
            protocol: 1,
            game: "1".into(),
            rules: "a".into(),
            api: 1,
            digest: "a".into(),
            packs: ["a", "b"]
                .map(|id| LockedPack {
                    id: id.into(),
                    version: "1".into(),
                    api_version: 1,
                    files: Default::default(),
                })
                .into(),
        }
    }
    #[test]
    fn compare_membership_and_order() {
        let a = manifest();
        assert!(differences(&a, &a).is_empty());
        let mut b = a.clone();
        b.packs.reverse();
        assert_eq!(differences(&a, &b), ["加载顺序不同"]);
        b.packs[0].id = "c".into();
        assert_eq!(differences(&a, &b), ["缺包  b @ 1", "本地多出  c @ 1"]);
    }
    #[test]
    fn compare_same_ids() {
        let a = manifest();
        let mut b = a.clone();
        b.protocol += 1;
        b.rules = "other".into();
        b.packs[0].version = "2".into();
        b.packs[1].files.insert("map".into(), "hash".into());
        b.digest = "b".into();
        let issues = differences(&a, &b);
        assert_eq!(issues.len(), 5);
        assert!(issues.contains(&"文件不同  b/map".into()));
    }
}
