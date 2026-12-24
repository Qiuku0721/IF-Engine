//! One atomic file binds the engine snapshot, invitation hashes, receipt order
//! and still unexecuted inputs. Replay on cold boot checks the journal against
//! the saved world. Ordinary reconnects never replay simulation hours.
use super::*;
use crate::storage::publish;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    format: u32,
    manifest: Manifest,
    members: Vec<Member>,
    settings: Settings,
    origin: String,
    journal: Vec<Entry>,
    world: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    snapshot: Snapshot,
    checksum: String,
}
fn encode(v: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(v).map_err(|e| e.to_string())
}
fn checksum(s: &Snapshot) -> Result<String> {
    Ok(blake3::hash(&encode(s)?).to_hex().to_string())
}

impl Room {
    pub(crate) fn valid_local_checkpoint(bytes: &[u8]) -> Result<bool> {
        let envelope: Envelope = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if envelope.snapshot.format != 2 || checksum(&envelope.snapshot)? != envelope.checksum {
            return Err("damaged local checkpoint".into());
        }
        Ok(true)
    }
    pub fn checkpoint(&self) -> Result<Vec<u8>> {
        let snapshot = Snapshot {
            format: if self.local { 2 } else { 1 },
            manifest: self.manifest.clone(),
            members: self.members.clone(),
            settings: self.settings.clone(),
            origin: self.origin.as_ref().clone(),
            journal: self.journal.clone(),
            world: self.engine.save_json()?,
        };
        encode(&Envelope {
            checksum: checksum(&snapshot)?,
            snapshot,
        })
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let bytes = self.checkpoint()?;
        if path.try_exists().map_err(|e| e.to_string())? {
            let old = fs::read(path).map_err(|e| e.to_string())?;
            publish(&path.with_extension("backup.json"), &old)?;
        }
        publish(path, &bytes)
    }
    pub fn restore(content: Validated, epoch: String, bytes: &[u8]) -> Result<Self> {
        Self::restore_mode(content, epoch, bytes, false)
    }
    pub(super) fn restore_mode(
        content: Validated,
        epoch: String,
        bytes: &[u8],
        local: bool,
    ) -> Result<Self> {
        let Envelope {
            snapshot: s,
            checksum: hash,
        } = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if s.format != (if local { 2 } else { 1 }) || checksum(&s)? != hash {
            return Err("invalid room format or checksum".into());
        }
        s.manifest.check(&Manifest::new(&content))?;
        Engine::restore_json(content.clone(), &s.world)?;
        let invites = s
            .members
            .iter()
            .map(|m| (m.name.clone(), m.proof.clone()))
            .collect();
        let mut room = Room::build(content, invites, s.settings, epoch, Some(&s.origin), local)?;
        if room
            .members
            .iter()
            .zip(s.members)
            .any(|(a, b)| a.seat != b.seat)
        {
            return Err("seat mapping changed".into());
        }
        for entry in s.journal {
            let actor = entry.actor;
            if actor.is_some_and(|i| i >= room.members.len()) {
                return Err("invalid journal actor".into());
            }
            let clock = actor == Some(0) || room.settings.shared_clock;
            match entry.command {
                Command::Submit { tick, intent } => {
                    let i = actor.ok_or("missing sender")?;
                    if entry.automatic
                        && (!room.settings.caretaker
                            || !matches!(&*intent,Intent::Control(c) if c.order==limited() || c.order==ControlOrder::Manual))
                    {
                        return Err("invalid caretaker input".into());
                    }
                    let n = room.orders.len();
                    room.enqueue(i, tick, *intent, entry.automatic)?;
                    if room.orders.len() == n {
                        return Err("duplicate journal entry".into());
                    }
                    continue;
                }
                Command::Step if room.started && (actor.is_none() || clock) => {
                    room.settle(actor)?;
                    continue;
                }
                Command::Start if actor == Some(0) && !room.started => room.started = true,
                Command::Side(g) if room.started => {
                    let i = actor.ok_or("missing side sender")?;
                    room.engine.choose_side(room.members[i].seat, g)?;
                }
                Command::Ready(_) if !room.started && actor.is_some() => {}
                Command::Speed(0 | 1 | 2 | 4) if room.started && clock => {}
                _ => return Err("invalid room journal".into()),
            }
            room.record(actor, entry.command);
        }
        if room.world()? != s.world {
            return Err("room replay diverged".into());
        }
        Ok(room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checksum_alone_cannot_substitute_a_different_valid_world() {
        let c = game_content::load_packs(&[
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/base")
        ])
        .unwrap();
        let invites = c
            .scenario()
            .countries
            .iter()
            .take(2)
            .map(|name| (name.clone(), proof(name)))
            .collect();
        let room = Room::new(c.clone(), invites, Settings::default(), "one".into(), None).unwrap();
        let mut envelope: Envelope = serde_json::from_slice(&room.checkpoint().unwrap()).unwrap();
        let mut engine = Engine::new(c.clone()).unwrap();
        engine.step(&[], None).unwrap();
        envelope.snapshot.world = engine.save_json().unwrap();
        envelope.checksum = checksum(&envelope.snapshot).unwrap();
        let result = Room::restore(c, "two".into(), &encode(&envelope).unwrap());
        assert!(matches!(result,Err(e) if e.contains("replay diverged")));
    }
}
