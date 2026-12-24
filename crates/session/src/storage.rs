//! Store complete snapshots. Never remove the existing save before publishing
//! the synced replacement. A failed migration leaves the original readable.
use game_content::{Result, Validated};
use game_sim::hourly::Engine;
use std::{
    fs,
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

// A Windows reader without FILE_SHARE_DELETE can temporarily prevent replacement.
// Retry only the atomic rename. Never reapply the game command or unlink the old save.
fn replace_snapshot(tmp: &Path, path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    for delay in [5, 10, 20, 40, 80, 160] {
        match fs::rename(tmp, path) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            result => return result,
        }
    }
    fs::rename(tmp, path)
}

#[cfg(all(test, windows))]
#[test]
fn publish_survives_brief_windows_read_lock() {
    use std::os::windows::fs::OpenOptionsExt;
    let path = std::env::temp_dir().join(format!("if-lock-{}.json", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    file.write_all(b"old").unwrap();
    let reader = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        drop(file);
    });
    publish(&path, b"new").unwrap();
    reader.join().unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new");
    fs::remove_file(path).unwrap();
}

pub(super) fn publish(path: &Path, data: &[u8]) -> Result<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::File::create_new(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    let result = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = result.and_then(|()| replace_snapshot(&tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(())
}

pub(super) fn save(engine: &Engine, path: &Path) -> Result<()> {
    save_bytes(path, engine.save_json()?.as_bytes())
}
pub(super) fn checkpoint(json: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Header {
        snapshot: Option<serde::de::IgnoredAny>,
    }
    serde_json::from_str::<Header>(json).is_ok_and(|h| h.snapshot.is_some())
}
pub(super) fn save_bytes(path: &Path, data: &[u8]) -> Result<()> {
    if path.try_exists().map_err(|e| e.to_string())? {
        let old = fs::read(path).map_err(|e| e.to_string())?;
        match std::str::from_utf8(&old)
            .map_err(|e| e.to_string())
            .and_then(|s| {
                if checkpoint(s) {
                    crate::room::Room::valid_local_checkpoint(s.as_bytes())
                } else {
                    Engine::inspect_json(s).map(|v| v.is_some())
                }
            }) {
            Ok(false) => {
                let original = path.with_extension("v1.json");
                if !original.try_exists().map_err(|e| e.to_string())? {
                    publish(&original, &old)?;
                }
            }
            Ok(true) => publish(&path.with_extension("backup.json"), &old)?,
            Err(_) => {
                let broken = path.with_extension("damaged.json");
                if !broken.try_exists().map_err(|e| e.to_string())? {
                    publish(&broken, &old)?;
                }
            }
        }
    }
    publish(path, data)
}

pub(super) fn load(content: &Validated, path: &Path) -> Result<Engine> {
    let json = fs::read_to_string(path)
        .map_err(|e| format!("cannot decode save file {}: {e}", path.display()))?;
    Engine::restore_json(content.clone(), &json)
}
