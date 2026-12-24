//! Length-prefixed room transport shared by the TCP peer and server.
use game_content::Result;
use game_protocol::{Cache, Command, Frame, Invitation, Manifest, Stamp, Ticket};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};
const MAX_FRAME: usize = 8 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Request {
    Inspect(String),
    Join {
        code: String,
        invite: Invitation,
        manifest: Manifest,
    },
    Poll(Option<Stamp>),
    Command {
        base: Stamp,
        command: Command,
    },
}
#[derive(Serialize, Deserialize)]
pub enum Reply {
    Lobby(Manifest, serde_json::Value),
    Update(Box<Frame>, Option<Ticket>),
    Error(String),
}
pub fn write<T: Serialize>(stream: &mut TcpStream, v: &T) -> Result<usize> {
    let data = serde_json::to_vec(v).map_err(|e| e.to_string())?;
    if data.len() > MAX_FRAME {
        return Err("oversized response".into());
    }
    stream
        .write_all(&(data.len() as u32).to_be_bytes())
        .and_then(|_| stream.write_all(&data))
        .map_err(|e| e.to_string())?;
    Ok(data.len() + 4)
}
pub fn read<T: DeserializeOwned>(stream: &mut TcpStream, max: usize) -> Result<T> {
    let mut len = [0; 4];
    stream.read_exact(&mut len).map_err(|e| e.to_string())?;
    let len = u32::from_be_bytes(len) as usize;
    if len == 0 || len > max {
        return Err("invalid frame length".into());
    }
    let mut data = vec![0; len];
    stream.read_exact(&mut data).map_err(|e| e.to_string())?;
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}
pub fn configure(socket: &TcpStream) -> Result<()> {
    let timeout = Some(Duration::from_secs(15));
    socket
        .set_nodelay(true)
        .and_then(|_| socket.set_read_timeout(timeout))
        .and_then(|_| socket.set_write_timeout(timeout))
        .map_err(|e| e.to_string())
}

pub struct Peer {
    stream: TcpStream,
    code: String,
    pub cache: Cache,
    pub manifest: Manifest,
    pub lobby: serde_json::Value,
}
impl Peer {
    pub fn inspect(address: &str) -> Result<Self> {
        let (addr, code) = address.rsplit_once('#').ok_or("expected host:port#code")?;
        let mut stream = TcpStream::connect(addr).map_err(|e| e.to_string())?;
        configure(&stream)?;
        write(&mut stream, &Request::Inspect(code.into()))?;
        match read(&mut stream, MAX_FRAME)? {
            Reply::Lobby(manifest, lobby) => Ok(Self {
                stream,
                code: code.into(),
                cache: Cache::default(),
                manifest,
                lobby,
            }),
            Reply::Error(e) => Err(e),
            _ => Err("expected lobby".into()),
        }
    }
    fn exchange(&mut self, request: Request) -> Result<Option<Ticket>> {
        let full = matches!(request, Request::Poll(None) | Request::Join { .. });
        write(&mut self.stream, &request)?;
        match read(&mut self.stream, MAX_FRAME)? {
            Reply::Update(frame, ticket) => {
                let delta = frame.base.is_some();
                if full && delta {
                    return Err("expected full snapshot".into());
                }
                if let Err(error) = self.cache.apply(*frame) {
                    if !delta {
                        return Err(error);
                    }
                    // Recover the view without resending a command whose receipt
                    // may already have been committed on the server.
                    self.poll(true)?;
                }
                Ok(ticket)
            }
            Reply::Error(e) => Err(e),
            _ => Err("expected update".into()),
        }
    }
    pub fn join(&mut self, invite: Invitation, manifest: Manifest) -> Result<()> {
        self.manifest.check(&manifest)?;
        self.exchange(Request::Join {
            code: self.code.clone(),
            invite,
            manifest,
        })?;
        Ok(())
    }
    pub fn poll(&mut self, full: bool) -> Result<()> {
        let ack = if full { None } else { self.cache.stamp.clone() };
        self.exchange(Request::Poll(ack))?;
        Ok(())
    }
    pub fn command(&mut self, command: Command) -> Result<Option<Ticket>> {
        let base = self.cache.stamp.clone().ok_or("join first")?;
        self.exchange(Request::Command { base, command })
    }
}
