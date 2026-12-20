use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tracing::{info, warn};

use crate::config::ActionConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerTelemetry {
    pub name: String,
    pub os: String,
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub temp_c: Option<f32>,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeMessage {
    Telemetry {
        name: String,
        os: String,
        cpu_pct: f32,
        ram_pct: f32,
        temp_c: Option<f32>,
    },
    RunAction {
        action: ActionConfig,
    },
    ActionResult {
        ok: bool,
        output: String,
    },
}

struct PeerEntry {
    tx: mpsc::UnboundedSender<String>,
    telemetry: PeerTelemetry,
}

#[derive(Clone)]
pub struct MultiPcBridge {
    peers: Arc<RwLock<HashMap<String, PeerEntry>>>,
}

impl MultiPcBridge {
    pub fn new() -> Self {
        Self {
            peers: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn register_peer(&self, name: String, tx: mpsc::UnboundedSender<String>) {
        info!("Multi-PC peer conectado: {name}");
        self.peers.write().insert(
            name.clone(),
            PeerEntry {
                tx,
                telemetry: PeerTelemetry {
                    name,
                    os: "unknown".into(),
                    cpu_pct: 0.0,
                    ram_pct: 0.0,
                    temp_c: None,
                    online: true,
                },
            },
        );
    }

    pub fn remove_peer(&self, name: &str) {
        info!("Multi-PC peer desconectado: {name}");
        self.peers.write().remove(name);
    }

    pub fn update_telemetry(&self, name: &str, os: String, cpu_pct: f32, ram_pct: f32, temp_c: Option<f32>) {
        if let Some(entry) = self.peers.write().get_mut(name) {
            entry.telemetry.os = os;
            entry.telemetry.cpu_pct = cpu_pct;
            entry.telemetry.ram_pct = ram_pct;
            entry.telemetry.temp_c = temp_c;
            entry.telemetry.online = true;
        }
    }

    pub fn list_peers(&self) -> Vec<PeerTelemetry> {
        self.peers.read().values().map(|e| e.telemetry.clone()).collect()
    }

    pub fn get_peer_telemetry(&self, name: &str) -> Option<PeerTelemetry> {
        self.peers.read().get(name).map(|e| e.telemetry.clone())
    }

    pub fn send_action_to_peer(&self, peer_name: &str, action: &ActionConfig) -> bool {
        if let Some(entry) = self.peers.read().get(peer_name) {
            let msg = BridgeMessage::RunAction {
                action: action.clone(),
            };
            if let Ok(raw) = serde_json::to_string(&msg) {
                return entry.tx.send(raw).is_ok();
            }
        }
        false
    }
}

/// Runs this binary in remote Multi-PC Agent mode (`visiondeckd --agent ws://<ip>:57111/ws/bridge --name PC-2 --token <tok>`)
pub async fn run_agent_mode(url: String, name: String, token: String) -> Result<()> {
    let full_url = if url.contains('?') {
        format!("{url}&name={name}&token={token}")
    } else {
        format!("{url}?name={name}&token={token}")
    };

    loop {
        info!("Conectando ao VisionDeck host em {full_url}...");
        match tokio_tungstenite::connect_async(&full_url).await {
            Ok((ws, _)) => {
                info!("Conectado como peer Multi-PC '{name}'!");
                let (mut sink, mut stream) = ws.split();
                let (tx, mut rx) = mpsc::unbounded_channel::<String>();

                let writer = tokio::spawn(async move {
                    while let Some(m) = rx.recv().await {
                        if sink.send(Message::Text(m.into())).await.is_err() {
                            break;
                        }
                    }
                });

                // Telemetry loop
                let tx_tel = tx.clone();
                let peer_name = name.clone();
                let telemetry_task = tokio::spawn(async move {
                    let mut sys = sysinfo::System::new_all();
                    loop {
                        sys.refresh_cpu_usage();
                        sys.refresh_memory();
                        let cpu = sys.global_cpu_usage();
                        let total = sys.total_memory().max(1) as f32;
                        let used = sys.used_memory() as f32;
                        let ram = (used / total) * 100.0;
                        let msg = BridgeMessage::Telemetry {
                            name: peer_name.clone(),
                            os: std::env::consts::OS.to_string(),
                            cpu_pct: cpu,
                            ram_pct: ram,
                            temp_c: None,
                        };
                        if let Ok(raw) = serde_json::to_string(&msg) {
                            if tx_tel.send(raw).is_err() {
                                break;
                            }
                        }
                        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    }
                });

                // Receive and execute remote actions locally on PC #2
                while let Some(Ok(Message::Text(txt))) = stream.next().await {
                    if let Ok(BridgeMessage::RunAction { action }) = serde_json::from_str(&txt) {
                        info!("Executando ação remota recebida do deck: {:?}", action);
                        let res = crate::actions::execute_standalone_action(&action).await;
                        let reply = BridgeMessage::ActionResult {
                            ok: res.is_ok(),
                            output: res.unwrap_or_else(|e| e.to_string()),
                        };
                        if let Ok(raw) = serde_json::to_string(&reply) {
                            let _ = tx.send(raw);
                        }
                    }
                }

                telemetry_task.abort();
                writer.abort();
                warn!("Conexão perdida com o host VisionDeck. Reconectando em 3s...");
            }
            Err(e) => {
                warn!("Falha ao conectar ao host ({e}). Tentando novamente em 3s...");
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
}
