//! Discord Rich Presence over Discord's local IPC pipe ("Listening to Sigil").

use std::fs::File;
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use serde_json::json;

/// Sigil's Discord application, so the status reads "Listening to Sigil".
pub const DEFAULT_CLIENT_ID: &str = "1584818265434234902";

#[derive(Clone, PartialEq)]
pub struct Presence {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub image: Option<String>,
    /// Unix seconds when the song started and will end (shown as a progress bar).
    pub start: Option<i64>,
    pub end: Option<i64>,
}

pub enum Msg {
    Set(Option<Presence>),
    ClientId(String),
}

pub fn spawn(client_id: String) -> Sender<Msg> {
    let (tx, rx) = channel();
    std::thread::spawn(move || run(client_id, rx));
    tx
}

fn run(mut client_id: String, rx: Receiver<Msg>) {
    let mut pipe: Option<File> = None;
    let mut wanted: Option<Presence> = None;
    let mut dirty = false;
    loop {
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(Msg::Set(p)) => {
                dirty = dirty || p != wanted;
                wanted = p;
            }
            Ok(Msg::ClientId(id)) => {
                if id != client_id {
                    client_id = id;
                    pipe = None;
                    dirty = true;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Coalesce bursts (seeking, skipping).
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Set(p) => {
                    dirty = dirty || p != wanted;
                    wanted = p;
                }
                Msg::ClientId(id) => {
                    client_id = id;
                    pipe = None;
                    dirty = true;
                }
            }
        }
        if pipe.is_none() {
            pipe = connect(&client_id);
            dirty = pipe.is_some();
        }
        if !dirty {
            continue;
        }
        if let Some(p) = pipe.as_mut() {
            if set_activity(p, wanted.as_ref()).is_err() {
                pipe = None;
            } else {
                dirty = false;
            }
        }
    }
}

fn connect(client_id: &str) -> Option<File> {
    for i in 0..10 {
        let Ok(mut f) = File::options().read(true).write(true).open(format!(r"\\?\pipe\discord-ipc-{i}")) else { continue };
        if send(&mut f, 0, &json!({"v": 1, "client_id": client_id})).is_ok() && recv(&mut f).is_ok() {
            return Some(f);
        }
    }
    None
}

fn set_activity(f: &mut File, p: Option<&Presence>) -> std::io::Result<()> {
    let activity = p.map(|p| {
        let mut a = json!({
            "type": 2,
            "details": trim(&p.title),
            "state": trim(&if p.artist.is_empty() { "Unknown artist".to_string() } else { format!("by {}", p.artist) }),
            "assets": {},
            "instance": false,
        });
        if let (Some(s), Some(e)) = (p.start, p.end) {
            a["timestamps"] = json!({"start": s * 1000, "end": e * 1000});
        }
        if let Some(img) = &p.image {
            a["assets"]["large_image"] = json!(img);
            if !p.album.is_empty() {
                a["assets"]["large_text"] = json!(trim(&p.album));
            }
        }
        a
    });
    let nonce = format!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    send(f, 1, &json!({"cmd": "SET_ACTIVITY", "args": {"pid": std::process::id(), "activity": activity}, "nonce": nonce}))?;
    recv(f).map(|_| ())
}

/// Discord rejects fields shorter than 2 or longer than 128 characters.
fn trim(s: &str) -> String {
    let mut t: String = s.chars().take(127).collect();
    while t.chars().count() < 2 {
        t.push(' ');
    }
    t
}

fn send(f: &mut File, op: u32, v: &serde_json::Value) -> std::io::Result<()> {
    let body = v.to_string();
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body.as_bytes());
    f.write_all(&frame)
}

fn recv(f: &mut File) -> std::io::Result<serde_json::Value> {
    let mut head = [0u8; 8];
    f.read_exact(&mut head)?;
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    let mut body = vec![0u8; len.min(1 << 20)];
    f.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body).unwrap_or_default())
}
