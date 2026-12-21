mod actions;
mod bridge;
mod config;
mod hid;
mod icons;
mod integrations;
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
    response::{Html, IntoResponse},
    routing::{delete, get, post},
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
use crate::integrations::IntegrationsCollector;
use crate::render::{decode_data_url_image, image_to_png_data_url, render_key_tile};
use crate::sd_sdk::StreamDeckSdkHost;
use crate::widgets::TelemetryCollector;

#[derive(Parser, Debug)]
#[command(name = "visiondeckd", about = "VisionDeck controller for Rise Mode Vision 01")]
struct Cli {
    /// Daemon HTTP/UI/Bridge port
    #[arg(long, default_value_t = 57111)]
    port: u16,

    /// Multi-PC remote agent mode (e.g. ws://192.168.1.10:57111/ws/bridge)
    #[arg(long)]
    agent: Option<String>,

    /// This PC's name in Multi-PC agent mode
    #[arg(long, default_value = "PC-2")]
    name: String,

    /// Pairing token for Multi-PC agent mode
    #[arg(long, default_value = "")]
    token: String,
}

#[derive(Clone)]
struct AppState {
    device: VisionDevice,
    config: Arc<RwLock<AppConfig>>,
    folder_stack: Arc<RwLock<Vec<String>>>,
    telemetry: TelemetryCollector,
    integrations: IntegrationsCollector,
    sd_sdk: StreamDeckSdkHost,
    bridge: MultiPcBridge,
    previews: Arc<RwLock<Vec<String>>>,
    ui_tx: broadcast::Sender<String>,
    render_kick: mpsc::UnboundedSender<()>,
    last_input: Arc<RwLock<Instant>>,
    force_render: Arc<AtomicBool>,
    tray_items: Arc<RwLock<Vec<render::TrayNotification>>>,
    last_tray_kick: Arc<RwLock<Instant>>,
    pressed_slots: Arc<RwLock<std::collections::HashSet<u8>>>,
    pending_transition: Arc<RwLock<Option<Option<u8>>>>,
    timers: Arc<RwLock<HashMap<u8, (Instant, u32)>>>,
}

impl AppState {
    fn notify_ui(&self, payload: Value) {
        let _ = self.ui_tx.send(payload.to_string());
    }

    fn kick_render(&self) {
        self.force_render.store(true, Ordering::Release);
        let _ = self.render_kick.send(());
    }

    fn kick_transition(&self, origin_slot: Option<u8>) {
        *self.pending_transition.write() = Some(origin_slot);
        self.kick_render();
    }

    /// Debounced redraw request for tray changes: coalesces notification storms
    /// into at most one kick per 300ms. Skipped kicks are still picked up by the
    /// render loop's 1s fallback pass, so nothing is lost.
    fn kick_tray_render(&self) {
        let mut last = self.last_tray_kick.write();
        if last.elapsed() >= Duration::from_millis(300) {
            *last = Instant::now();
            drop(last);
            self.kick_render();
        }
    }

    /// Shared insertion path for API pings and captured desktop notifications:
    /// dedupes an identical top item, caps the tray at 8 and switches the side
    /// screen to tray mode. Locks are taken one at a time (tray, then config)
    /// and never held across the render path, matching `render_frame`'s order.
    fn insert_tray_notification(&self, item: render::TrayNotification) -> Vec<render::TrayNotification> {
        let items = {
            let mut w = self.tray_items.write();
            let duplicate = w
                .first()
                .map(|top| top.source == item.source && top.title == item.title && top.body == item.body)
                .unwrap_or(false);
            if !duplicate {
                w.insert(0, item);
                w.truncate(8);
            }
            w.clone()
        };
        {
            let mut cfg = self.config.write();
            if cfg.side_screen_mode != "tray" {
                cfg.side_screen_mode = "tray".into();
                let _ = cfg.save();
            }
        }
        items
    }

    fn current_view_keys(&self, cfg: &AppConfig) -> Vec<KeyConfig> {
        let stack = self.folder_stack.read();
        let raw = if let Some(fid) = stack.last() {
            cfg.active_profile_ref()
                .and_then(|p| p.folders.get(fid))
                .map(|f| f.keys.clone())
        } else {
            cfg.active_page_ref().map(|p| p.keys.clone())
        }
        .unwrap_or_default();

        // Always guarantee all 18 slots exist so empty slots overwrite stale ghost buttons!
        let mut full: Vec<KeyConfig> = (0..18).map(KeyConfig::empty).collect();
        for k in raw {
            let idx = k.slot as usize;
            if idx < 18 {
                full[idx] = k;
            }
        }
        full
    }

