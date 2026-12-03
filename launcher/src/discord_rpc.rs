use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

/// Reemplaza este ID con el Application ID de tu app en https://discord.com/developers/applications
/// para que muestre el nombre e icono personalizado de Abyssal Client.
const DISCORD_APP_ID: &str = "11576652950648922253";

#[derive(Clone, Debug)]
pub enum RpcState {
    Idle,
    Playing { instance: String, version: String },
}

pub struct DiscordRpc {
    tx: Sender<RpcState>,
}

impl DiscordRpc {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<RpcState>();
        thread::spawn(move || {
            let mut client = DiscordIpcClient::new(DISCORD_APP_ID).ok();
            let mut connected = false;
            let start_ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            let mut current = RpcState::Idle;

            loop {
                while let Ok(next) = rx.try_recv() {
                    current = next;
                }

                if !connected {
                    if let Some(c) = client.as_mut() {
                        if c.connect().is_ok() {
                            connected = true;
                        }
                    }
                }

                if connected {
                    if let Some(c) = client.as_mut() {
                        let (details, state_text) = match &current {
                            RpcState::Idle => (
                                "En el launcher".to_string(),
                                "Abyssal Client".to_string(),
                            ),
                            RpcState::Playing { instance, version } => (
                                format!("Jugando {instance}"),
                                format!("Minecraft {version}"),
                            ),
                        };

                        let act = activity::Activity::new()
                            .details(&details)
                            .state(&state_text)
                            .timestamps(activity::Timestamps::new().start(start_ts))
                            .assets(
                                activity::Assets::new()
                                    .large_image("abyssal_logo")
                                    .large_text("Abyssal Client"),
                            );

                        if c.set_activity(act).is_err() {
                            connected = false;
                        }
                    }
                }

                thread::sleep(std::time::Duration::from_secs(5));
            }
        });

        Self { tx }
    }

    pub fn set_state(&self, state: RpcState) {
        let _ = self.tx.send(state);
    }
}
