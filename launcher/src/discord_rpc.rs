use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DISCORD_APP_ID: &str = "1576652950648922253";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RpcState {
    Idle,
    Playing { instance: String, version: String },
}

pub struct DiscordRpc {
    tx: Sender<RpcState>,
}

fn write_frame(pipe: &mut File, opcode: u32, payload: &str) -> std::io::Result<()> {
    let bytes = payload.as_bytes();
    let mut buf = Vec::with_capacity(8 + bytes.len());
    buf.extend_from_slice(&opcode.to_le_bytes());
    buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(bytes);
    pipe.write_all(&buf)?;
    pipe.flush()
}

fn read_frame(pipe: &mut File) -> std::io::Result<String> {
    let mut hdr = [0u8; 8];
    pipe.read_exact(&mut hdr)?;
    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if len > 1024 * 1024 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body)?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

fn connect_discord() -> Option<File> {
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        if let Ok(mut pipe) = OpenOptions::new().read(true).write(true).open(&path) {
            let handshake = format!(r#"{{"v":1,"client_id":"{DISCORD_APP_ID}"}}"#);
            if write_frame(&mut pipe, 0, &handshake).is_ok() && read_frame(&mut pipe).is_ok() {
                return Some(pipe);
            }
        }
    }
    None
}

impl DiscordRpc {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<RpcState>();
        thread::spawn(move || {
            let mut pipe: Option<File> = None;
            let start_ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let pid = std::process::id();
            let mut nonce: u64 = 1;
            let mut current = RpcState::Idle;
            let mut dirty = true;

            loop {
                while let Ok(next) = rx.try_recv() {
                    if next != current {
                        current = next;
                        dirty = true;
                    }
                }

                if pipe.is_none() {
                    if let Some(p) = connect_discord() {
                        pipe = Some(p);
                        dirty = true;
                    }
                }

                if dirty {
                    if let Some(p) = pipe.as_mut() {
                        let (details, state_text) = match &current {
                            RpcState::Idle => ("En el launcher".to_string(), "Abyssal Client".to_string()),
                            RpcState::Playing { instance, version } => (
                                format!("Jugando {instance}"),
                                format!("Minecraft {version}"),
                            ),
                        };

                        let payload = serde_json::json!({
                            "cmd": "SET_ACTIVITY",
                            "args": {
                                "pid": pid,
                                "activity": {
                                    "details": details,
                                    "state": state_text,
                                    "timestamps": { "start": start_ts },
                                    "assets": {
                                        "large_image": "abyssal_logo",
                                        "large_text": "Abyssal Client"
                                    }
                                }
                            },
                            "nonce": nonce.to_string()
                        })
                        .to_string();
                        nonce += 1;

                        if write_frame(p, 1, &payload).is_ok() && read_frame(p).is_ok() {
                            dirty = false;
                        } else {
                            pipe = None;
                        }
                    }
                }

                thread::sleep(Duration::from_secs(2));
            }
        });

        Self { tx }
    }

    pub fn set_state(&self, state: RpcState) {
        let _ = self.tx.send(state);
    }
}