    fn render_frame(&self) {
        let cfg = self.config.read().clone();
        let keys = self.current_view_keys(&cfg);
        let mut changed_any = false;
        let mut new_previews = self.previews.read().clone();
        let full_side = cfg.side_screen_mode == "full_image" || cfg.side_screen_mode == "tray";
        let pressed = self.pressed_slots.read().clone();
        let transition_req = self.pending_transition.write().take();

        let mut tiles_to_send: Vec<(u8, image::DynamicImage)> = Vec::with_capacity(18);

        for key in &keys {
            if key.slot >= 18 {
                continue;
            }
            if full_side && key.slot >= 15 {
                continue;
            }
            let mut overlay = self.telemetry.build_overlay(&key.widget, &self.bridge);

            // Interactive live countdown timer overlay
            if matches!(key.widget, config::WidgetConfig::Timer) || matches!(key.action, ActionConfig::Timer { .. }) {
                let default_secs = match key.action {
                    ActionConfig::Timer { seconds } => seconds,
                    _ => 300,
                };
                if let Some((start, total)) = self.timers.read().get(&key.slot).copied() {
                    let elapsed = start.elapsed().as_secs() as u32;
                    let rem = total.saturating_sub(elapsed);
                    let mins = rem / 60;
                    let secs = rem % 60;
                    let finished = rem == 0;
                    overlay = Some(render::TileOverlay {
                        value_text: Some(if finished { "DONE!".into() } else { format!("{mins:02}:{secs:02}") }),
                        sub_text: Some(if finished { "TAP TO RESET".into() } else { "TIMER".into() }),
                        progress: Some(if total > 0 { rem as f32 / total as f32 } else { 0.0 }),
                        badge_color: Some(if finished { [244, 63, 94] } else { [56, 189, 248] }),
                        ..Default::default()
                    });
                } else {
                    let mins = default_secs / 60;
                    let secs = default_secs % 60;
                    overlay = Some(render::TileOverlay {
                        value_text: Some(format!("{mins:02}:{secs:02}")),
                        sub_text: Some("START".into()),
                        badge_color: Some([148, 163, 184]),
                        ..Default::default()
                    });
                }
            }

            if let ActionConfig::StreamDeckPlugin {
                plugin_uuid,
                action_uuid,
                context,
                ..
            } = &key.action
            {
                let mut ov = overlay.unwrap_or_default();
                let pv = self.sd_sdk.get_context_visual(context);
                let state_idx = pv.as_ref().map(|v| v.state).unwrap_or(0);
                ov.plugin_image_data_url = pv
                    .as_ref()
                    .and_then(|v| v.image_data_url.clone())
                    .or_else(|| {
                        self.sd_sdk
                            .get_default_state_image_data_url(plugin_uuid, action_uuid, state_idx)
                    });
                ov.plugin_title = pv.and_then(|v| v.title);
                overlay = Some(ov);
            }

            let base_tile = render_key_tile(key, overlay.as_ref());
            let data_url = image_to_png_data_url(&base_tile);
            if new_previews[key.slot as usize] != data_url {
                new_previews[key.slot as usize] = data_url;
                changed_any = true;
            }

            let hw_tile = if cfg.press_glow && pressed.contains(&key.slot) {
                render::apply_press_effect(&base_tile, &key.accent_color)
            } else {
                base_tile
            };
            tiles_to_send.push((key.slot, hw_tile));
        }

        // Seamless live 85x406 right-hand Agent Tray with real-time CPU/RAM sparklines!
        let mut side_preview_url: Option<String> = None;
        let side_img = if cfg.side_screen_mode == "tray" {
            let tray_items = self.tray_items.read().clone();
            let snap = self.telemetry.snapshot();
            let integrations = self.integrations.snapshot();
            let img = render::render_side_tray(
                &cfg.side_config,
                &tray_items,
                snap.cpu_pct,
                snap.ram_pct,
                &integrations,
                &snap.running_apps,
            );
            side_preview_url = Some(image_to_png_data_url(&img));
            Some(img)
        } else {
            None
        };

        if let Some(origin_slot) = transition_req {
            let use_wave = cfg.transition_effect != "instant";
            let _ = self.device.transition_to_page(
                &tiles_to_send,
                side_img.as_ref(),
                origin_slot,
                use_wave,
                cfg.transition_ms,
            );
        } else {
            for (slot, tile) in &tiles_to_send {
                let _ = self.device.queue_slot_image(*slot, tile);
            }
            if let Some(img) = &side_img {
                let _ = self.device.set_side_screen_image(img);
            }
        }

        if changed_any || side_preview_url.is_some() {
            if changed_any {
                *self.previews.write() = new_previews.clone();
            }
            self.notify_ui(json!({
                "type": "previews",
                "previews": new_previews,
                "side_preview": side_preview_url,
            }));
        }
    }

