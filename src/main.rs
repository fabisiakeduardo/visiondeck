mod actions;
mod bridge;
mod canvas;
mod config;
mod hid;
mod icons;
mod render;
mod sd_sdk;
mod store;
mod widgets;
mod window;

use anyhow::Result;
use axum::{
    Json, Router,
    extract::{
        Multipart, Path as AxumPath, Query, State,
        ws::{Message as AxumWsMsg, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use parking_lot::RwLock;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, mpsc};
use tower_http::{cors::CorsLayer, services::ServeDir};
use tracing::{info, warn};

use crate::bridge::{BridgeMessage, MultiPcBridge};
use crate::config::{ActionConfig, AppConfig, KeyConfig};
use crate::hid::{DeviceEvent, VisionDevice};
use crate::render::{decode_data_url_image, image_to_png_data_url, render_key_tile};
use crate::sd_sdk::StreamDeckSdkHost;
use crate::widgets::TelemetryCollector;

#[derive(Parser, Debug)]
#[command(name = "visiondeckd", about = "Controlador VisionDeck para Rise Mode Vision 01")]
struct Cli {
    /// Porta HTTP/UI/Bridge do daemon
    #[arg(long, default_value_t = 57111)]
    port: u16,

    /// Modo agente remoto Multi-PC (ex: ws://192.168.1.10:57111/ws/bridge)
    #[arg(long)]
    agent: Option<String>,

    /// Nome deste PC no modo agente Multi-PC
    #[arg(long, default_value = "PC-2")]
    name: String,

    /// Token de pareamento para o modo agente Multi-PC
    #[arg(long, default_value = "")]
    token: String,
}

#[derive(Clone)]
struct AppState {
    device: VisionDevice,
    config: Arc<RwLock<AppConfig>>,
    folder_stack: Arc<RwLock<Vec<String>>>,
    telemetry: TelemetryCollector,
    sd_sdk: StreamDeckSdkHost,
    bridge: MultiPcBridge,
    previews: Arc<RwLock<Vec<String>>>, // 18 PNG data URLs for live UI mirror
    ui_tx: broadcast::Sender<String>,
    render_kick: mpsc::UnboundedSender<()>,
    last_input: Arc<RwLock<Instant>>,
    force_render: Arc<AtomicBool>,
    tray_items: Arc<RwLock<Vec<render::TrayNotification>>>,
}

impl AppState {
    fn notify_ui(&self, payload: Value) {
        let _ = self.ui_tx.send(payload.to_string());
    }

    fn kick_render(&self) {
        self.force_render.store(true, Ordering::Release);
        let _ = self.render_kick.send(());
    }

    fn current_view_keys(&self, cfg: &AppConfig) -> Option<Vec<KeyConfig>> {
        let stack = self.folder_stack.read();
        if let Some(fid) = stack.last() {
            if let Some(prof) = cfg.active_profile_ref() {
                if let Some(folder_page) = prof.folders.get(fid) {
                    return Some(folder_page.keys.clone());
                }
            }
        }
        cfg.active_page_ref().map(|p| p.keys.clone())
    }

    /// Renders all 18 slots (or active canvas) to the physical Vision 01 & updates UI previews
    fn render_frame(&self, canvas_t: f32) {
        let cfg = self.config.read().clone();

        if cfg.canvas_preset != "off" {
            let full_img = if cfg.canvas_preset == "custom" {
                cfg.canvas_image_b64
                    .as_deref()
                    .and_then(|u| decode_data_url_image(u, 600, 291))
                    .unwrap_or_else(|| canvas::render_shader_frame("aurora", canvas_t))
            } else {
                canvas::render_shader_frame(&cfg.canvas_preset, canvas_t)
            };

            let tiles = canvas::slice_spanning_image(&full_img);
            let mut previews = self.previews.write();
            let mut queued = 0usize;
            for (slot, tile) in tiles {
                if (slot as usize) < previews.len() {
                    previews[slot as usize] = image_to_png_data_url(&tile);
                }
                if let Ok(Some(_)) = self.device.queue_slot_image(slot, &tile) {
                    queued += 1;
                    if queued >= 5 {
                        let _ = self.device.commit();
                        queued = 0;
                    }
                }
            }
            if queued > 0 {
                let _ = self.device.commit();
            }
            return;
        }

        let Some(keys) = self.current_view_keys(&cfg) else { return };
        let mut changed_any = false;
        let mut new_previews = self.previews.read().clone();
        let full_side = cfg.side_screen_mode == "full_image" || cfg.side_screen_mode == "tray";

        let mut queued_count = 0usize;
        let mut queued_bytes = 0usize;
        for key in &keys {
            if key.slot >= 18 {
                continue;
            }
            // In full_image/tray side-screen mode, do not overwrite slots 15..17 so the seamless 854x480 right panel shines through!
            if full_side && key.slot >= 15 {
                continue;
            }
            let mut overlay = self.telemetry.build_overlay(&key.widget, &self.bridge);

            // Overlay Stream Deck SDK plugin image/title if bound
            if let ActionConfig::StreamDeckPlugin { context, .. } = &key.action {
                if let Some(pv) = self.sd_sdk.get_context_visual(context) {
                    let mut ov = overlay.unwrap_or_default();
                    ov.plugin_image_data_url = pv.image_data_url;
                    ov.plugin_title = pv.title;
                    overlay = Some(ov);
                }
            }

            let tile = render_key_tile(key, overlay.as_ref());
            let data_url = image_to_png_data_url(&tile);
            if new_previews[key.slot as usize] != data_url {
                new_previews[key.slot as usize] = data_url;
                changed_any = true;
            }
            if let Ok(Some(bytes)) = self.device.queue_slot_image(key.slot, &tile) {
                queued_count += 1;
                queued_bytes += bytes;
                // Batch up to 3 keys / 6KB per atomic STP flip for zero JPEG corruption on 293s v1
                if queued_count >= 3 || queued_bytes >= 6_000 {
                    let _ = self.device.commit();
                    queued_count = 0;
                    queued_bytes = 0;
                }
            }
        }
        if queued_count > 0 {
            let _ = self.device.commit();
        }

        if changed_any {
            *self.previews.write() = new_previews.clone();
            self.notify_ui(json!({ "type": "previews", "previews": new_previews }));
        }
    }

    async fn trigger_slot(&self, slot: u8) {
        *self.last_input.write() = Instant::now();
        self.notify_ui(json!({ "type": "key_press", "slot": slot }));

        let cfg = self.config.read().clone();
        // If canvas is active, pressing any key turns canvas off so user regains control immediately
        if cfg.canvas_preset != "off" {
            {
                let mut w = self.config.write();
                w.canvas_preset = "off".into();
                let _ = w.save();
            }
            self.device.invalidate_cache();
            self.kick_render();
            self.notify_ui(json!({ "type": "state_changed" }));
            return;
        }

        let Some(keys) = self.current_view_keys(&cfg) else { return };
        let Some(key) = keys.iter().find(|k| k.slot == slot).cloned() else { return };

        // Multi-PC remote routing!
        if key.target != "local" && !key.target.is_empty() {
            let sent = self.bridge.send_action_to_peer(&key.target, &key.action);
            info!("Ação da tecla {slot} enviada ao peer '{}': ok={sent}", key.target);
            self.notify_ui(json!({
                "type": "toast",
                "message": if sent { format!("Enviado para {}", key.target) } else { format!("Peer {} offline", key.target) }
            }));
            return;
        }

        match &key.action {
            ActionConfig::Brightness { delta } => {
                let cur = self.device.brightness_value() as i16;
                let next = (cur + *delta as i16).clamp(5, 100) as u8;
                let _ = self.device.set_brightness(next);
                {
                    let mut w = self.config.write();
                    w.brightness = next;
                    let _ = w.save();
                }
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::SwitchPage { page } => {
                self.folder_stack.write().clear();
                {
                    let mut w = self.config.write();
                    w.active_page = *page;
                    let _ = w.save();
                }
                self.notify_streamdeck_appear();
                self.kick_render();
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::NextPage => {
                self.folder_stack.write().clear();
                {
                    let mut w = self.config.write();
                    let count = w.active_profile_ref().map(|p| p.pages.len()).unwrap_or(1).max(1);
                    w.active_page = (w.active_page + 1) % count;
                    let _ = w.save();
                }
                self.notify_streamdeck_appear();
                self.kick_render();
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::PrevPage => {
                self.folder_stack.write().clear();
                {
                    let mut w = self.config.write();
                    let count = w.active_profile_ref().map(|p| p.pages.len()).unwrap_or(1).max(1);
                    w.active_page = (w.active_page + count - 1) % count;
                    let _ = w.save();
                }
                self.notify_streamdeck_appear();
                self.kick_render();
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::OpenFolder { folder_id } => {
                self.folder_stack.write().push(folder_id.clone());
                self.notify_streamdeck_appear();
                self.kick_render();
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::FolderBack => {
                self.folder_stack.write().pop();
                self.notify_streamdeck_appear();
                self.kick_render();
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::SwitchProfile { profile } => {
                {
                    let mut w = self.config.write();
                    w.active_profile = profile.clone();
                    w.active_page = 0;
                    let _ = w.save();
                }
                self.notify_streamdeck_appear();
                self.kick_render();
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::CanvasToggle { preset } => {
                {
                    let mut w = self.config.write();
                    w.canvas_preset = if w.canvas_preset == *preset { "off".into() } else { preset.clone() };
                    let _ = w.save();
                }
                self.device.invalidate_cache();
                self.kick_render();
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::StreamDeckPlugin {
                plugin_uuid,
                action_uuid,
                context,
                settings,
            } => {
                self.sd_sdk.send_key_event(plugin_uuid, action_uuid, context, slot, settings);
            }
            other => {
                let action_clone = other.clone();
                let is_audio = matches!(action_clone, ActionConfig::Audio { .. });
                let st = self.clone();
                tokio::spawn(async move {
                    match actions::execute_standalone_action(&action_clone).await {
                        Ok(out) => {
                            if !out.is_empty() {
                                st.notify_ui(json!({ "type": "toast", "message": out }));
                            }
                        }
                        Err(e) => {
                            warn!("Erro na ação slot {slot}: {e}");
                            st.notify_ui(json!({ "type": "toast", "message": format!("Erro: {e}") }));
                        }
                    }
                    if is_audio {
                        st.telemetry.refresh_audio_now();
                        // Schedule a non-forced refresh right after the 850ms idle window
                        tokio::time::sleep(Duration::from_millis(880)).await;
                        let _ = st.render_kick.send(());
                    }
                });
            }
        }
    }

    fn notify_streamdeck_appear(&self) {
        let cfg = self.config.read();
        if let Some(page) = cfg.active_page_ref() {
            for k in &page.keys {
                if let ActionConfig::StreamDeckPlugin {
                    plugin_uuid,
                    action_uuid,
                    context,
                    settings,
                } = &k.action
                {
                    self.sd_sdk
                        .notify_will_appear(plugin_uuid, action_uuid, context, k.slot, settings);
                }
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "visiondeckd=info".into()),
        )
        .init();

    let cli = Cli::parse();

    // Multi-PC Remote Agent Mode!
    if let Some(agent_url) = cli.agent {
        return bridge::run_agent_mode(agent_url, cli.name, cli.token).await;
    }

    let cfg = AppConfig::load_or_default();
    let device = VisionDevice::new();
    let _ = device.set_brightness(cfg.brightness);
    device.start_background_loop();

    let telemetry = TelemetryCollector::new();
    telemetry.start_loop();

    let sd_sdk = StreamDeckSdkHost::new();
    sd_sdk.scan_plugins();
    sd_sdk.start_ws_server().await;

    let bridge = MultiPcBridge::new();
    let (ui_tx, _) = broadcast::channel(128);
    let (render_kick, mut render_rx) = mpsc::unbounded_channel::<()>();

    let (sd_vis_tx, mut sd_vis_rx) = mpsc::unbounded_channel::<String>();
    sd_sdk.set_visual_notifier(sd_vis_tx);

    let state = AppState {
        device: device.clone(),
        config: Arc::new(RwLock::new(cfg)),
        folder_stack: Arc::new(RwLock::new(Vec::new())),
        telemetry,
        sd_sdk,
        bridge,
        previews: Arc::new(RwLock::new(vec![String::new(); 18])),
        ui_tx,
        render_kick: render_kick.clone(),
        last_input: Arc::new(RwLock::new(Instant::now() - Duration::from_secs(10))),
        force_render: Arc::new(AtomicBool::new(true)),
        tray_items: Arc::new(RwLock::new(vec![
            render::TrayNotification {
                source: "ORCA".into(),
                title: "VisionDeck OK".into(),
                body: "Driver Rust ativo".into(),
                time: chrono::Local::now().format("%H:%M").to_string(),
                color: "#6366F1".into(),
            },
            render::TrayNotification {
                source: "OPENBOT".into(),
                title: "Pronto p/ feed".into(),
                body: "POST /api/tray/notify".into(),
                time: chrono::Local::now().format("%H:%M").to_string(),
                color: "#06B6D4".into(),
            },
        ])),
    };

    // Bridge SD plugin visual updates -> deck render
    {
        let kick = render_kick.clone();
        tokio::spawn(async move {
            while sd_vis_rx.recv().await.is_some() {
                let _ = kick.send(());
            }
        });
    }

    // Listen to physical Vision 01 events (connect/disconnect/key press)
    {
        let st = state.clone();
        let mut dev_rx = device.subscribe();
        tokio::spawn(async move {
            while let Ok(ev) = dev_rx.recv().await {
                match ev {
                    DeviceEvent::Connected { path } => {
                        info!("Hardware pronto em {path}, desenhando página ativa...");
                        st.device.invalidate_cache();
                        st.notify_streamdeck_appear();
                        st.kick_render();
                        st.notify_ui(json!({ "type": "state_changed" }));
                    }
                    DeviceEvent::Disconnected => {
                        st.notify_ui(json!({ "type": "state_changed" }));
                    }
                    DeviceEvent::KeyPress { visual_slot, .. } => {
                        info!("Tecla física pressionada: slot {visual_slot}");
                        st.trigger_slot(visual_slot).await;
                    }
                }
            }
        });
    }

    // Render loop + idle keepalive (every ~10s)
    {
        let st = state.clone();
        tokio::spawn(async move {
            let mut canvas_t = 0.0f32;
            let mut last_keepalive = Instant::now();
            loop {
                let is_animated_canvas = {
                    let p = &st.config.read().canvas_preset;
                    p == "aurora" || p == "plasma" || p == "matrix"
                };

                let forced = st.force_render.swap(false, Ordering::AcqRel);
                let idle_for = st.last_input.read().elapsed();

                // Input Priority Guard: never interrupt the MCU with background USB writes
                // while the user is actively clicking keys (850ms idle window).
                if forced || idle_for >= Duration::from_millis(850) {
                    let st_blocking = st.clone();
                    let t_now = canvas_t;
                    let do_ka = last_keepalive.elapsed() >= Duration::from_secs(10);
                    if do_ka {
                        last_keepalive = Instant::now();
                    }
                    let _ = tokio::task::spawn_blocking(move || {
                        if do_ka && st_blocking.device.is_connected() {
                            let _ = st_blocking.device.keepalive();
                        }
                        st_blocking.render_frame(t_now);
                    })
                    .await;
                }

                if is_animated_canvas {
                    canvas_t += 0.22;
                    tokio::time::sleep(Duration::from_millis(80)).await;
                } else {
                    tokio::select! {
                        _ = render_rx.recv() => {
                            while render_rx.try_recv().is_ok() {}
                        }
                        _ = tokio::time::sleep(Duration::from_millis(1200)) => {}
                    }
                }
            }
        });
    }

    // Active-window auto-profile switcher (GNOME Wayland via D-Bus / X11 fallback)
    {
        let st = state.clone();
        tokio::spawn(async move {
            let mut last_win = String::new();
            loop {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                let auto_on = st.config.read().auto_switch_window;
                if !auto_on {
                    continue;
                }
                let win = tokio::task::spawn_blocking(window::get_active_window)
                    .await
                    .ok()
                    .flatten();
                if let Some(w) = win {
                    if w == last_win {
                        continue;
                    }
                    last_win = w.clone();
                    let wl = w.to_lowercase();
                    let target_profile = {
                        let cfg = st.config.read();
                        cfg.profiles
                            .iter()
                            .find(|p| {
                                p.match_window
                                    .as_deref()
                                    .map(|m| !m.trim().is_empty() && wl.contains(&m.trim().to_lowercase()))
                                    .unwrap_or(false)
                            })
                            .map(|p| p.name.clone())
                    };
                    if let Some(pname) = target_profile {
                        let changed = {
                            let mut cfg = st.config.write();
                            if cfg.active_profile != pname {
                                cfg.active_profile = pname.clone();
                                cfg.active_page = 0;
                                true
                            } else {
                                false
                            }
                        };
                        if changed {
                            info!("Auto-switch de perfil para '{pname}' (janela: {w})");
                            st.folder_stack.write().clear();
                            st.notify_streamdeck_appear();
                            st.kick_render();
                            st.notify_ui(json!({ "type": "state_changed" }));
                        }
                    }
                }
            }
        });
    }

    // Build Axum router
    let ui_dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui/dist");
    let plugins_dir = StreamDeckSdkHost::plugins_dir();

    let app = Router::new()
        .route("/api/state", get(api_state))
        .route("/api/icons", get(api_icons))
        .route("/api/config", post(api_save_config))
        .route("/api/key/{slot}", post(api_update_key))
        .route("/api/keys/swap", post(api_swap_keys))
        .route("/api/trigger/{slot}", post(api_trigger_slot))
        .route("/api/brightness", post(api_brightness))
        .route("/api/page", post(api_switch_page))
        .route("/api/pages/add", post(api_add_page))
        .route("/api/pages/delete", post(api_delete_page))
        .route("/api/folders/create", post(api_create_folder))
        .route("/api/folders/nav", post(api_folder_nav))
        .route("/api/profile", post(api_switch_profile))
        .route("/api/profiles/add", post(api_add_profile))
        .route("/api/profiles/auto_switch", post(api_toggle_auto_switch))
        .route("/api/canvas", post(api_set_canvas))
        .route("/api/background", post(api_set_background))
        .route("/api/side_screen", post(api_set_side_screen))
        .route("/api/tray/notify", post(api_tray_notify))
        .route("/api/plugins/install", post(api_install_plugin))
        .route("/api/plugins/{uuid}/launch", post(api_launch_plugin))
        .route("/api/store/catalog", get(api_store_catalog))
        .route("/api/store/install", post(api_store_install))
        .route("/ws/ui", get(ws_ui_handler))
        .route("/ws/bridge", get(ws_bridge_handler))
        .nest_service("/plugins", ServeDir::new(plugins_dir))
        .fallback_service(ServeDir::new(ui_dist))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let bind_addr = format!("0.0.0.0:{}", cli.port);
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    info!("VisionDeck rodando em http://127.0.0.1:{}", cli.port);
    axum::serve(listener, app).await?;
    Ok(())
}

async fn api_state(State(st): State<AppState>) -> Json<Value> {
    let cfg = st.config.read().clone();
    let folder_stack = st.folder_stack.read().clone();
    let previews = st.previews.read().clone();
    let peers = st.bridge.list_peers();
    let plugins = st.sd_sdk.list_plugins();
    let local_ip = detect_local_ip();

    Json(json!({
        "connected": st.device.is_connected(),
        "device_path": st.device.device_path(),
        "brightness": st.device.brightness_value(),
        "sd_sdk_port": sd_sdk::SD_SDK_PORT,
        "local_ip": local_ip,
        "folder_stack": folder_stack,
        "config": cfg,
        "previews": previews,
        "peers": peers,
        "plugins": plugins,
    }))
}

async fn api_icons() -> Json<Value> {
    let list: Vec<Value> = icons::ICON_NAMES
        .iter()
        .filter_map(|&name| {
            icons::icon_svg(name, "#E2E8F0").map(|svg| json!({ "name": name, "svg": svg }))
        })
        .collect();
    Json(json!({ "icons": list }))
}

async fn api_save_config(State(st): State<AppState>, Json(new_cfg): Json<AppConfig>) -> impl IntoResponse {
    let br = new_cfg.brightness;
    {
        let mut w = st.config.write();
        *w = new_cfg;
        if let Err(e) = w.save() {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() })));
        }
    }
    let _ = st.device.set_brightness(br);
    st.device.invalidate_cache();
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    (StatusCode::OK, Json(json!({ "ok": true })))
}

async fn api_update_key(
    State(st): State<AppState>,
    AxumPath(slot): AxumPath<u8>,
    Json(mut key): Json<KeyConfig>,
) -> impl IntoResponse {
    key.slot = slot;
    let active_folder = st.folder_stack.read().last().cloned();
    {
        let mut w = st.config.write();
        let target_page = if let Some(fid) = active_folder {
            w.active_profile_mut().and_then(|p| p.folders.get_mut(&fid))
        } else {
            w.active_page_mut()
        };
        if let Some(page) = target_page {
            if let Some(existing) = page.keys.iter_mut().find(|k| k.slot == slot) {
                *existing = key;
            } else {
                page.keys.push(key);
            }
        }
        let _ = w.save();
    }
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct SwapReq {
    from: u8,
    to: u8,
}

async fn api_swap_keys(State(st): State<AppState>, Json(req): Json<SwapReq>) -> Json<Value> {
    if req.from == req.to || req.from >= 18 || req.to >= 18 {
        return Json(json!({ "ok": true }));
    }
    let active_folder = st.folder_stack.read().last().cloned();
    {
        let mut w = st.config.write();
        let target_page = if let Some(fid) = active_folder {
            w.active_profile_mut().and_then(|p| p.folders.get_mut(&fid))
        } else {
            w.active_page_mut()
        };
        if let Some(page) = target_page {
            if let (Some(i), Some(j)) = (
                page.keys.iter().position(|k| k.slot == req.from),
                page.keys.iter().position(|k| k.slot == req.to),
            ) {
                page.keys.swap(i, j);
                page.keys[i].slot = req.from;
                page.keys[j].slot = req.to;
            }
        }
        let _ = w.save();
    }
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

async fn api_trigger_slot(State(st): State<AppState>, AxumPath(slot): AxumPath<u8>) -> Json<Value> {
    st.trigger_slot(slot).await;
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct BrightnessReq {
    brightness: u8,
}

async fn api_brightness(State(st): State<AppState>, Json(req): Json<BrightnessReq>) -> Json<Value> {
    let _ = st.device.set_brightness(req.brightness);
    {
        let mut w = st.config.write();
        w.brightness = req.brightness.clamp(0, 100);
        let _ = w.save();
    }
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct PageReq {
    page: usize,
}

async fn api_switch_page(State(st): State<AppState>, Json(req): Json<PageReq>) -> Json<Value> {
    st.folder_stack.write().clear();
    {
        let mut w = st.config.write();
        w.active_page = req.page;
        let _ = w.save();
    }
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct SwapReq {
    from: u8,
    to: u8,
}

async fn api_swap_keys(State(st): State<AppState>, Json(req): Json<SwapReq>) -> Json<Value> {
    if req.from == req.to || req.from >= 18 || req.to >= 18 {
        return Json(json!({ "ok": true }));
    }
    let active_folder = st.folder_stack.read().last().cloned();
    {
        let mut w = st.config.write();
        let target_page = if let Some(fid) = active_folder {
            w.active_profile_mut().and_then(|p| p.folders.get_mut(&fid))
        } else {
            w.active_page_mut()
        };
        if let Some(page) = target_page {
            if let (Some(i), Some(j)) = (
                page.keys.iter().position(|k| k.slot == req.from),
                page.keys.iter().position(|k| k.slot == req.to),
            ) {
                page.keys.swap(i, j);
                page.keys[i].slot = req.from;
                page.keys[j].slot = req.to;
            }
        }
        let _ = w.save();
    }
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct NameReq {
    name: String,
}

async fn api_add_page(State(st): State<AppState>, Json(req): Json<NameReq>) -> Json<Value> {
    st.folder_stack.write().clear();
    let new_idx = {
        let mut w = st.config.write();
        let side_copy: Vec<KeyConfig> = w
            .active_page_ref()
            .map(|p| p.keys.iter().filter(|k| k.slot >= 15).cloned().collect())
            .unwrap_or_default();
        let mut keys: Vec<KeyConfig> = (0..18).map(KeyConfig::empty).collect();
        for s in side_copy {
            let idx = s.slot as usize;
            if idx < keys.len() {
                keys[idx] = s;
            }
        }
        keys[10] = KeyConfig {
            slot: 10, label: "< PAG".into(), sublabel: "".into(),
            bg_color: "#181C2F".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            icon_name: Some("arrow-left".into()),
            action: ActionConfig::PrevPage,
            ..KeyConfig::empty(10)
        };
        keys[14] = KeyConfig {
            slot: 14, label: "PAG >".into(), sublabel: "".into(),
            bg_color: "#181C2F".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            icon_name: Some("arrow-right".into()),
            action: ActionConfig::NextPage,
            ..KeyConfig::empty(14)
        };
        let mut idx = 0;
        if let Some(prof) = w.active_profile_mut() {
            prof.pages.push(config::PageConfig {
                name: if req.name.trim().is_empty() {
                    format!("Página {}", prof.pages.len() + 1)
                } else {
                    req.name.trim().to_string()
                },
                keys,
            });
            idx = prof.pages.len() - 1;
        }
        w.active_page = idx;
        let _ = w.save();
        idx
    };
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true, "page": new_idx }))
}

async fn api_delete_page(State(st): State<AppState>, Json(req): Json<PageReq>) -> Json<Value> {
    st.folder_stack.write().clear();
    {
        let mut w = st.config.write();
        let new_len = if let Some(prof) = w.active_profile_mut() {
            if prof.pages.len() > 1 && req.page < prof.pages.len() {
                prof.pages.remove(req.page);
            }
            prof.pages.len()
        } else {
            1
        };
        if w.active_page >= new_len {
            w.active_page = new_len.saturating_sub(1);
        }
        let _ = w.save();
    }
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

async fn api_create_folder(State(st): State<AppState>, Json(req): Json<NameReq>) -> Json<Value> {
    let folder_id = format!("folder-{}", &uuid::Uuid::new_v4().to_string()[..6]);
    {
        let mut w = st.config.write();
        let side_copy: Vec<KeyConfig> = w
            .active_page_ref()
            .map(|p| p.keys.iter().filter(|k| k.slot >= 15).cloned().collect())
            .unwrap_or_default();
        let mut page = AppConfig::make_folder_page(if req.name.trim().is_empty() {
            "Nova Pasta"
        } else {
            req.name.trim()
        });
        for s in side_copy {
            let idx = s.slot as usize;
            if idx < page.keys.len() {
                page.keys[idx] = s;
            }
        }
        if let Some(prof) = w.active_profile_mut() {
            prof.folders.insert(folder_id.clone(), page);
        }
        let _ = w.save();
    }
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true, "folder_id": folder_id }))
}

#[derive(Deserialize)]
struct FolderNavReq {
    action: String, // "enter", "back", "root"
    folder_id: Option<String>,
}

async fn api_folder_nav(State(st): State<AppState>, Json(req): Json<FolderNavReq>) -> Json<Value> {
    match req.action.as_str() {
        "enter" => {
            if let Some(fid) = req.folder_id {
                st.folder_stack.write().push(fid);
            }
        }
        "back" => {
            st.folder_stack.write().pop();
        }
        _ => {
            st.folder_stack.write().clear();
        }
    }
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct SwapReq {
    from: u8,
    to: u8,
}

async fn api_swap_keys(State(st): State<AppState>, Json(req): Json<SwapReq>) -> Json<Value> {
    if req.from == req.to || req.from >= 18 || req.to >= 18 {
        return Json(json!({ "ok": true }));
    }
    let active_folder = st.folder_stack.read().last().cloned();
    {
        let mut w = st.config.write();
        let target_page = if let Some(fid) = active_folder {
            w.active_profile_mut().and_then(|p| p.folders.get_mut(&fid))
        } else {
            w.active_page_mut()
        };
        if let Some(page) = target_page {
            if let (Some(i), Some(j)) = (
                page.keys.iter().position(|k| k.slot == req.from),
                page.keys.iter().position(|k| k.slot == req.to),
            ) {
                page.keys.swap(i, j);
                page.keys[i].slot = req.from;
                page.keys[j].slot = req.to;
            }
        }
        let _ = w.save();
    }
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct SideScreenReq {
    mode: String, // "widgets" | "full_image"
    image_data_url: Option<String>,
    solid_color: Option<String>,
}

async fn api_set_side_screen(
    State(st): State<AppState>,
    Json(req): Json<SideScreenReq>,
) -> impl IntoResponse {
    {
        let mut w = st.config.write();
        w.side_screen_mode = req.mode.clone();
        let _ = w.save();
    }

    if req.mode == "tray" {
        let items = st.tray_items.read().clone();
        let snap = st.telemetry.snapshot();
        let dyn_img = render::render_full_side_tray(&items, snap.cpu_pct, snap.ram_pct);
        let dev = st.device.clone();
        let res = tokio::task::spawn_blocking(move || {
            dev.set_fullscreen_background(&dyn_img)?;
            let _ = dev.clear_slot(15);
            let _ = dev.clear_slot(16);
            let _ = dev.clear_slot(17);
            Ok::<(), anyhow::Error>(())
        })
        .await;
        if let Ok(Err(e)) = res {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() })));
        }
    } else if req.mode == "full_image" {
        // Compose an 854x480 clean dark canvas with the full-height right-hand strip seamlessly painted!
        let bg_col = render::parse_hex_color(req.solid_color.as_deref().unwrap_or("#090C14"), [9, 12, 20]);
        let mut full = image::RgbImage::from_pixel(854, 480, image::Rgb(bg_col));

        if let Some(url) = req.image_data_url {
            if let Some(side_img) = decode_data_url_image(&url, 164, 480) {
                let rgb = side_img
                    .resize_exact(164, 480, image::imageops::FilterType::Lanczos3)
                    .into_rgb8();
                for (x, y, px) in rgb.enumerate_pixels() {
                    if 690 + x < 854 && y < 480 {
                        full.put_pixel(690 + x, y, *px);
                    }
                }
            }
        }

        let dev = st.device.clone();
        let dyn_img = image::DynamicImage::ImageRgb8(full);
        let res = tokio::task::spawn_blocking(move || {
            dev.set_fullscreen_background(&dyn_img)?;
            // Clear slots 15, 16, 17 so the seamless 854x480 side display shines through with ZERO gaps!
            let _ = dev.clear_slot(15);
            let _ = dev.clear_slot(16);
            let _ = dev.clear_slot(17);
            Ok::<(), anyhow::Error>(())
        })
        .await;

        if let Ok(Err(e)) = res {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() })));
        }
    }

    st.device.invalidate_cache();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    (StatusCode::OK, Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct TrayNotifyReq {
    source: String,
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default = "default_tray_color")]
    color: String,
}

fn default_tray_color() -> String {
    "#06B6D4".into()
}

async fn api_tray_notify(
    State(st): State<AppState>,
    Json(req): Json<TrayNotifyReq>,
) -> impl IntoResponse {
    let item = render::TrayNotification {
        source: req.source,
        title: req.title,
        body: req.body,
        time: chrono::Local::now().format("%H:%M").to_string(),
        color: req.color,
    };
    let items = {
        let mut w = st.tray_items.write();
        w.insert(0, item);
        w.truncate(8);
        w.clone()
    };
    {
        let mut cfg = st.config.write();
        cfg.side_screen_mode = "tray".into();
        let _ = cfg.save();
    }
    let snap = st.telemetry.snapshot();
    let dyn_img = render::render_full_side_tray(&items, snap.cpu_pct, snap.ram_pct);
    let dev = st.device.clone();
    let _ = tokio::task::spawn_blocking(move || {
        let _ = dev.set_fullscreen_background(&dyn_img);
        let _ = dev.clear_slot(15);
        let _ = dev.clear_slot(16);
        let _ = dev.clear_slot(17);
    })
    .await;
    st.device.invalidate_cache();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct ProfileReq {
    profile: String,
}

async fn api_switch_profile(State(st): State<AppState>, Json(req): Json<ProfileReq>) -> Json<Value> {
    st.folder_stack.write().clear();
    {
        let mut w = st.config.write();
        w.active_profile = req.profile;
        w.active_page = 0;
        let _ = w.save();
    }
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct SwapReq {
    from: u8,
    to: u8,
}

async fn api_swap_keys(State(st): State<AppState>, Json(req): Json<SwapReq>) -> Json<Value> {
    if req.from == req.to || req.from >= 18 || req.to >= 18 {
        return Json(json!({ "ok": true }));
    }
    let active_folder = st.folder_stack.read().last().cloned();
    {
        let mut w = st.config.write();
        let target_page = if let Some(fid) = active_folder {
            w.active_profile_mut().and_then(|p| p.folders.get_mut(&fid))
        } else {
            w.active_page_mut()
        };
        if let Some(page) = target_page {
            if let (Some(i), Some(j)) = (
                page.keys.iter().position(|k| k.slot == req.from),
                page.keys.iter().position(|k| k.slot == req.to),
            ) {
                page.keys.swap(i, j);
                page.keys[i].slot = req.from;
                page.keys[j].slot = req.to;
            }
        }
        let _ = w.save();
    }
    st.notify_streamdeck_appear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct AddProfileReq {
    name: String,
    match_window: Option<String>,
}

async fn api_add_profile(State(st): State<AppState>, Json(req): Json<AddProfileReq>) -> Json<Value> {
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Json(json!({ "error": "Nome inválido" }));
    }
    st.folder_stack.write().clear();
    {
        let mut w = st.config.write();
        let side_copy: Vec<KeyConfig> = w
            .active_page_ref()
            .map(|p| p.keys.iter().filter(|k| k.slot >= 15).cloned().collect())
            .unwrap_or_default();
        let mut keys: Vec<KeyConfig> = (0..18).map(KeyConfig::empty).collect();
        for s in side_copy {
            let idx = s.slot as usize;
            if idx < keys.len() {
                keys[idx] = s;
            }
        }
        w.profiles.push(config::ProfileConfig {
            name: name.clone(),
            match_window: req.match_window.filter(|s| !s.trim().is_empty()),
            pages: vec![config::PageConfig {
                name: "Principal".into(),
                keys,
            }],
            folders: HashMap::new(),
        });
        w.active_profile = name;
        w.active_page = 0;
        let _ = w.save();
    }
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct AutoSwitchReq {
    enabled: bool,
}

async fn api_toggle_auto_switch(
    State(st): State<AppState>,
    Json(req): Json<AutoSwitchReq>,
) -> Json<Value> {
    {
        let mut w = st.config.write();
        w.auto_switch_window = req.enabled;
        let _ = w.save();
    }
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

async fn api_store_catalog() -> impl IntoResponse {
    match store::fetch_catalogue().await {
        Ok(items) => (StatusCode::OK, Json(json!({ "ok": true, "plugins": items }))),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e.to_string() }))),
    }
}

#[derive(Deserialize)]
struct StoreInstallReq {
    repository: String,
}

async fn api_store_install(
    State(st): State<AppState>,
    Json(req): Json<StoreInstallReq>,
) -> impl IntoResponse {
    match store::download_plugin_from_repo(&req.repository).await {
        Ok(bytes) => match st.sd_sdk.install_plugin_zip(&bytes) {
            Ok(plugin) => {
                let _ = st.sd_sdk.launch_plugin(&plugin.uuid).await;
                st.notify_ui(json!({ "type": "state_changed" }));
                (StatusCode::OK, Json(json!({ "ok": true, "plugin": plugin })))
            }
            Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))),
        },
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": e.to_string() }))),
    }
}

