use chrono::Local;
use parking_lot::RwLock;
use std::process::Command;
use std::sync::Arc;
use sysinfo::System;

use crate::bridge::MultiPcBridge;
use crate::config::WidgetConfig;
use crate::render::TileOverlay;

#[derive(Debug, Clone, Default)]
pub struct LocalTelemetry {
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub temp_c: Option<f32>,
    pub volume_pct: Option<u8>,
    pub muted: bool,
    pub media_title: Option<String>,
    pub docker_running: Option<usize>,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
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

    pub fn start_loop(&self) {
        let data = self.data.clone();
        tokio::spawn(async move {
            let mut sys = System::new_all();
            let mut tick = 0u64;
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

                // Slower polls every 4s for docker/media
                let (docker_running, media_title) = if tick % 2 == 0 {
                    (read_docker_count(), read_media_title())
                } else {
                    let cur = data.read();
                    (cur.docker_running, cur.media_title.clone())
                };

                {
                    let mut w = data.write();
                    w.cpu_pct = cpu_pct;
                    w.ram_pct = ram_pct;
                    w.ram_used_gb = ram_used_gb;
                    w.ram_total_gb = ram_total_gb;
                    w.temp_c = temp_c;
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