    async fn trigger_slot_down(&self, slot: u8, real_hardware: bool) {
        *self.last_input.write() = Instant::now();
        self.notify_ui(json!({ "type": "key_press", "slot": slot }));

        let cfg = self.config.read().clone();
        let keys = self.current_view_keys(&cfg);
        let Some(key) = keys.get(slot as usize).cloned() else { return };

        if key.target != "local" && !key.target.is_empty() {
            let sent = self.bridge.send_action_to_peer(&key.target, &key.action);
            info!("Key action {slot} sent to peer '{}': ok={sent}", key.target);
            self.notify_ui(json!({
                "type": "toast",
                "message": if sent { format!("Sent to {}", key.target) } else { format!("Peer {} offline", key.target) }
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
                self.kick_transition(Some(slot));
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
                self.kick_transition(Some(slot));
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
                self.kick_transition(Some(slot));
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::OpenFolder { folder_id } => {
                self.folder_stack.write().push(folder_id.clone());
                self.notify_streamdeck_appear();
                self.kick_transition(Some(slot));
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::FolderBack => {
                self.folder_stack.write().pop();
                self.notify_streamdeck_appear();
                self.kick_transition(Some(slot));
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::SwitchProfile { profile } => {
                self.folder_stack.write().clear();
                {
                    let mut w = self.config.write();
                    w.active_profile = profile.clone();
                    w.active_page = 0;
                    let _ = w.save();
                }
                self.notify_streamdeck_appear();
                self.kick_transition(Some(slot));
                self.notify_ui(json!({ "type": "state_changed" }));
            }
            ActionConfig::Timer { seconds } => {
                let mut timers = self.timers.write();
                if timers.contains_key(&slot) {
                    timers.remove(&slot);
                } else {
                    timers.insert(slot, (Instant::now(), (*seconds).max(1)));
                }
                drop(timers);
                self.kick_render();
            }
            ActionConfig::AgentAction { op, agent } => {
                match op.as_str() {
                    "clear_tray" => {
                        self.tray_items.write().clear();
                        self.kick_render();
                        self.notify_ui(json!({ "type": "state_changed" }));
                    }
                    "open_orca" => {
                        let _ = tokio::process::Command::new("bash")
                            .arg("-lc")
                            .arg("orca || xdg-open http://127.0.0.1:57111")
                            .spawn();
                    }
                    _ => {
                        let src = if agent.is_empty() { "AGENT".to_string() } else { agent.to_uppercase() };
                        let item = render::TrayNotification {
                            source: src,
                            title: "Ping OK".into(),
                            body: "Via VisionDeck".into(),
                            time: chrono::Local::now().format("%H:%M").to_string(),
                            color: "#10B981".into(),
                        };
                        let mut w = self.tray_items.write();
                        w.insert(0, item);
                        w.truncate(8);
                        drop(w);
                        self.kick_render();
                        self.notify_ui(json!({ "type": "state_changed" }));
                    }
                }
            }
            ActionConfig::StreamDeckPlugin {
                plugin_uuid,
                action_uuid,
                context,
                settings,
            } => {
                if real_hardware {
                    self.sd_sdk
                        .send_key_down(plugin_uuid, action_uuid, context, slot, settings);
                } else {
                    self.sd_sdk
                        .send_key_event(plugin_uuid, action_uuid, context, slot, settings);
                }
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
                            warn!("Error in slot {slot} action: {e}");
                            st.notify_ui(json!({ "type": "toast", "message": format!("Error: {e}") }));
                        }
                    }
                    if is_audio {
                        st.telemetry.refresh_audio_now();
                        let _ = st.render_kick.send(());
                    }
                });
            }
        }
    }

    async fn trigger_slot(&self, slot: u8) {
        self.trigger_slot_down(slot, false).await;
    }

    async fn trigger_slot_up(&self, slot: u8) {
        let cfg = self.config.read().clone();
        let keys = self.current_view_keys(&cfg);
        if let Some(key) = keys.get(slot as usize) {
            if let ActionConfig::StreamDeckPlugin {
                plugin_uuid,
                action_uuid,
                context,
                settings,
            } = &key.action
            {
                self.sd_sdk
                    .send_key_up(plugin_uuid, action_uuid, context, slot, settings);
            }
        }
    }

    fn notify_streamdeck_appear(&self) {
        let cfg = self.config.read().clone();
        let mut active_ctxs = std::collections::HashSet::new();
        for k in self.current_view_keys(&cfg) {
            if let ActionConfig::StreamDeckPlugin {
                plugin_uuid,
                action_uuid,
                context,
                settings,
            } = &k.action
            {
                active_ctxs.insert(context.clone());
                self.sd_sdk
                    .notify_will_appear(plugin_uuid, action_uuid, context, k.slot, settings);
            }
        }
        self.sd_sdk.notify_will_disappear_missing(&active_ctxs);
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

    if let Some(agent_url) = cli.agent {
        return bridge::run_agent_mode(agent_url, cli.name, cli.token).await;
    }

    let cfg = AppConfig::load_or_default();
    let device = VisionDevice::new();
    let _ = device.set_brightness(cfg.brightness);
    device.start_background_loop();

    let telemetry = TelemetryCollector::new();

    let integrations = IntegrationsCollector::new();

    let sd_sdk = StreamDeckSdkHost::new();
    sd_sdk.load_persisted_settings();
    let installed = sd_sdk.scan_plugins();
    if let Err(e) = sd_sdk.start_ws_server().await {
        tracing::error!("Cannot start (another VisionDeck instance is likely running): {e:#}");
        std::process::exit(1);
    }

    // Auto-launch installed Stream Deck plugins on startup
    for pl in &installed {
        let _ = sd_sdk.launch_plugin(&pl.uuid).await;
    }

    let bridge = MultiPcBridge::new();
    let (ui_tx, _) = broadcast::channel(128);
    let (render_kick, mut render_rx) = mpsc::unbounded_channel::<()>();

    let (sd_vis_tx, mut sd_vis_rx) = mpsc::unbounded_channel::<String>();
    sd_sdk.set_visual_notifier(sd_vis_tx);

    let (sd_ui_tx, mut sd_ui_rx) = mpsc::unbounded_channel::<String>();
    sd_sdk.set_ui_event_notifier(sd_ui_tx);

    let state = AppState {
        device: device.clone(),
        config: Arc::new(RwLock::new(cfg)),
        folder_stack: Arc::new(RwLock::new(Vec::new())),
        telemetry,
        integrations,
        sd_sdk,
        bridge,
        previews: Arc::new(RwLock::new(vec![String::new(); 18])),
        ui_tx,
        render_kick: render_kick.clone(),
        last_input: Arc::new(RwLock::new(Instant::now() - Duration::from_secs(10))),
        force_render: Arc::new(AtomicBool::new(true)),
        // Starts empty: the dock must only show real active agents/tasks/notifications!
        tray_items: Arc::new(RwLock::new(Vec::new())),
        last_tray_kick: Arc::new(RwLock::new(Instant::now() - Duration::from_secs(1))),
        pressed_slots: Arc::new(RwLock::new(std::collections::HashSet::new())),
        pending_transition: Arc::new(RwLock::new(None)),
        timers: Arc::new(RwLock::new(HashMap::new())),
    };

    // Live Orca/OpenBot/T3 Code integration polling (2.5s, change-driven UI updates)
    {
        let st = state.clone();
        state.integrations.start_loop(move || {
            st.kick_render();
            st.notify_ui(json!({
                "type": "integrations_updated",
                "integrations": st.integrations.snapshot(),
            }));
        });
    }

    // System telemetry + real running-app detection; redraw when the app set changes.
    {
        let st = state.clone();
        state.telemetry.start_loop_with(move || {
            st.kick_render();
        });
    }

    // Real desktop notifications: read-only session D-Bus monitor (GNOME Shell
    // keeps owning org.freedesktop.Notifications). Captured items flow through
    // the same tray path as POST /api/tray/notify.
    {
        let st = state.clone();
        integrations::spawn_desktop_notification_monitor(move |n| {
            if !st.config.read().capture_desktop_notifications {
                return;
            }
            let app = n.app_name.trim();
            let source = if app.is_empty() { "DESKTOP".to_string() } else { app.to_string() };
            let title = if n.summary.trim().is_empty() {
                "Notification".to_string()
            } else {
                n.summary.trim().to_string()
            };
            // Collapse multi-line bodies into a single readable line.
            let body = n.body.split_whitespace().collect::<Vec<_>>().join(" ");
            let item = render::TrayNotification {
                source: source.clone(),
                title,
                body,
                time: chrono::Local::now().format("%H:%M").to_string(),
                color: desktop_notification_color(&source).to_string(),
            };
            st.insert_tray_notification(item);
            st.kick_tray_render();
            st.notify_ui(json!({ "type": "state_changed" }));
        });
    }

    {
        let kick = render_kick.clone();
        tokio::spawn(async move {
            while sd_vis_rx.recv().await.is_some() {
                // OSD1 v1 DMA handles ~20 FPS effortlessly with zero impact on key scanning!
                tokio::time::sleep(Duration::from_millis(50)).await;
                while sd_vis_rx.try_recv().is_ok() {}
                let _ = kick.send(());
            }
        });
    }

    {
        let st = state.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            loop {
                tokio::select! {
                    msg = sd_ui_rx.recv() => {
                        match msg {
                            Some(msg) => { let _ = st.ui_tx.send(msg); }
                            None => break,
                        }
                    }
                    _ = tick.tick() => {
                        for req in st.sd_sdk.drain_profile_switch_requests() {
                            let profile = req.get("profile").and_then(Value::as_str).unwrap_or("");
                            if profile.is_empty()
                                || !st.config.read().profiles.iter().any(|p| p.name == profile)
                            {
                                continue;
                            }
                            st.folder_stack.write().clear();
                            {
                                let mut w = st.config.write();
                                w.active_profile = profile.to_string();
                                w.active_page = 0;
                                let _ = w.save();
                            }
                            st.notify_streamdeck_appear();
                            st.kick_transition(None);
                            st.notify_ui(json!({ "type": "state_changed" }));
                        }
                    }
                }
            }
        });
    }