#[derive(Deserialize)]
struct CanvasReq {
    preset: String,
    image_data_url: Option<String>,
}

async fn api_set_canvas(State(st): State<AppState>, Json(req): Json<CanvasReq>) -> Json<Value> {
    {
        let mut w = st.config.write();
        w.canvas_preset = req.preset;
        if let Some(img) = req.image_data_url {
            w.canvas_image_b64 = Some(img);
        }
        let _ = w.save();
    }
    st.device.invalidate_cache();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct BackgroundReq {
    image_data_url: Option<String>,
    solid_color: Option<String>,
}

async fn api_set_background(State(st): State<AppState>, Json(req): Json<BackgroundReq>) -> impl IntoResponse {
    let img = if let Some(url) = req.image_data_url {
        match decode_data_url_image(&url, 854, 480) {
            Some(i) => i,
            None => return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Imagem inválida" }))),
        }
    } else {
        let col = render::parse_hex_color(req.solid_color.as_deref().unwrap_or("#090C14"), [9, 12, 20]);
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(854, 480, image::Rgb(col)))
    };

    let dev = st.device.clone();
    let res = tokio::task::spawn_blocking(move || dev.set_fullscreen_background(&img)).await;
    match res {
        Ok(Ok(())) => {
            st.kick_render();
            (StatusCode::OK, Json(json!({ "ok": true })))
        }
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
    }
}

