use chrono::Local;
use parking_lot::RwLock;
use std::process::Command;
use std::sync::Arc;
use sysinfo::{ProcessesToUpdate, System};

use crate::bridge::MultiPcBridge;
use crate::config::WidgetConfig;
use crate::render::TileOverlay;

/// A notable application detected among the running processes.
/// `icon` is a lucide icon name consumed by the web UI.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct RunningApp {
    pub id: String,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub pid: u32,
}

#[derive(Debug, Clone, Default)]
pub struct LocalTelemetry {
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub temp_c: Option<f32>,
    pub gpu_pct: Option<f32>,
    pub disk_pct: f32,
    pub disk_free_gb: f32,
    pub net_rx_mbps: f32,
    pub net_tx_mbps: f32,
    pub orca_running: bool,
    pub openbot_running: bool,
    pub volume_pct: Option<u8>,
    pub muted: bool,
    pub media_title: Option<String>,
    pub docker_running: Option<usize>,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
    pub running_apps: Vec<RunningApp>,
}

#[derive(Clone)]
pub struct TelemetryCollector {
    data: Arc<RwLock<LocalTelemetry>>,
}

impl TelemetryCollector {
    pub fn new() -> Self {
        Self {
            data: Arc::new(RwLock::new(LocalTelemetry::default())),
        }
    }

    pub fn snapshot(&self) -> LocalTelemetry {
        self.data.read().clone()
    }

    pub fn refresh_audio_now(&self) {
        let (volume_pct, muted) = read_pipewire_volume();
        let mut w = self.data.write();
        w.volume_pct = volume_pct;
        w.muted = muted;
    }