    {
        let st = state.clone();
        let mut dev_rx = device.subscribe();
        tokio::spawn(async move {
            while let Ok(ev) = dev_rx.recv().await {
                match ev {
                    DeviceEvent::Connected { path } => {
                        info!("Hardware OSD1 ready at {path}, drawing active page...");
                        st.device.invalidate_cache();
                        st.notify_streamdeck_appear();
                        st.kick_render();
                        st.notify_ui(json!({ "type": "state_changed" }));
                    }
                    DeviceEvent::Disconnected => {
                        st.sd_sdk.notify_device_disconnected();
                        st.notify_ui(json!({ "type": "state_changed" }));
                    }
                    DeviceEvent::KeyDown { visual_slot } => {
                        info!("Physical key DOWN: slot {visual_slot}");
                        st.pressed_slots.write().insert(visual_slot);
                        st.notify_ui(json!({ "type": "key_down", "slot": visual_slot }));
                        st.kick_render();
                        st.trigger_slot_down(visual_slot, true).await;
                    }
                    DeviceEvent::KeyUp { visual_slot } => {
                        st.pressed_slots.write().remove(&visual_slot);
                        st.notify_ui(json!({ "type": "key_up", "slot": visual_slot }));
                        st.kick_render();
                        st.trigger_slot_up(visual_slot).await;
                    }
                }
            }
        });
    }