async fn api_install_plugin(State(st): State<AppState>, mut multipart: Multipart) -> impl IntoResponse {
    while let Ok(Some(field)) = multipart.next_field().await {
        if let Ok(bytes) = field.bytes().await {
            if !bytes.is_empty() {
                match st.sd_sdk.install_plugin_zip(&bytes) {
                    Ok(plugin) => {
                        let _ = st.sd_sdk.launch_plugin(&plugin.uuid).await;
                        st.notify_ui(json!({ "type": "state_changed" }));
                        return (StatusCode::OK, Json(json!({ "ok": true, "plugin": plugin })));
                    }
                    Err(e) => {
                        return (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() })));
                    }
                }
            }
        }
    }
    (StatusCode::BAD_REQUEST, Json(json!({ "error": "Nenhum arquivo enviado" })))
}

async fn api_launch_plugin(
    State(st): State<AppState>,
    AxumPath(uuid): AxumPath<String>,
) -> impl IntoResponse {
    match st.sd_sdk.launch_plugin(&uuid).await {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true }))),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
    }
}

async fn ws_ui_handler(ws: WebSocketUpgrade, State(st): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ui_socket(socket, st))
}

async fn handle_ui_socket(socket: WebSocket, st: AppState) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = st.ui_tx.subscribe();

    let send_task = tokio::spawn(async move {
        while let Ok(msg) = rx.recv().await {
            if sink.send(AxumWsMsg::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(_)) = stream.next().await {}
    send_task.abort();
}

async fn ws_bridge_handler(
    ws: WebSocketUpgrade,
    Query(params): Query<HashMap<String, String>>,
    State(st): State<AppState>,
) -> impl IntoResponse {
    let token = params.get("token").cloned().unwrap_or_default();
    let expected = st.config.read().bridge_token.clone();
    if !expected.is_empty() && token != expected {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let name = params
        .get("name")
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "PC-Remoto".into());

    ws.on_upgrade(move |socket| handle_bridge_socket(socket, st, name))
}

async fn handle_bridge_socket(socket: WebSocket, st: AppState, peer_name: String) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();

    st.bridge.register_peer(peer_name.clone(), tx);
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));

    let writer = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sink.send(AxumWsMsg::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(AxumWsMsg::Text(txt))) = stream.next().await {
        if let Ok(msg) = serde_json::from_str::<BridgeMessage>(&txt) {
            match msg {
                BridgeMessage::Telemetry {
                    os,
                    cpu_pct,
                    ram_pct,
                    temp_c,
                    ..
                } => {
                    st.bridge.update_telemetry(&peer_name, os, cpu_pct, ram_pct, temp_c);
                    st.notify_ui(json!({ "type": "peers_updated", "peers": st.bridge.list_peers() }));
                }
                BridgeMessage::ActionResult { ok, output } => {
                    if !output.is_empty() {
                        st.notify_ui(json!({
                            "type": "toast",
                            "message": format!("[{peer_name}] {}: {output}", if ok { "OK" } else { "ERRO" })
                        }));
                    }
                }
                _ => {}
            }
        }
    }

    st.bridge.remove_peer(&peer_name);
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    writer.abort();
}

fn detect_local_ip() -> String {
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".into()
}
