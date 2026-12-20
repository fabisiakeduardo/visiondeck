use anyhow::{Result, bail};
use tokio::process::Command;
use tracing::info;

use crate::config::ActionConfig;

/// Executes standalone actions (usable both locally on the host AND remotely on Multi-PC agents)
pub async fn execute_standalone_action(action: &ActionConfig) -> Result<String> {
    match action {
        ActionConfig::None => Ok(String::new()),
        ActionConfig::Shell { command } => {
            info!("Executando shell: {command}");
            let out = Command::new("bash").arg("-lc").arg(command).output().await?;
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if out.status.success() {
                Ok(stdout)
            } else {
                bail!("Shell falhou: {stderr}")
            }
        }
        ActionConfig::OpenUrl { url } => {
            info!("Abrindo URL: {url}");
            let _ = Command::new("xdg-open").arg(url).spawn()?;
            Ok(format!("Aberto: {url}"))
        }
        ActionConfig::TypeText { text } => {
            info!("Digitando texto ({} chars)", text.len());
            let escaped = text.replace('\'', "'\\''");
            let cmd = format!(
                "if command -v wtype >/dev/null; then wtype '{}'; elif command -v xdotool >/dev/null; then xdotool type --clearmodifiers -- '{}'; elif command -v wl-copy >/dev/null; then printf '%s' '{}' | wl-copy; fi",
                escaped, escaped, escaped
            );
            let _ = Command::new("bash").arg("-lc").arg(&cmd).spawn()?;
            Ok("Texto enviado".into())
        }
        ActionConfig::LockScreen => {
            info!("Bloqueando tela...");
            let _ = Command::new("loginctl").arg("lock-session").spawn()?;
            Ok("Tela bloqueada".into())
        }
        ActionConfig::Hotkey { keys } => {
            info!("Disparando hotkey: {keys}");
            // Try xdotool (XWayland/X11) or ydotool if available
            let cmd = format!(
                "if command -v xdotool >/dev/null; then xdotool key --clearmodifiers {}; elif command -v ydotool >/dev/null; then ydotool key {}; fi",
                keys, keys
            );
            let _ = Command::new("bash").arg("-lc").arg(&cmd).spawn()?;
            Ok(format!("Hotkey {keys}"))
        }
        ActionConfig::Http {
            url,
            method,
            body,
            headers,
        } => {
            info!("HTTP {method} {url}");
            let client = reqwest::Client::new();
            let req_method = reqwest::Method::from_bytes(method.to_uppercase().as_bytes())
                .unwrap_or(reqwest::Method::GET);
            let mut req = client.request(req_method, url);
            for (k, v) in headers {
                req = req.header(k, v);
            }
            if let Some(b) = body {
                if !b.is_empty() {
                    req = req.body(b.clone());
                }
            }
            let resp = req.send().await?;
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            Ok(format!("{status}: {}", text.chars().take(120).collect::<String>()))
        }
        ActionConfig::Audio { op } => {
            match op.as_str() {
                "vol_up" => {
                    let _ = Command::new("wpctl")
                        .args(["set-volume", "-l", "1.5", "@DEFAULT_AUDIO_SINK@", "5%+"])
                        .status()
                        .await;
                }
                "vol_down" => {
                    let _ = Command::new("wpctl")
                        .args(["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"])
                        .status()
                        .await;
                }
                "mute" => {
                    let _ = Command::new("wpctl")
                        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                        .status()
                        .await;
                }
                "media_play" => {
                    let _ = Command::new("playerctl").arg("play-pause").status().await;
                }
                "media_next" => {
                    let _ = Command::new("playerctl").arg("next").status().await;
                }
                "media_prev" => {
                    let _ = Command::new("playerctl").arg("previous").status().await;
                }
                _ => bail!("Operação de áudio desconhecida: {op}"),
            }
            Ok(String::new())
        }
        ActionConfig::Docker { op, container } => {
            let sub = match op.as_str() {
                "start" | "stop" | "restart" => op.as_str(),
                _ => "restart",
            };
            let out = Command::new("docker").args([sub, container]).output().await?;
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        }
        ActionConfig::Obs {
            host,
            request,
            scene,
            ..
        } => {
            // Simple OBS WebSocket v5 fire-and-forget request (no-auth or local)
            use futures_util::{SinkExt, StreamExt};
            use tokio_tungstenite::tungstenite::Message;
            let url = if host.starts_with("ws://") || host.starts_with("wss://") {
                host.clone()
            } else {
                format!("ws://{host}")
            };
            let (mut ws, _) = tokio_tungstenite::connect_async(&url).await?;
            let _ = ws.next().await; // Hello
            let identify = serde_json::json!({ "op": 1, "d": { "rpcVersion": 1 } });
            ws.send(Message::Text(identify.to_string().into())).await?;
            let _ = ws.next().await; // Identified

            let req_data = if let Some(sc) = scene {
                serde_json::json!({ "sceneName": sc })
            } else {
                serde_json::json!({})
            };
            let req = serde_json::json!({
                "op": 6,
                "d": {
                    "requestType": request,
                    "requestId": uuid::Uuid::new_v4().to_string(),
                    "requestData": req_data
                }
            });
            ws.send(Message::Text(req.to_string().into())).await?;
            Ok(format!("OBS {request}"))
        }
        ActionConfig::Multi { steps } => {
            for step in steps {
                let _ = Box::pin(execute_standalone_action(&step.action)).await;
                if step.delay_ms > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(step.delay_ms)).await;
                }
            }
            Ok("Multi-action concluída".into())
        }
        _ => Ok(String::new()),
    }
}