    // High-speed OSD1 render loop (DMA runs in parallel with 1ms key scanning!)
    {
        let st = state.clone();
        tokio::spawn(async move {
            loop {
                let _ = st.force_render.swap(false, Ordering::AcqRel);
                let st_blocking = st.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    st_blocking.render_frame();
                })
                .await;

                tokio::select! {
                    _ = render_rx.recv() => {
                        while render_rx.try_recv().is_ok() {}
                    }
                    _ = tokio::time::sleep(Duration::from_millis(1000)) => {}
                }
            }
        });
    }

    // Active-window auto-profile switcher (GNOME Wayland D-Bus / X11 fallback)
    {
        let st = state.clone();
        tokio::spawn(async move {
            let mut last_win = String::new();
            loop {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                if !st.config.read().auto_switch_window {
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
                            info!("Auto-switching profile to '{pname}' (window: {w})");
                            st.folder_stack.write().clear();
                            st.device.invalidate_cache();
                            st.notify_streamdeck_appear();
                            st.kick_render();
                            st.notify_ui(json!({ "type": "state_changed" }));
                        }
                    }
                }
            }
        });
    }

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
        .route("/api/animations", post(api_animations))
        .route("/api/device/bootloader", post(api_enter_bootloader))
        .route("/api/device/bench", post(api_device_bench))
        .route("/api/backup/export", get(api_backup_export))
        .route("/api/backup/import", post(api_backup_import))
        .route("/api/page", post(api_switch_page))
        .route("/api/pages/add", post(api_add_page))
        .route("/api/pages/delete", post(api_delete_page))
        .route("/api/folders/create", post(api_create_folder))
        .route("/api/folders/nav", post(api_folder_nav))
        .route("/api/profile", post(api_switch_profile))
        .route("/api/profiles/add", post(api_add_profile))
        .route("/api/profiles/auto_switch", post(api_toggle_auto_switch))
        .route("/api/background", post(api_set_background))
        .route("/api/side_screen", post(api_set_side_screen))
        .route("/api/side_config", post(api_set_side_config))
        .route("/api/tray/notify", post(api_tray_notify))
        .route("/api/tray/clear", post(api_tray_clear))
        .route("/api/plugins/install", post(api_install_plugin))
        .route("/api/plugins/{uuid}/launch", post(api_launch_plugin))
        .route("/api/plugins/{uuid}", delete(api_uninstall_plugin))
        .route("/api/store/catalog", get(api_store_catalog))
        .route("/api/store/install", post(api_store_install))
        .route("/pi/{plugin_uuid}/{action_uuid}/{context}", get(serve_property_inspector))
        .route("/ws/ui", get(ws_ui_handler))
        .route("/ws/bridge", get(ws_bridge_handler))
        .nest_service("/plugins", ServeDir::new(plugins_dir))
        .fallback_service(ServeDir::new(ui_dist))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let bind_addr = format!("0.0.0.0:{}", cli.port);
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    info!("VisionDeck running at http://127.0.0.1:{}", cli.port);
    axum::serve(listener, app).await?;
    Ok(())
}