    /// Invokes `on_apps_change` whenever the set of
    /// detected running applications changes (used to redraw the side dock).
    pub fn start_loop_with<F>(&self, on_apps_change: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        let data = self.data.clone();
        tokio::spawn(async move {
            let mut sys = System::new_all();
            let mut tick = 0u64;
            let mut prev_net = read_net_bytes();
            loop {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                let cpu_pct = sys.global_cpu_usage();
                let total = sys.total_memory().max(1) as f32;
                let used = sys.used_memory() as f32;
                let ram_pct = (used / total) * 100.0;
                let ram_used_gb = used / (1024.0 * 1024.0 * 1024.0);
                let ram_total_gb = total / (1024.0 * 1024.0 * 1024.0);

                let temp_c = read_cpu_temp();
                let (volume_pct, muted) = read_pipewire_volume();

                let cur_net = read_net_bytes();
                let net_rx_mbps = (cur_net.0.saturating_sub(prev_net.0) as f32) / (2.0 * 1_048_576.0);
                let net_tx_mbps = (cur_net.1.saturating_sub(prev_net.1) as f32) / (2.0 * 1_048_576.0);
                prev_net = cur_net;

                // Slower polls every 4s for docker/media/gpu/disk/agents/running apps
                let (docker_running, media_title, gpu_pct, disk_pct, disk_free_gb, orca_running, openbot_running, running_apps) =
                    if tick % 2 == 0 {
                        let (dp, df) = read_root_disk();
                        sys.refresh_processes(ProcessesToUpdate::All, true);
                        (
                            read_docker_count(),
                            read_media_title(),
                            read_gpu_usage(),
                            dp,
                            df,
                            is_proc_running("orca"),
                            is_proc_running("openbot"),
                            detect_running_apps(&sys),
                        )
                    } else {
                        let cur = data.read();
                        (
                            cur.docker_running,
                            cur.media_title.clone(),
                            cur.gpu_pct,
                            cur.disk_pct,
                            cur.disk_free_gb,
                            cur.orca_running,
                            cur.openbot_running,
                            cur.running_apps.clone(),
                        )
                    };

                let apps_changed;
                {
                    let mut w = data.write();
                    apps_changed = w.running_apps != running_apps;
                    w.running_apps = running_apps;
                    w.cpu_pct = cpu_pct;
                    w.ram_pct = ram_pct;
                    w.ram_used_gb = ram_used_gb;
                    w.ram_total_gb = ram_total_gb;
                    w.temp_c = temp_c;
                    w.gpu_pct = gpu_pct;
                    w.disk_pct = disk_pct;
                    w.disk_free_gb = disk_free_gb;
                    w.net_rx_mbps = net_rx_mbps;
                    w.net_tx_mbps = net_tx_mbps;
                    w.orca_running = orca_running;
                    w.openbot_running = openbot_running;
                    w.volume_pct = volume_pct;
                    w.muted = muted;
                    w.docker_running = docker_running;
                    w.media_title = media_title;
                    w.cpu_history.push(cpu_pct);
                    if w.cpu_history.len() > 24 {
                        w.cpu_history.remove(0);
                    }
                    w.ram_history.push(ram_pct);
                    if w.ram_history.len() > 24 {
                        w.ram_history.remove(0);
                    }
                }
                if apps_changed {
                    on_apps_change();
                }

                tick += 1;
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
        });
    }

    pub fn build_overlay(&self, widget: &WidgetConfig, bridge: &MultiPcBridge) -> Option<TileOverlay> {
        let snap = self.snapshot();
        match widget {
            WidgetConfig::None => None,
            WidgetConfig::Clock => {
                let now = Local::now();
                Some(TileOverlay {
                    value_text: Some(now.format("%H:%M").to_string()),
                    sub_text: Some(now.format("%d/%m %a").to_string().to_uppercase()),
                    ..Default::default()
                })
            }
            WidgetConfig::Cpu => {
                let pct = snap.cpu_pct;
                let color = if pct > 85.0 { [244, 63, 94] } else if pct > 60.0 { [245, 158, 11] } else { [16, 185, 129] };
                Some(TileOverlay {
                    value_text: Some(format!("{:.0}%", pct)),
                    sub_text: snap.temp_c.map(|t| format!("{:.0}C", t)),
                    progress: Some(pct / 100.0),
                    badge_color: Some(color),
                    ..Default::default()
                })
            }
            WidgetConfig::Ram => {
                let pct = snap.ram_pct;
                Some(TileOverlay {
                    value_text: Some(format!("{:.0}%", pct)),
                    sub_text: Some(format!("{:.1}G", snap.ram_used_gb)),
                    progress: Some(pct / 100.0),
                    ..Default::default()
                })
            }
            WidgetConfig::Temp => {
                let t = snap.temp_c.unwrap_or(0.0);
                let color = if t > 80.0 { [244, 63, 94] } else if t > 65.0 { [245, 158, 11] } else { [56, 189, 248] };
                Some(TileOverlay {
                    value_text: Some(if t > 0.0 { format!("{:.0}C", t) } else { "--".into() }),
                    sub_text: Some("CPU".into()),
                    progress: Some((t / 100.0).clamp(0.0, 1.0)),
                    badge_color: Some(color),
                    ..Default::default()
                })
            }
            WidgetConfig::Gpu => {
                let g = snap.gpu_pct.unwrap_or(0.0);
                let color = if g > 85.0 { [244, 63, 94] } else if g > 60.0 { [245, 158, 11] } else { [16, 185, 129] };
                Some(TileOverlay {
                    value_text: Some(if snap.gpu_pct.is_some() { format!("{:.0}%", g) } else { "--".into() }),
                    sub_text: Some("GPU".into()),
                    progress: Some((g / 100.0).clamp(0.0, 1.0)),
                    badge_color: Some(color),
                    ..Default::default()
                })
            }
            WidgetConfig::Disk => {
                let pct = snap.disk_pct;
                let color = if pct > 90.0 { [244, 63, 94] } else if pct > 75.0 { [245, 158, 11] } else { [56, 189, 248] };
                Some(TileOverlay {
                    value_text: Some(format!("{:.0}%", pct)),
                    sub_text: Some(format!("{:.0}G FREE", snap.disk_free_gb)),
                    progress: Some((pct / 100.0).clamp(0.0, 1.0)),
                    badge_color: Some(color),
                    ..Default::default()
                })
            }
            WidgetConfig::Network => {
                let total = snap.net_rx_mbps + snap.net_tx_mbps;
                Some(TileOverlay {
                    value_text: Some(format!("{:.1}", total)),
                    sub_text: Some("MB/S".into()),
                    progress: Some((total / 50.0).clamp(0.0, 1.0)),
                    badge_color: Some([6, 182, 212]),
                    ..Default::default()
                })
            }
            WidgetConfig::Timer => None,
            WidgetConfig::AgentStatus { agent } => {
                let a = agent.to_lowercase();
                let up = if a.contains("openbot") {
                    snap.openbot_running
                } else {
                    snap.orca_running
                };
                Some(TileOverlay {
                    value_text: Some(if up { "ON".into() } else { "IDLE".into() }),
                    sub_text: Some(if agent.is_empty() { "ORCA".into() } else { agent.to_uppercase() }),
                    badge_color: Some(if up { [16, 185, 129] } else { [100, 116, 139] }),
                    ..Default::default()
                })
            }
            WidgetConfig::AudioVolume => {
                let vol = snap.volume_pct.unwrap_or(0);
                let (val, col) = if snap.muted {
                    ("MUTE".to_string(), [244, 63, 94])
                } else {
                    (format!("{}%", vol), [56, 189, 248])
                };
                Some(TileOverlay {
                    value_text: Some(val),
                    sub_text: Some("AUDIO".into()),
                    progress: Some(if snap.muted { 0.0 } else { vol as f32 / 100.0 }),
                    badge_color: Some(col),
                    ..Default::default()
                })
            }
            WidgetConfig::MediaNowPlaying => {
                let title = snap.media_title.unwrap_or_else(|| "PLAY".into());
                let short: String = title.chars().take(8).collect();
                Some(TileOverlay {
                    value_text: Some(short),
                    sub_text: Some("MEDIA".into()),
                    ..Default::default()
                })
            }
            WidgetConfig::DockerStatus => {
                let n = snap.docker_running.unwrap_or(0);
                Some(TileOverlay {
                    value_text: Some(format!("{n} UP")),
                    sub_text: Some("DOCKER".into()),
                    badge_color: Some(if n > 0 { [14, 165, 233] } else { [100, 116, 139] }),
                    ..Default::default()
                })
            }
            WidgetConfig::MultiPcStatus => {
                let peers = bridge.list_peers();
                let count = peers.len();
                Some(TileOverlay {
                    value_text: Some(format!("{} PC", count + 1)),
                    sub_text: Some(if count > 0 { "ONLINE".into() } else { "LOCAL".into() }),
                    badge_color: Some(if count > 0 { [6, 182, 212] } else { [100, 116, 139] }),
                    ..Default::default()
                })
            }
            WidgetConfig::RemoteMetric { peer, metric } => {
                if let Some(p) = bridge.get_peer_telemetry(peer) {
                    let (val, prog) = match metric.as_str() {
                        "ram" => (format!("{:.0}%", p.ram_pct), Some(p.ram_pct / 100.0)),
                        "temp" => (
                            p.temp_c.map(|t| format!("{:.0}C", t)).unwrap_or_else(|| "--".into()),
                            p.temp_c.map(|t| t / 100.0),
                        ),
                        _ => (format!("{:.0}%", p.cpu_pct), Some(p.cpu_pct / 100.0)),
                    };
                    Some(TileOverlay {
                        value_text: Some(val),
                        sub_text: Some(metric.to_uppercase()),
                        progress: prog,
                        badge_color: Some([6, 182, 212]),
                        ..Default::default()
                    })
                } else {
                    Some(TileOverlay {
                        value_text: Some("OFF".into()),
                        sub_text: Some(peer.clone()),
                        badge_color: Some([100, 116, 139]),
                        ..Default::default()
                    })
                }
            }
            WidgetConfig::HttpMetric { unit, .. } => Some(TileOverlay {
                value_text: Some(format!("--{unit}")),
                sub_text: Some("HTTP".into()),
                ..Default::default()
            }),
        }
    }
}

/// Notable apps surfaced in the dock/UI: (id, display name, accent, lucide icon).
/// The order here is the display order.
const KNOWN_APPS: &[(&str, &str, &str, &str)] = &[
    ("spotify", "Spotify", "#1DB954", "music"),
    ("discord", "Discord", "#5865F2", "message-circle"),
    ("firefox", "Firefox", "#FF7139", "globe"),
    ("zen", "Zen", "#FF7139", "globe"),
    ("chrome", "Chrome", "#4285F4", "globe"),
    ("brave", "Brave", "#FB542B", "globe"),
    ("code", "VS Code", "#007ACC", "code"),
    ("cursor", "Cursor", "#38BDF8", "code"),
    ("steam", "Steam", "#66C0F4", "gamepad-2"),
    ("obs", "OBS", "#F43F5E", "video"),
    ("vlc", "VLC", "#FF8800", "video"),
    ("mpv", "mpv", "#A855F7", "video"),
    ("totem", "Videos", "#F59E0B", "video"),
    ("terminal", "Terminal", "#8B5CF6", "terminal"),
    ("telegram", "Telegram", "#2AABEE", "message-circle"),
    ("slack", "Slack", "#E01E5A", "message-circle"),
    ("gimp", "GIMP", "#9A8F7F", "image"),
    ("inkscape", "Inkscape", "#38BDF8", "pen-tool"),
    ("blender", "Blender", "#F5792A", "box"),
    ("orca", "Orca", "#F59E0B", "bot"),
    ("openbot", "OpenBot", "#EF4444", "bot"),
    ("t3code", "T3 Code", "#A78BFA", "bot"),
];

/// Maps a lowercased process name (Linux `comm`, max 15 chars) to a known app id.
fn app_id_for_process(name: &str) -> Option<&'static str> {
    if name == "spotify" {
        return Some("spotify");
    }
    if name.contains("discord") {
        return Some("discord");
    }
    if name.starts_with("firefox") {
        return Some("firefox");
    }
    if name == "zen-bin" || name.starts_with("zen-browser") {
        return Some("zen");
    }
    // Exact/prefix matches only: never pick up chrome_crashpad or other helpers.
    if name == "chrome" || name == "google-chrome" || name.starts_with("chromium") {
        return Some("chrome");
    }
    if name.starts_with("brave") {
        return Some("brave");
    }
    if name == "code" || name == "code-oss" || name == "codium" || name.starts_with("code-") {
        return Some("code");
    }
    if name.starts_with("cursor") {
        return Some("cursor");
    }
    if name.starts_with("steam") {
        return Some("steam");
    }
    if name == "obs" {
        return Some("obs");
    }
    if name.starts_with("vlc") {
        return Some("vlc");
    }
    if name == "mpv" {
        return Some("mpv");
    }
    if name == "totem" {
        return Some("totem");
    }
    const TERMINALS: &[&str] = &[
        "gnome-terminal", "kgx", "kitty", "alacritty", "foot", "ghostty",
        "wezterm", "konsole", "xfce4-terminal", "tilix",
    ];
    if TERMINALS.iter().any(|t| name.starts_with(t)) {
        return Some("terminal");
    }
    if name.starts_with("telegram") {
        return Some("telegram");
    }
    if name.starts_with("slack") {
        return Some("slack");
    }
    if name.starts_with("gimp") {
        return Some("gimp");
    }
    if name == "inkscape" {
        return Some("inkscape");
    }
    if name == "blender" {
        return Some("blender");
    }
    // "orca-" prefix only: plain "orca" is the GNOME screen reader, not the IDE.
    if name.starts_with("orca-") {
        return Some("orca");
    }
    if name.starts_with("openbot") {
        return Some("openbot");
    }
    if name.starts_with("t3code") || name.starts_with("t3-code") || name == "t3" {
        return Some("t3code");
    }
    None
}

