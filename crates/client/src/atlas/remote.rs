//! Server-owned campaign. Only the network thread touches the socket.
//! An ambiguous disconnect always leads to a new full projection, never a retry
//! of an order whose acceptance is unknown.
use super::*;
use game_protocol::{
    ArmyOrder, Cache, Clause, Command, ControlOrder, DiplomaticOrder as Dip, Force, Invitation,
    Mandate, Manifest, Posture, RoomView, Status, StrategyOrder, Terms,
};
use game_transport::Peer;
use std::{
    sync::{
        Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    time::Duration,
};
mod panel;
mod probe;

enum Request {
    Send(u64, Command),
    Reconnect,
}
enum Incoming {
    View(Box<Cache>, bool, Option<String>),
    Offline(String),
}
pub(super) struct Link {
    tx: SyncSender<Request>,
    rx: Mutex<Receiver<Incoming>>,
    cache: Cache,
    room: Option<RoomView>,
    busy: bool,
    online: bool,
    notice: String,
    tab: usize,
    page: usize,
    probe: Option<probe::Run>,
}
fn connect(address: &str, invite: &[u8], manifest: &Manifest) -> GameResult<Peer> {
    let mut p = Peer::inspect(address)?;
    let seat: Invitation = serde_json::from_slice(invite).map_err(|_| "invalid seat file")?;
    p.join(seat, manifest.clone())?;
    Ok(p)
}
fn network(
    address: String,
    invite: Vec<u8>,
    manifest: Manifest,
    rx: Receiver<Request>,
    tx: SyncSender<Incoming>,
) {
    let mut initial = true;
    loop {
        let mut peer = match connect(&address, &invite, &manifest) {
            Ok(p) => p,
            Err(e) => {
                if tx.send(Incoming::Offline(e)).is_err() {
                    return;
                }
                if matches!(
                    rx.recv_timeout(Duration::from_secs(2)),
                    Err(RecvTimeoutError::Disconnected)
                ) {
                    return;
                }
                continue;
            }
        };
        let text = if initial {
            "已连接"
        } else {
            "已重连，已重新同步"
        };
        initial = false;
        if tx
            .send(Incoming::View(
                Box::new(peer.cache.clone()),
                true,
                Some(text.into()),
            ))
            .is_err()
        {
            return;
        }
        loop {
            let stamp = peer.cache.stamp.as_ref().unwrap();
            let version = stamp.version;
            let previous_digest = stamp.digest.clone();
            let (answer, notice) = match rx.recv_timeout(Duration::from_millis(120)) {
                Err(RecvTimeoutError::Disconnected) => return,
                Ok(Request::Reconnect) => break,
                Err(RecvTimeoutError::Timeout) => {
                    if peer.poll(false).is_err() {
                        break;
                    }
                    if peer.cache.stamp.as_ref().unwrap().version == version
                        && peer.cache.stamp.as_ref().unwrap().digest == previous_digest
                    {
                        continue;
                    }
                    (false, None)
                }
                Ok(Request::Send(base, cmd)) => {
                    let reply = if base != version && cmd != Command::Speed(0) {
                        Err("房间已更新，请重新选择".into())
                    } else {
                        peer.command(cmd)
                    };
                    match reply {
                        Ok(ticket) => (
                            true,
                            Some(ticket.map_or("已同步".into(), |t| {
                                format!("第 {} 时 · 命令 {} 已排队", t.tick, t.request)
                            })),
                        ),
                        Err(e) => {
                            if peer.poll(true).is_err() {
                                break;
                            }
                            (true, Some(format!("未执行  {e}")))
                        }
                    }
                }
            };
            if tx
                .send(Incoming::View(Box::new(peer.cache.clone()), answer, notice))
                .is_err()
            {
                return;
            }
        }
        drop(peer);
        if tx
            .send(Incoming::Offline("连接中断，正在重连".into()))
            .is_err()
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(350));
        while rx.try_recv().is_ok() {}
    }
}
impl Board {
    pub(super) fn attach_room(&mut self) {
        let args: Vec<_> = std::env::args().collect();
        let invite = std::fs::read(&args[3]).expect("read seat file");
        let manifest = Manifest::new(self.host().definitions());
        let (tx, commands) = mpsc::sync_channel(1);
        let (incoming, rx) = mpsc::sync_channel(2);
        let address = args[2].clone();
        std::thread::spawn(move || network(address, invite, manifest, commands, incoming));
        self.selected = 0;
        self.palette_layer = None;
        self.remote = Some(Link {
            tx,
            rx: Mutex::new(rx),
            cache: default(),
            room: None,
            busy: false,
            online: false,
            notice: "正在核对房间和席位".into(),
            tab: 0,
            page: 0,
            probe: (args[1] == "remote-probe").then(probe::Run::new),
        });
    }
    fn receive(&mut self, cache: &Cache) -> GameResult<RoomView> {
        let game = &mut self.games[self.current];
        let c = game.host.definitions();
        let first = game.view.seat.is_empty();
        let (view, room) = cache.project(c)?;
        let focus = c.corridor().map(|r| {
            if view.regions[&r.source].repair.is_some() {
                r.source.clone()
            } else {
                r.workshop.clone()
            }
        });
        game.view = view;
        game.palettes = default();
        self.palette_layer = None;
        if first {
            self.setup_army();
            self.init_strategy();
            if let Some(k) = focus {
                self.locate(&k);
                self.layer = 3;
            }
        }
        self.dirty = true;
        Ok(room)
    }
}
impl Link {
    fn send(&mut self, cmd: Command) {
        if self.online
            && !self.busy
            && let Some(s) = &self.cache.stamp
            && self.tx.try_send(Request::Send(s.version, cmd)).is_ok()
        {
            self.busy = true;
        }
    }
    fn sync(&mut self, b: &mut Board) {
        while let Ok(msg) = self.rx.get_mut().unwrap().try_recv() {
            b.dirty = true;
            match msg {
                Incoming::Offline(error) => {
                    self.online = false;
                    self.busy = false;
                    self.notice = error;
                }
                Incoming::View(cache, answer, note) => {
                    if answer {
                        self.busy = false;
                    }
                    if let Some(msg) = note {
                        self.notice = msg;
                    }
                    match b.receive(&cache) {
                        Ok(room) => {
                            if b.view().tick == b.view().end
                                && self
                                    .room
                                    .as_ref()
                                    .is_none_or(|old| old.lobby.tick != b.view().end)
                            {
                                self.tab = 4;
                                self.page = 0;
                            }
                            self.room = Some(room);
                            self.cache = *cache;
                            self.online = true;
                        }
                        Err(e) => {
                            self.online = false;
                            self.notice = e;
                        }
                    }
                }
            }
        }
    }
    fn reconnect(&mut self) {
        if !self.busy && self.tx.try_send(Request::Reconnect).is_ok() {
            self.busy = true;
            self.online = false;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut board: ResMut<Board>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    mut wheel: MessageReader<MouseWheel>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(mut net) = board.remote.take() else {
        return;
    };
    let b = &mut *board;
    net.sync(b);
    if let Some(mut run) = net.probe.take() {
        run.frame(&mut net, b, &mut commands, &mut exit);
        net.probe = Some(run);
    } else {
        let p = window
            .cursor_position()
            .map_or(Vec2::NEG_ONE, |p| p / window.size() * SCREEN);
        let delta = wheel.read().map(|w| w.y).sum::<f32>();
        let pressed = mouse.pressed(MouseButton::Left);
        if b.pointer != p || b.pressed != pressed {
            b.dirty = true;
        }
        b.pointer = p;
        b.pressed = pressed;
        if mouse.just_pressed(MouseButton::Left) {
            net.click(b, p);
        }
        if keys.just_pressed(KeyCode::F10) {
            net.reconnect();
        }
        if b.map_input(p) {
            b.hover = b.hit(p);
            if delta != 0. {
                b.cam.zoom(p, 1.18f32.powf(delta.clamp(-4., 4.)));
                b.dirty = true;
            }
            if mouse.pressed(MouseButton::Right) {
                if let Some(prev) = b.drag.replace(p) {
                    b.cam.pan(p - prev);
                    b.dirty = true;
                }
            } else {
                b.drag = None;
            }
        } else {
            b.drag = None;
        }
        if let Some(link) = b.host().definitions().corridor() {
            let key = if keys.just_pressed(KeyCode::KeyQ) {
                Some(link.source.clone())
            } else if keys.just_pressed(KeyCode::KeyW) {
                Some(link.destination.clone())
            } else if keys.just_pressed(KeyCode::KeyE) {
                Some(link.workshop.clone())
            } else {
                None
            };
            if let Some(k) = key {
                b.locate(&k);
                b.dirty = true;
                net.page = 0;
            }
        }
        if keys.just_pressed(KeyCode::Home) {
            b.cam = CameraMap::new(b.atlas.raster.size, b.atlas.raster.wrap_x, true);
            b.dirty = true;
        }
        if keys.just_pressed(KeyCode::Space)
            && net.controls(b).iter().any(|(_, c)| *c == Command::Step)
        {
            net.send(Command::Step);
        }
    }
    b.remote = Some(net);
}