/// Serves a Stream Deck plugin's Property Inspector HTML with injected Elgato SDK socket bootstrap!
async fn serve_property_inspector(
    State(st): State<AppState>,
    AxumPath((plugin_uuid, action_uuid, context)): AxumPath<(String, String, String)>,
) -> impl IntoResponse {
    st.sd_sdk
        .register_context_mapping(&context, &plugin_uuid, &action_uuid);
    let Some(pi_path) = st.sd_sdk.get_property_inspector_path(&plugin_uuid, &action_uuid) else {
        return (
            StatusCode::NOT_FOUND,
            Html("<body style='background:#0d101b;color:#94a3b8;font-family:sans-serif;padding:12px;font-size:12px'>This plugin has no Property Inspector HTML.</body>".to_string()),
        );
    };

    let Ok(html) = std::fs::read_to_string(&pi_path) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html("<body>Error reading Property Inspector</body>".to_string()),
        );
    };

    // Base href so relative CSS/JS assets inside .sdPlugin/ load seamlessly from /plugins/!
    let rel_parent = pi_path
        .parent()
        .and_then(|p| p.strip_prefix(StreamDeckSdkHost::plugins_dir()).ok())
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let base_tag = format!(r#"<base href="/plugins/{rel_parent}/">"#);

    let info = st.sd_sdk.build_info_json(&plugin_uuid);
    let settings = st
        .sd_sdk
        .get_context_visual(&context)
        .map(|v| v.settings)
        .unwrap_or_else(|| json!({}));
    let action_info = json!({
        "action": action_uuid,
        "context": context,
        "device": "vision01-355499441494",
        "payload": {
            "settings": settings,
            "coordinates": { "column": 0, "row": 0 }
        }
    });

    let bootstrap = format!(
        r#"<script>
window.addEventListener('load', function() {{
  if (typeof window.connectElgatoStreamDeckSocket === 'function') {{
    window.connectElgatoStreamDeckSocket(
      "{port}",
      {ctx},
      "registerPropertyInspector",
      {info},
      {action_info}
    );
  }}
}});
</script>"#,
        port = sd_sdk::SD_SDK_PORT,
        ctx = serde_json::to_string(&context).unwrap_or_else(|_| "\"\"".into()),
        info = serde_json::to_string(&info.to_string()).unwrap_or_else(|_| "\"{}\"".into()),
        action_info = serde_json::to_string(&action_info.to_string()).unwrap_or_else(|_| "\"{}\"".into()),
    );

    // Insert <base> right after opening <head...> tag (handles <head lang="en">, etc.)
    let injected = if let Some(head_pos) = html.to_lowercase().find("<head") {
        if let Some(close_rel) = html[head_pos..].find('>') {
            let insert_at = head_pos + close_rel + 1;
            format!("{}\n{base_tag}{}{bootstrap}", &html[..insert_at], &html[insert_at..])
        } else {
            format!("{base_tag}\n{html}\n{bootstrap}")
        }
    } else {
        format!("{base_tag}\n{html}\n{bootstrap}")
    };

    (StatusCode::OK, Html(injected))
}