/// Scans the (already refreshed) process table once and dedupes per app,
/// keeping the lowest pid as the representative (usually the main process).
fn detect_running_apps(sys: &System) -> Vec<RunningApp> {
    let mut best: std::collections::HashMap<&'static str, u32> = std::collections::HashMap::new();
    for (pid, proc_) in sys.processes() {
        let name = proc_.name().to_string_lossy().to_lowercase();
        if let Some(id) = app_id_for_process(&name) {
            let p = pid.as_u32();
            best.entry(id)
                .and_modify(|cur| {
                    if p < *cur {
                        *cur = p;
                    }
                })
                .or_insert(p);
        }
    }
    KNOWN_APPS
        .iter()
        .filter_map(|(id, name, color, icon)| {
            best.get(id).map(|pid| RunningApp {
                id: (*id).to_string(),
                name: (*name).to_string(),
                color: (*color).to_string(),
                icon: (*icon).to_string(),
                pid: *pid,
            })
        })
        .collect()
}

fn read_cpu_temp() -> Option<f32> {
    // Check hwmon (k10temp / coretemp) or thermal_zone
    if let Ok(entries) = std::fs::read_dir("/sys/class/hwmon") {
        for e in entries.flatten() {
            let p = e.path();
            let name = std::fs::read_to_string(p.join("name")).unwrap_or_default();
            if name.contains("k10temp") || name.contains("coretemp") || name.contains("zenpower") {
                if let Ok(raw) = std::fs::read_to_string(p.join("temp1_input")) {
                    if let Ok(mc) = raw.trim().parse::<f32>() {
                        return Some(mc / 1000.0);
                    }
                }
            }
        }
    }
    if let Ok(raw) = std::fs::read_to_string("/sys/class/thermal/thermal_zone0/temp") {
        if let Ok(mc) = raw.trim().parse::<f32>() {
            return Some(mc / 1000.0);
        }
    }
    None
}