async fn api_state(State(st): State<AppState>) -> Json<Value> {
    let cfg = st.config.read().clone();
    let folder_stack = st.folder_stack.read().clone();
    let previews = st.previews.read().clone();
    let peers = st.bridge.list_peers();
    let plugins = st.sd_sdk.list_plugins();
    let tray_items = st.tray_items.read().clone();
    let snap = st.telemetry.snapshot();
    let integrations = st.integrations.snapshot();
    let tray_img = render::render_side_tray(
        &cfg.side_config,
        &tray_items,
        snap.cpu_pct,
        snap.ram_pct,
        &integrations,
        &snap.running_apps,
    );
    let side_preview = image_to_png_data_url(&tray_img);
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
        "side_preview": side_preview,
        "peers": peers,
        "plugins": plugins,
        "tray_items": tray_items,
        "integrations": integrations,
        "running_apps": snap.running_apps,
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
    st.kick_transition(None);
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
    st.kick_transition(None);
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
            slot: 10, label: "< PAGE".into(), sublabel: "".into(),
            bg_color: "#181C2F".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            icon_name: Some("arrow-left".into()),
            action: ActionConfig::PrevPage,
            ..KeyConfig::empty(10)
        };
        keys[14] = KeyConfig {
            slot: 14, label: "PAGE >".into(), sublabel: "".into(),
            bg_color: "#181C2F".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            icon_name: Some("arrow-right".into()),
            action: ActionConfig::NextPage,
            ..KeyConfig::empty(14)
        };
        let mut idx = 0;
        if let Some(prof) = w.active_profile_mut() {
            prof.pages.push(config::PageConfig {
                name: if req.name.trim().is_empty() {
                    format!("Page {}", prof.pages.len() + 1)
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
    st.device.invalidate_cache();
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
    st.device.invalidate_cache();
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
            "New Folder"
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
    action: String,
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
    st.kick_transition(None);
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
    st.kick_transition(None);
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
        return Json(json!({ "error": "Invalid name" }));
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
                name: "Main".into(),
                keys,
            }],
            folders: HashMap::new(),
        });
        w.active_profile = name;
        w.active_page = 0;
        let _ = w.save();
    }
    st.device.invalidate_cache();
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

#[derive(Deserialize)]
struct BackgroundReq {
    image_data_url: Option<String>,
    solid_color: Option<String>,
}

async fn api_set_background(State(st): State<AppState>, Json(req): Json<BackgroundReq>) -> impl IntoResponse {
    let img = if let Some(url) = req.image_data_url {
        match decode_data_url_image(&url, 854, 480) {
            Some(i) => i,
            None => return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Invalid image" }))),
        }
    } else {
        let col = render::parse_hex_color(req.solid_color.as_deref().unwrap_or("#090C14"), [9, 12, 20]);
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(854, 480, image::Rgb(col)))
    };

    let dev = st.device.clone();
    let res = tokio::task::spawn_blocking(move || dev.set_fullscreen_background(&img)).await;
    match res {
        Ok(Ok(())) => {
            st.device.invalidate_cache();
            st.kick_render();
            (StatusCode::OK, Json(json!({ "ok": true })))
        }
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
    }
}

#[derive(Deserialize)]
struct SideScreenReq {
    mode: String, // "widgets" | "tray" | "full_image"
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
        let side_cfg = st.config.read().side_config.clone();
        let snap = st.telemetry.snapshot();
        let integrations = st.integrations.snapshot();
        let dyn_img = render::render_side_tray(
            &side_cfg,
            &items,
            snap.cpu_pct,
            snap.ram_pct,
            &integrations,
            &snap.running_apps,
        );
        let dev = st.device.clone();
        let res = tokio::task::spawn_blocking(move || dev.set_side_screen_image(&dyn_img)).await;
        if let Ok(Err(e)) = res {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() })));
        }
    } else if req.mode == "full_image" {
        let side_img = if let Some(url) = req.image_data_url {
            decode_data_url_image(&url, hid::SIDE_PHYS_W, hid::SIDE_PHYS_H).unwrap_or_else(|| {
                let bg_col = render::parse_hex_color(req.solid_color.as_deref().unwrap_or("#090C14"), [9, 12, 20]);
                image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                    hid::SIDE_PHYS_W,
                    hid::SIDE_PHYS_H,
                    image::Rgb(bg_col),
                ))
            })
        } else {
            let bg_col = render::parse_hex_color(req.solid_color.as_deref().unwrap_or("#090C14"), [9, 12, 20]);
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                hid::SIDE_PHYS_W,
                hid::SIDE_PHYS_H,
                image::Rgb(bg_col),
            ))
        };
        let dev = st.device.clone();
        let res = tokio::task::spawn_blocking(move || dev.set_side_screen_image(&side_img)).await;
        if let Ok(Err(e)) = res {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() })));
        }
    } else {
        // Switching back to 3 widgets: clear side window to pure black
        let clean = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            hid::SIDE_PHYS_W,
            hid::SIDE_PHYS_H,
            image::Rgb([0, 0, 0]),
        ));
        let dev = st.device.clone();
        let _ = tokio::task::spawn_blocking(move || dev.set_side_screen_image(&clean)).await;
    }

    st.device.invalidate_cache();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    (StatusCode::OK, Json(json!({ "ok": true })))
}

async fn api_set_side_config(
    State(st): State<AppState>,
    Json(new_side): Json<config::SideScreenConfig>,
) -> impl IntoResponse {
    {
        let mut w = st.config.write();
        let mut normalized = new_side;
        normalized.normalize();
        w.side_config = normalized;
        if let Err(e) = w.save() {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() })));
        }
    }
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    (StatusCode::OK, Json(json!({ "ok": true })))
}

async fn api_tray_clear(State(st): State<AppState>) -> Json<Value> {
    st.tray_items.write().clear();
    st.kick_render();
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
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

/// Accent colors for well-known desktop notification sources (default: slate).
fn desktop_notification_color(app_name: &str) -> &'static str {
    let a = app_name.to_lowercase();
    if a.contains("spotify") {
        "#1DB954"
    } else if a.contains("discord") {
        "#5865F2"
    } else if a.contains("firefox") || a.contains("zen") {
        "#FF7139"
    } else if a.contains("chromium") || a.contains("chrome") {
        "#4285F4"
    } else if a.contains("brave") {
        "#FB542B"
    } else if a.contains("telegram") {
        "#2AABEE"
    } else if a.contains("slack") {
        "#E01E5A"
    } else if a.contains("steam") {
        "#66C0F4"
    } else {
        "#64748B"
    }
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
    let items = st.insert_tray_notification(item);
    let side_cfg = st.config.read().side_config.clone();
    let snap = st.telemetry.snapshot();
    let integrations = st.integrations.snapshot();
    let dyn_img = render::render_side_tray(
        &side_cfg,
        &items,
        snap.cpu_pct,
        snap.ram_pct,
        &integrations,
        &snap.running_apps,
    );
    let dev = st.device.clone();
    let _ = tokio::task::spawn_blocking(move || {
        let _ = dev.set_side_screen_image(&dyn_img);
    })
    .await;
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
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
    (StatusCode::BAD_REQUEST, Json(json!({ "error": "No file uploaded" })))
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

async fn api_uninstall_plugin(
    State(st): State<AppState>,
    AxumPath(uuid): AxumPath<String>,
) -> impl IntoResponse {
    match st.sd_sdk.uninstall_plugin(&uuid) {
        Ok(()) => {
            st.notify_ui(json!({ "type": "state_changed" }));
            (StatusCode::OK, Json(json!({ "ok": true })))
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
    }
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
    #[serde(default)]
    download_url: Option<String>,
}

async fn api_store_install(
    State(st): State<AppState>,
    Json(req): Json<StoreInstallReq>,
) -> impl IntoResponse {
    let download = match req.download_url.as_deref() {
        Some(url) => store::download_plugin_from_url(url).await,
        None => store::download_plugin_from_repo(&req.repository).await,
    };
    match download {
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
        .unwrap_or_else(|| "Remote PC".into());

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
                            "message": format!("[{peer_name}] {}: {output}", if ok { "OK" } else { "ERROR" })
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

#[derive(Deserialize)]
struct AnimationsReq {
    transition_effect: Option<String>,
    transition_ms: Option<u16>,
    press_glow: Option<bool>,
}

async fn api_animations(State(st): State<AppState>, Json(req): Json<AnimationsReq>) -> Json<Value> {
    {
        let mut w = st.config.write();
        if let Some(eff) = req.transition_effect {
            w.transition_effect = eff;
        }
        if let Some(ms) = req.transition_ms {
            w.transition_ms = ms.clamp(80, 900);
        }
        if let Some(pg) = req.press_glow {
            w.press_glow = pg;
        }
        let _ = w.save();
    }
    st.notify_ui(json!({ "type": "state_changed" }));
    Json(json!({ "ok": true }))
}

async fn api_enter_bootloader(State(st): State<AppState>) -> impl IntoResponse {
    let dev = st.device.clone();
    match tokio::task::spawn_blocking(move || dev.enter_bootloader()).await {
        Ok(Ok(())) => (StatusCode::OK, Json(json!({ "ok": true }))),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
    }
}

async fn api_device_bench(State(st): State<AppState>) -> impl IntoResponse {
    let dev = st.device.clone();
    match tokio::task::spawn_blocking(move || dev.benchmark_channel()).await {
        Ok(Ok((mb_s, key_fps))) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "mb_per_sec": (mb_s * 100.0).round() / 100.0,
                "key_fps": (key_fps * 10.0).round() / 10.0
            })),
        ),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))),
    }
}

async fn api_backup_export(State(st): State<AppState>) -> Json<Value> {
    let cfg = st.config.read().clone();
    Json(serde_json::to_value(cfg).unwrap_or_else(|_| json!({})))
}

async fn api_backup_import(State(st): State<AppState>, Json(cfg): Json<AppConfig>) -> impl IntoResponse {
    {
        let mut w = st.config.write();
        *w = cfg;
        let _ = w.save();
    }
    st.folder_stack.write().clear();
    st.notify_streamdeck_appear();
    st.kick_transition(None);
    st.notify_ui(json!({ "type": "state_changed" }));
    (StatusCode::OK, Json(json!({ "ok": true })))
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