fn read_pipewire_volume() -> (Option<u8>, bool) {
    let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
    else {
        return (None, false);
    };
    let s = String::from_utf8_lossy(&out.stdout);
    // Format: "Volume: 0.65" or "Volume: 0.65 [MUTED]"
    let muted = s.contains("MUTED");
    let vol = s
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse::<f32>().ok())
        .map(|f| (f * 100.0).round().clamp(0.0, 150.0) as u8);
    (vol, muted)
}

fn read_docker_count() -> Option<usize> {
    let out = Command::new("docker").args(["ps", "-q"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let count = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count();
    Some(count)
}

fn read_gpu_usage() -> Option<f32> {
    // 1. AMD / Intel sysfs
    for card in 0..4 {
        let p = format!("/sys/class/drm/card{card}/device/gpu_busy_percent");
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(v) = raw.trim().parse::<f32>() {
                return Some(v);
            }
        }
    }
    // 2. NVIDIA nvidia-smi
    if let Ok(out) = Command::new("nvidia-smi")
        .args(["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"])
        .output()
    {
        if out.status.success() {
            if let Ok(v) = String::from_utf8_lossy(&out.stdout).trim().parse::<f32>() {
                return Some(v);
            }
        }
    }
    None
}

fn read_root_disk() -> (f32, f32) {
    if let Ok(out) = Command::new("df").args(["-B1", "--output=pcent,avail", "/"]).output() {
        if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().nth(1) {
            let mut parts = line.split_whitespace();
            let pct = parts
                .next()
                .and_then(|s| s.trim_end_matches('%').parse::<f32>().ok())
                .unwrap_or(0.0);
            let avail_gb = parts
                .next()
                .and_then(|s| s.parse::<f64>().ok())
                .map(|b| (b / (1024.0 * 1024.0 * 1024.0)) as f32)
                .unwrap_or(0.0);
            return (pct, avail_gb);
        }
    }
    (0.0, 0.0)
}

fn read_net_bytes() -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    if let Ok(content) = std::fs::read_to_string("/proc/net/dev") {
        for line in content.lines().skip(2) {
            let Some((iface, rest)) = line.split_once(':') else { continue };
            if iface.trim() == "lo" {
                continue;
            }
            let cols: Vec<&str> = rest.split_whitespace().collect();
            if cols.len() >= 9 {
                rx = rx.saturating_add(cols[0].parse::<u64>().unwrap_or(0));
                tx = tx.saturating_add(cols[8].parse::<u64>().unwrap_or(0));
            }
        }
    }
    (rx, tx)
}

fn is_proc_running(name: &str) -> bool {
    Command::new("pgrep")
        .args(["-if", name])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn read_media_title() -> Option<String> {
    let out = Command::new("playerctl")
        .args(["metadata", "title"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}
