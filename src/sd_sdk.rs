use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tracing::{info, warn};

use crate::config::AppConfig;

pub const SD_SDK_PORT: u16 = 57112;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPlugin {
    pub uuid: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub dir: String,
    pub code_path: Option<String>,
    pub property_inspector: Option<String>,
    pub running: bool,
    pub actions: Vec<PluginActionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginActionInfo {
    pub uuid: String,
    pub name: String,
    pub tooltip: String,
    pub icon: Option<String>,
    pub property_inspector: Option<String>,
    #[serde(default)]
    pub state_images: Vec<String>,
    #[serde(default)]
    pub controllers: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginContextVisual {
    /// Base image (set without an explicit state, i.e. applies to every state).
    pub image_data_url: Option<String>,
    /// Base title (set without an explicit state, i.e. applies to every state).
    pub title: Option<String>,
    pub state: u32,
    pub settings: Value,
    /// Per-state image overrides from setImage with an explicit `state`.
    #[serde(default)]
    pub state_images: HashMap<u32, String>,
    /// Per-state title overrides from setTitle with an explicit `state`.
    #[serde(default)]
    pub state_titles: HashMap<u32, String>,
    /// Last `target` (hardware/software/both) requested via setImage.
    #[serde(default)]
    pub image_target: Option<String>,
    /// Last `target` (hardware/software/both) requested via setTitle.
    #[serde(default)]
    pub title_target: Option<String>,
    /// Title parameters requested via setTitle (font, color, alignment...).
    #[serde(default)]
    pub title_parameters: Value,
}

type WsSender = mpsc::UnboundedSender<String>;

/// Handle to a supervised plugin child process. The child itself lives inside
/// its supervisor task; this handle only carries the PID and a shutdown signal.
struct PluginProcHandle {
    #[allow(dead_code)]
    pid: u32,
    shutdown_tx: mpsc::UnboundedSender<()>,
}

struct SdkInner {
    plugins: HashMap<String, InstalledPlugin>,
    plugin_sockets: HashMap<String, WsSender>,
    pi_sockets: HashMap<String, WsSender>, // context -> PI socket
    context_visuals: HashMap<String, PluginContextVisual>,
    context_plugin: HashMap<String, (String, String)>, // context -> (plugin_uuid, action_uuid)
    active_appear: HashMap<String, (String, String, u8, Value)>, // context -> (plugin_uuid, action_uuid, slot, settings)
    global_settings: HashMap<String, Value>,
    plugin_procs: HashMap<String, PluginProcHandle>,
    plugin_generation: HashMap<String, u64>,
    last_launch: HashMap<String, std::time::Instant>,
    /// PI -> plugin messages queued while the plugin process is (re)starting.
    pending_pi_messages: HashMap<String, Vec<String>>,
    /// switchToProfile requests waiting to be applied by the UI layer.
    profile_switch_requests: Vec<Value>,
}

#[derive(Clone)]
pub struct StreamDeckSdkHost {
    inner: Arc<RwLock<SdkInner>>,
    on_visual_change: Arc<RwLock<Option<mpsc::UnboundedSender<String>>>>,
    /// Optional JSON event channel towards the UI (plugin alerts, exits, profile switches).
    on_ui_event: Arc<RwLock<Option<mpsc::UnboundedSender<String>>>>,
    /// Serializes plugin launches so concurrent requests never spawn duplicates.
    launch_gate: Arc<tokio::sync::Mutex<()>>,
}

impl StreamDeckSdkHost {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(SdkInner {
                plugins: HashMap::new(),
                plugin_sockets: HashMap::new(),
                pi_sockets: HashMap::new(),
                context_visuals: HashMap::new(),
                context_plugin: HashMap::new(),
                active_appear: HashMap::new(),
                global_settings: HashMap::new(),
                plugin_procs: HashMap::new(),
                plugin_generation: HashMap::new(),
                last_launch: HashMap::new(),
                pending_pi_messages: HashMap::new(),
                profile_switch_requests: Vec::new(),
            })),
            on_visual_change: Arc::new(RwLock::new(None)),
            on_ui_event: Arc::new(RwLock::new(None)),
            launch_gate: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    pub fn set_visual_notifier(&self, tx: mpsc::UnboundedSender<String>) {
        *self.on_visual_change.write() = Some(tx);
    }

    /// Optional UI event channel. When set, the SDK host emits JSON strings such as
    /// {"type":"plugin_show_alert","context":...}, {"type":"plugin_exited","uuid":...}
    /// and {"type":"plugin_switch_profile","request":...} for the daemon to forward to the UI.
    pub fn set_ui_event_notifier(&self, tx: mpsc::UnboundedSender<String>) {
        *self.on_ui_event.write() = Some(tx);
    }

    fn emit_ui_event(&self, payload: Value) {
        if let Some(tx) = self.on_ui_event.read().as_ref() {
            let _ = tx.send(payload.to_string());
        }
    }

    /// Resolves the plugin UUID a message belongs to: explicit registration first,
    /// then a known plugin UUID used as context (global-settings messages), then the
    /// context -> plugin mapping.
    fn plugin_uuid_for(&self, registered_plugin: Option<&String>, ctx: &str) -> Option<String> {
        if let Some(p) = registered_plugin {
            return Some(p.clone());
        }
        let inner = self.inner.read();
        if inner.plugins.contains_key(ctx) {
            return Some(ctx.to_string());
        }
        inner.context_plugin.get(ctx).map(|(p, _)| p.clone())
    }

    pub fn plugins_dir() -> PathBuf {
        AppConfig::data_dir().join("plugins")
    }

    pub fn scan_plugins(&self) -> Vec<InstalledPlugin> {
        let dir = Self::plugins_dir();
        let _ = std::fs::create_dir_all(&dir);

        let mut found = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() && p.extension().and_then(|e| e.to_str()) == Some("sdPlugin") {
                    if let Ok(plugin) = Self::parse_plugin_dir(&p) {
                        found.insert(plugin.uuid.clone(), plugin);
                    }
                }
            }
        }

        let mut inner = self.inner.write();
        for (uuid, p) in &mut found {
            p.running = inner.plugin_sockets.contains_key(uuid);
        }
        inner.plugins = found;
        inner.plugins.values().cloned().collect()
    }

    pub fn list_plugins(&self) -> Vec<InstalledPlugin> {
        let inner = self.inner.read();
        inner
            .plugins
            .values()
            .cloned()
            .map(|mut p| {
                p.running = inner.plugin_sockets.contains_key(&p.uuid);
                p
            })
            .collect()
    }

    pub fn uninstall_plugin(&self, plugin_uuid: &str) -> Result<()> {
        let (dir, proc_handle) = {
            let mut inner = self.inner.write();
            let handle = inner.plugin_procs.remove(plugin_uuid);
            inner.plugin_sockets.remove(plugin_uuid);
            // Bump the generation so a late supervisor cleanup cannot touch a future reinstall.
            *inner.plugin_generation.entry(plugin_uuid.to_string()).or_insert(0) += 1;
            inner.last_launch.remove(plugin_uuid);
            inner.pending_pi_messages.remove(plugin_uuid);
            inner.global_settings.remove(plugin_uuid);
            // Drop every context, visual, PI socket and appearance owned by this plugin.
            let ctxs: Vec<String> = inner
                .context_plugin
                .iter()
                .filter(|(_, (p, _))| p == plugin_uuid)
                .map(|(c, _)| c.clone())
                .collect();
            for c in ctxs {
                inner.context_plugin.remove(&c);
                inner.context_visuals.remove(&c);
                inner.active_appear.remove(&c);
                inner.pi_sockets.remove(&c);
            }
            let dir = inner.plugins.remove(plugin_uuid).map(|p| p.dir);
            (dir, handle)
        };
        // Ask the supervisor to terminate the child (SIGTERM, then SIGKILL after 3s).
        if let Some(h) = proc_handle {
            let _ = h.shutdown_tx.send(());
        }
        self.save_persisted_settings();
        if let Some(d) = dir {
            let _ = std::fs::remove_dir_all(d);
        }
        Ok(())
    }

    /// Resolves the Property Inspector HTML file path for a given plugin & action UUID
    pub fn get_property_inspector_path(&self, plugin_uuid: &str, action_uuid: &str) -> Option<PathBuf> {
        let inner = self.inner.read();
        let pl = inner.plugins.get(plugin_uuid)?;
        let rel = pl
            .actions
            .iter()
            .find(|a| a.uuid == action_uuid)
            .and_then(|a| a.property_inspector.clone())
            .or_else(|| pl.property_inspector.clone())?;
        let full = PathBuf::from(&pl.dir).join(rel);
        if full.exists() { Some(full) } else { None }
    }

    pub fn build_info_json(&self, plugin_uuid: &str) -> Value {
        let ver = self
            .inner
            .read()
            .plugins
            .get(plugin_uuid)
            .map(|p| p.version.clone())
            .unwrap_or_else(|| "1.0.0".into());
        json!({
            "application": {
                "font": "Noto Sans",
                "language": "pt",
                "platform": "linux",
                "platformVersion": "6.0",
                "version": "6.6.0.20583"
            },
            "plugin": {
                "uuid": plugin_uuid,
                "version": ver
            },
            "devicePixelRatio": 1,
            "colors": {
                "buttonMouseOverBackgroundColor": "#202020",
                "buttonPressedBackgroundColor": "#303030",
                "buttonPressedBorderColor": "#646464",
                "buttonPressedTextColor": "#969696",
                "disabledColor": "#F7821B59",
                "highlightColor": "#6366F1",
                "mouseDownColor": "#4F46E5"
            },
            "devices": [{
                "id": "vision01-355499441494",
                "name": "Rise Mode Vision 01",
                "size": { "columns": 5, "rows": 3 },
                "type": 0
            }]
        })
    }

    /// Settings live next to the installed plugins under ~/.local/share/visiondeck/.
    fn settings_store_path() -> PathBuf {
        AppConfig::data_dir().join("plugin_settings.json")
    }

    /// Pre-0.2 location, kept for migration so existing installs lose nothing.
    fn legacy_settings_store_path() -> PathBuf {
        AppConfig::config_dir().join("plugin_settings.json")
    }

    pub fn load_persisted_settings(&self) {
        let mut doc: Option<Value> = std::fs::read_to_string(Self::settings_store_path())
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok());
        let mut migrated = false;
        if doc.is_none() {
            doc = std::fs::read_to_string(Self::legacy_settings_store_path())
                .ok()
                .and_then(|raw| serde_json::from_str(&raw).ok());
            migrated = doc.is_some();
        }
        if let Some(v) = doc {
            {
                let mut inner = self.inner.write();
                if let Some(ctx_map) = v.get("contexts").and_then(|x| x.as_object()) {
                    for (k, val) in ctx_map {
                        if !val.is_null() {
                            inner.context_visuals.entry(k.clone()).or_default().settings = val.clone();
                        }
                    }
                }
                if let Some(glob_map) = v.get("global").and_then(|x| x.as_object()) {
                    for (k, val) in glob_map {
                        inner.global_settings.insert(k.clone(), val.clone());
                    }
                }
            }
            if migrated {
                self.save_persisted_settings();
                info!("[SD-SDK] Migrated plugin settings to {}", Self::settings_store_path().display());
            }
        }
    }

    pub fn save_persisted_settings(&self) {
        let inner = self.inner.read();
        let contexts: serde_json::Map<String, Value> = inner
            .context_visuals
            .iter()
            .filter(|(_, v)| !v.settings.is_null())
            .map(|(k, v)| (k.clone(), v.settings.clone()))
            .collect();
        let global: serde_json::Map<String, Value> = inner
            .global_settings
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        drop(inner);
        let doc = json!({ "contexts": contexts, "global": global });
        let _ = std::fs::create_dir_all(AppConfig::data_dir());
        // Atomic-ish write: never leave a truncated settings file behind on crash.
        let path = Self::settings_store_path();
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string_pretty(&doc).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    /// Loads the default state image (SVG or PNG) from the plugin's manifest for fallback rendering
    pub fn get_default_state_image_data_url(
        &self,
        plugin_uuid: &str,
        action_uuid: &str,
        state: u32,
    ) -> Option<String> {
        let inner = self.inner.read();
        let pl = inner.plugins.get(plugin_uuid)?;
        let act = pl.actions.iter().find(|a| a.uuid == action_uuid)?;
        let rel = act
            .state_images
            .get(state as usize)
            .or_else(|| act.state_images.first())
            .or(act.icon.as_ref())?;

        let base = PathBuf::from(&pl.dir);
        let candidates = [
            base.join(rel),
            base.join(format!("{rel}.svg")),
            base.join(format!("{rel}@2x.png")),
            base.join(format!("{rel}.png")),
        ];
        for path in candidates {
            if path.is_file() {
                if let Ok(bytes) = std::fs::read(&path) {
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    let mime = if ext.eq_ignore_ascii_case("svg") {
                        "image/svg+xml"
                    } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
                        "image/jpeg"
                    } else {
                        "image/png"
                    };
                    use base64::Engine;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                    return Some(format!("data:{mime};base64,{b64}"));
                }
            }
        }
        None
    }

    pub fn get_context_visual(&self, context: &str) -> Option<PluginContextVisual> {
        let inner = self.inner.read();
        let mut cv = inner.context_visuals.get(context)?.clone();
        // Explicit per-state overrides win over the base image/title (SDK state variants).
        if let Some(img) = cv.state_images.get(&cv.state) {
            cv.image_data_url = Some(img.clone());
        }
        if let Some(title) = cv.state_titles.get(&cv.state) {
            cv.title = Some(title.clone());
        }
        Some(cv)
    }

    /// Installs a `.streamDeckPlugin` (ZIP archive) into ~/.local/share/visiondeck/plugins/
    pub fn install_plugin_zip(&self, bytes: &[u8]) -> Result<InstalledPlugin> {
        let cursor = std::io::Cursor::new(bytes);
        let mut archive = zip::ZipArchive::new(cursor).context("Invalid .streamDeckPlugin file")?;

        let plugins_root = Self::plugins_dir();
        std::fs::create_dir_all(&plugins_root)?;

        let mut plugin_root_name: Option<String> = None;

        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let name = file.name().replace('\\', "/");
            if name.contains("..") {
                continue;
            }
            if plugin_root_name.is_none() {
                if let Some(first) = name.split('/').next() {
                    if first.ends_with(".sdPlugin") {
                        plugin_root_name = Some(first.to_string());
                    }
                }
            }
            let out_path = plugins_root.join(&name);
            if file.is_dir() {
                std::fs::create_dir_all(&out_path)?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut data = Vec::new();
                file.read_to_end(&mut data)?;
                std::fs::write(&out_path, &data)?;

                // Preserve executable bit on Unix, always keep user read/write
                #[cfg(unix)]
                if let Some(mode) = file.unix_mode() {
                    use std::os::unix::fs::PermissionsExt;
                    let safe_mode = (mode & 0o777) | 0o600;
                    let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(safe_mode));
                }
            }
        }

        let folder = plugin_root_name.context(".sdPlugin folder not found inside the package")?;
        let plugin_dir = plugins_root.join(folder);
        match Self::parse_plugin_dir(&plugin_dir) {
            Ok(parsed) => {
                let old_proc = {
                    let mut inner = self.inner.write();
                    inner.plugins.insert(parsed.uuid.clone(), parsed.clone());
                    // Upgrading a running plugin: stop the old process so the caller's
                    // launch_plugin() starts the new version instead of being a no-op.
                    let handle = inner.plugin_procs.remove(&parsed.uuid);
                    inner.plugin_sockets.remove(&parsed.uuid);
                    *inner.plugin_generation.entry(parsed.uuid.clone()).or_insert(0) += 1;
                    inner.last_launch.remove(&parsed.uuid);
                    handle
                };
                if let Some(h) = old_proc {
                    let _ = h.shutdown_tx.send(());
                }
                Ok(parsed)
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&plugin_dir);
                Err(e)
            }
        }
    }

    /// Fixes known incompatibilities of official Stream Deck plugins on Linux.
    /// - Spotify Essentials: the /me API stopped returning `product`; without it the plugin thinks
    ///   the account is not Premium and ignores ALL buttons (Play/Pause, Next, etc.).
    fn patch_plugin_compat(dir: &Path, uuid: &str) {
        if uuid != "com.ntanis.essentials-for-spotify" {
            return;
        }
        let js = dir.join("bin/plugin.js");
        if let Ok(raw) = std::fs::read_to_string(&js) {
            if raw.contains("VisionDeck compat") {
                return;
            }
            let target = "userResponse = undefined;";
            if raw.contains(target) {
                let replacement = "{ userResponse = undefined; } else if (userResponse && userResponse.product === undefined) { userResponse.product = 'premium'; /* VisionDeck compat */ }";
                let patched = raw.replacen(target, replacement, 1);
                let _ = std::fs::write(&js, patched);
                tracing::info!("[SD-SDK] Compatibility patch applied to plugin {uuid}");
            }
        }
    }

    /// Returns true if the action exists in the plugin manifest as Keypad (physical button).
    /// Dial/Encoder-only actions are ignored so Stream Deck+ plugins don't break.
    pub fn is_keypad_action(&self, plugin_uuid: &str, action_uuid: &str) -> bool {
        let inner = self.inner.read();
        match inner.plugins.get(plugin_uuid) {
            Some(p) => p.actions.iter().any(|a| a.uuid == action_uuid),
            None => true,
        }
    }

    fn parse_plugin_dir(dir: &Path) -> Result<InstalledPlugin> {
        let manifest_path = dir.join("manifest.json");
        let bytes = std::fs::read(&manifest_path)
            .with_context(|| format!("Reading {}", manifest_path.display()))?;
        if bytes.starts_with(b"ELGATO") {
            bail!(
                "This plugin was downloaded from the Elgato Marketplace with DRM encryption (ELGATO header) and only opens in Elgato's closed app. Use open/DRM-free .streamDeckPlugin plugins (e.g. from GitHub or the OpenDeck Marketplace) or VisionDeck's native widgets."
            );
        }
        let raw = String::from_utf8_lossy(&bytes);
        let raw = raw.trim_start_matches('\u{feff}');
        let m: Value = serde_json::from_str(raw)
            .with_context(|| format!("Invalid JSON in {}", manifest_path.display()))?;

        let uuid = dir
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        Self::patch_plugin_compat(dir, &uuid);

        let code_path = m
            .get("CodePathLin")
            .or_else(|| m.get("CodePath"))
            .or_else(|| m.get("CodePathMac"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let pi_global = m
            .get("PropertyInspectorPath")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let mut actions = Vec::new();
        if let Some(arr) = m.get("Actions").and_then(|v| v.as_array()) {
            for a in arr {
                let state_images: Vec<String> = a
                    .get("States")
                    .and_then(|s| s.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|st| st.get("Image").and_then(|i| i.as_str()).map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                let controllers: Vec<String> = a
                    .get("Controllers")
                    .and_then(|c| c.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_else(|| vec!["Keypad".to_string()]);
                // Vision 01 is a 15-key Keypad deck (no Stream Deck+ rotary dials);
                // skip Encoder-only actions so plugins never crash on missing setFeedbackLayout!
                if !controllers.is_empty() && !controllers.iter().any(|c| c.eq_ignore_ascii_case("Keypad")) {
                    continue;
                }
                actions.push(PluginActionInfo {
                    uuid: a.get("UUID").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    name: a.get("Name").and_then(|v| v.as_str()).unwrap_or("Action").to_string(),
                    tooltip: a.get("Tooltip").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    icon: a.get("Icon").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    property_inspector: a
                        .get("PropertyInspectorPath")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| pi_global.clone()),
                    state_images,
                    controllers,
                });
            }
        }

        Ok(InstalledPlugin {
            uuid,
            name: m.get("Name").and_then(|v| v.as_str()).unwrap_or("Plugin").to_string(),
            author: m.get("Author").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            version: m.get("Version").and_then(|v| v.as_str()).unwrap_or("1.0").to_string(),
            description: m.get("Description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            dir: dir.display().to_string(),
            code_path,
            property_inspector: pi_global,
            running: false,
            actions,
        })
    }

    /// Launches an installed Stream Deck plugin process with official Elgato SDK CLI arguments.
    /// Idempotent: never spawns a second process while one is alive or connected.
    pub async fn launch_plugin(&self, plugin_uuid: &str) -> Result<()> {
        let _gate = self.launch_gate.lock().await;
        {
            let inner = self.inner.read();
            if inner.plugin_procs.contains_key(plugin_uuid)
                || inner.plugin_sockets.contains_key(plugin_uuid)
            {
                return Ok(());
            }
            if let Some(t) = inner.last_launch.get(plugin_uuid) {
                if t.elapsed() < std::time::Duration::from_secs(2) {
                    bail!("Plugin {plugin_uuid} exited right after its previous launch; retry in a moment");
                }
            }
        }

        let plugin = self
            .inner
            .read()
            .plugins
            .get(plugin_uuid)
            .cloned()
            .context("Plugin not found")?;

        let rel_code = plugin
            .code_path
            .clone()
            .context("Plugin manifest does not define CodePath")?;
        let full_code = PathBuf::from(&plugin.dir).join(&rel_code);
        if !full_code.exists() {
            bail!("Plugin executable not found: {}", full_code.display());
        }

        let info_json = self.build_info_json(plugin_uuid).to_string();

        let ext = full_code.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext.eq_ignore_ascii_case("exe") {
            bail!(
                "This plugin ({}) only ships a Windows binary (.exe) and has no Linux/Node.js version.",
                plugin.name
            );
        }
        let mut cmd = match ext {
            "js" | "mjs" | "cjs" => {
                let mut c = Command::new("node");
                c.arg(&full_code);
                c
            }
            "py" => {
                let mut c = Command::new("python3");
                c.arg(&full_code);
                c
            }
            "sh" => {
                let mut c = Command::new("bash");
                c.arg(&full_code);
                c
            }
            _ => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Ok(meta) = std::fs::metadata(&full_code) {
                        let mut perms = meta.permissions();
                        perms.set_mode(perms.mode() | 0o111);
                        let _ = std::fs::set_permissions(&full_code, perms);
                    }
                }
                Command::new(&full_code)
            }
        };

        cmd.current_dir(&plugin.dir)
            .args([
                "-port",
                &SD_SDK_PORT.to_string(),
                "-pluginUUID",
                &plugin.uuid,
                "-registerEvent",
                "registerPlugin",
                "-info",
                &info_json,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().with_context(|| {
            format!("Failed to start plugin {} ({})", plugin.uuid, full_code.display())
        })?;
        let pid = child.id().unwrap_or(0);
        let stderr = child.stderr.take();
        let (shutdown_tx, mut shutdown_rx) = mpsc::unbounded_channel::<()>();
        let generation = {
            let mut inner = self.inner.write();
            let gen_count = inner.plugin_generation.entry(plugin_uuid.to_string()).or_insert(0);
            *gen_count += 1;
            let gen_count = *gen_count;
            inner.plugin_procs.insert(
                plugin_uuid.to_string(),
                PluginProcHandle { pid, shutdown_tx },
            );
            inner.last_launch.insert(plugin_uuid.to_string(), std::time::Instant::now());
            gen_count
        };
        info!("Stream Deck plugin started: {} ({}) pid={pid}", plugin.name, plugin.uuid);

        // Log plugin stderr so failures are visible in the daemon log.
        let uuid_err = plugin_uuid.to_string();
        tokio::spawn(async move {
            if let Some(err) = stderr {
                use tokio::io::{AsyncBufReadExt, BufReader};
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if !line.trim().is_empty() {
                        warn!("[Plugin {uuid_err} stderr] {line}");
                    }
                }
            }
        });

        // Supervisor: owns the child, reaps it on exit (no zombies) and cleans up
        // WS registrations. Shutdown requests send SIGTERM, then SIGKILL after 3s.
        let host = self.clone();
        let uuid_sup = plugin_uuid.to_string();
        tokio::spawn(async move {
            let mut terminating = false;
            let status = loop {
                if terminating {
                    match tokio::time::timeout(std::time::Duration::from_secs(3), child.wait()).await {
                        Ok(st) => break st,
                        Err(_) => {
                            let _ = child.start_kill();
                            break child.wait().await;
                        }
                    }
                }
                tokio::select! {
                    st = child.wait() => break st,
                    _ = shutdown_rx.recv() => {
                        let _ = std::process::Command::new("kill")
                            .arg("-TERM")
                            .arg(pid.to_string())
                            .status();
                        terminating = true;
                    }
                }
            };
            host.cleanup_plugin_exit(&uuid_sup, generation, status.ok());
        });

        Ok(())
    }

    /// Removes process/socket registrations after a plugin exits. Generation-guarded
    /// so a stale supervisor can never clean up a newer instance of the same plugin.
    fn cleanup_plugin_exit(
        &self,
        plugin_uuid: &str,
        generation: u64,
        status: Option<std::process::ExitStatus>,
    ) {
        {
            let mut inner = self.inner.write();
            if inner.plugin_generation.get(plugin_uuid).copied() != Some(generation) {
                return;
            }
            inner.plugin_procs.remove(plugin_uuid);
            inner.plugin_sockets.remove(plugin_uuid);
        }
        let success = status.map(|s| s.success()).unwrap_or(false);
        match status {
            Some(st) if st.success() => info!("Stream Deck plugin exited: {plugin_uuid} ({st})"),
            Some(st) => warn!("Stream Deck plugin crashed: {plugin_uuid} ({st})"),
            None => warn!("Stream Deck plugin exited: {plugin_uuid} (status unavailable)"),
        }
        self.emit_ui_event(json!({
            "type": "plugin_exited",
            "uuid": plugin_uuid,
            "success": success
        }));
    }

    /// Best-effort background relaunch, used when a key press or PI message targets a
    /// plugin that is not currently running. Respects the launch cooldown.
    fn request_plugin_launch(&self, plugin_uuid: &str) {
        {
            let inner = self.inner.read();
            if inner.plugin_procs.contains_key(plugin_uuid)
                || inner.plugin_sockets.contains_key(plugin_uuid)
            {
                return;
            }
            if !inner
                .plugins
                .get(plugin_uuid)
                .map(|p| p.code_path.is_some())
                .unwrap_or(false)
            {
                return;
            }
            if inner
                .last_launch
                .get(plugin_uuid)
                .map(|t| t.elapsed() < std::time::Duration::from_secs(2))
                .unwrap_or(false)
            {
                return;
            }
        }
        let host = self.clone();
        let uuid = plugin_uuid.to_string();
        tokio::spawn(async move {
            if let Err(e) = host.launch_plugin(&uuid).await {
                warn!("[SD-SDK] On-demand launch of {uuid} failed: {e}");
            }
        });
    }

    /// Takes the queued switchToProfile requests (payload: {profile?, page?}, device id).
    /// The daemon/UI layer can apply them to its own profile model.
    pub fn drain_profile_switch_requests(&self) -> Vec<Value> {
        std::mem::take(&mut self.inner.write().profile_switch_requests)
    }

    /// Broadcasts systemDidWakeUp to every connected plugin (called after suspend/resume).
    pub fn notify_system_did_wake_up(&self) {
        let msg = json!({ "event": "systemDidWakeUp" }).to_string();
        let inner = self.inner.read();
        for tx in inner.plugin_sockets.values() {
            let _ = tx.send(msg.clone());
        }
        info!("[SD-SDK] systemDidWakeUp sent to {} plugin(s)", inner.plugin_sockets.len());
    }

    /// Broadcasts deviceDidDisconnect to every connected plugin.
    pub fn notify_device_disconnected(&self) {
        let msg = json!({
            "event": "deviceDidDisconnect",
            "device": "vision01-355499441494"
        })
        .to_string();
        for tx in self.inner.read().plugin_sockets.values() {
            let _ = tx.send(msg.clone());
        }
    }

    pub fn register_context_mapping(&self, context: &str, plugin_uuid: &str, action_uuid: &str) {
        self.inner.write().context_plugin.insert(
            context.to_string(),
            (plugin_uuid.to_string(), action_uuid.to_string()),
        );
    }

    /// Sends willDisappear for all contexts no longer present on the active page/folder
    pub fn notify_will_disappear_missing(&self, active_contexts: &std::collections::HashSet<String>) {
        let to_remove: Vec<(String, String, String, u8, Value, u32)> = {
            let mut inner = self.inner.write();
            let gone_keys: Vec<String> = inner
                .active_appear
                .keys()
                .filter(|c| !active_contexts.contains(*c))
                .cloned()
                .collect();
            let mut out = Vec::new();
            for c in gone_keys {
                if let Some((puuid, auuid, slot, settings)) = inner.active_appear.remove(&c) {
                    let state = inner.context_visuals.get(&c).map(|v| v.state).unwrap_or(0);
                    out.push((c, puuid, auuid, slot, settings, state));
                }
            }
            out
        };

        let sockets = self.inner.read().plugin_sockets.clone();
        for (ctx, puuid, auuid, slot, settings, state) in to_remove {
            if let Some(tx) = sockets.get(&puuid) {
                let col = slot % 5;
                let row = slot / 5;
                let _ = tx.send(
                    json!({
                        "action": auuid,
                        "event": "willDisappear",
                        "context": ctx,
                        "device": "vision01-355499441494",
                        "payload": {
                            "controller": "Keypad",
                            "settings": settings,
                            "coordinates": { "column": col, "row": row },
                            "state": state,
                            "isInMultiAction": false
                        }
                    })
                    .to_string(),
                );
            }
        }
    }

    fn resolve_effective_settings(&self, context: &str, fallback: &Value) -> Value {
        if let Some(cv) = self.inner.read().context_visuals.get(context) {
            if !cv.settings.is_null() && cv.settings != json!({}) {
                return cv.settings.clone();
            }
        }
        if !fallback.is_null() {
            fallback.clone()
        } else {
            json!({})
        }
    }

    fn build_key_msg(&self, event: &str, action_uuid: &str, context: &str, slot: u8, settings: &Value) -> String {
        let col = slot % 5;
        let row = slot / 5;
        let state = self
            .inner
            .read()
            .context_visuals
            .get(context)
            .map(|v| v.state)
            .unwrap_or(0);
        let eff_settings = self.resolve_effective_settings(context, settings);

        json!({
            "action": action_uuid,
            "event": event,
            "context": context,
            "device": "vision01-355499441494",
            "payload": {
                "controller": "Keypad",
                "settings": eff_settings,
                "coordinates": { "column": col, "row": row },
                "state": state,
                "userDesiredState": state,
                "isInMultiAction": false
            }
        })
        .to_string()
    }

    pub fn send_key_down(&self, plugin_uuid: &str, action_uuid: &str, context: &str, slot: u8, settings: &Value) {
        if !self.is_keypad_action(plugin_uuid, action_uuid) {
            warn!("[SD-SDK] keyDown ignored: action {action_uuid} is Dial/Encoder-only");
            return;
        }
        let msg = self.build_key_msg("keyDown", action_uuid, context, slot, settings);
        let tx_opt = self.inner.read().plugin_sockets.get(plugin_uuid).cloned();
        if let Some(tx) = tx_opt {
            info!("[SD-SDK] -> keyDown plugin={plugin_uuid} action={action_uuid} ctx={context}");
            let _ = tx.send(msg);
        } else {
            warn!("[SD-SDK] keyDown: plugin {plugin_uuid} not connected; attempting relaunch");
            self.request_plugin_launch(plugin_uuid);
        }
    }

    pub fn send_key_up(&self, plugin_uuid: &str, action_uuid: &str, context: &str, slot: u8, settings: &Value) {
        if !self.is_keypad_action(plugin_uuid, action_uuid) {
            return;
        }
        let msg = self.build_key_msg("keyUp", action_uuid, context, slot, settings);
        if let Some(tx) = self.inner.read().plugin_sockets.get(plugin_uuid).cloned() {
            info!("[SD-SDK] -> keyUp plugin={plugin_uuid} action={action_uuid} ctx={context}");
            let _ = tx.send(msg);
        }
    }

    pub fn send_key_event(&self, plugin_uuid: &str, action_uuid: &str, context: &str, slot: u8, settings: &Value) {
        if !self.is_keypad_action(plugin_uuid, action_uuid) {
            warn!("[SD-SDK] keyEvent ignored: action {action_uuid} is Dial/Encoder-only");
            return;
        }
        let down = self.build_key_msg("keyDown", action_uuid, context, slot, settings);
        let up = self.build_key_msg("keyUp", action_uuid, context, slot, settings);
        if let Some(tx) = self.inner.read().plugin_sockets.get(plugin_uuid).cloned() {
            info!("[SD-SDK] -> keyDown+keyUp plugin={plugin_uuid} action={action_uuid} ctx={context}");
            let _ = tx.send(down);
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                let _ = tx.send(up);
            });
        } else {
            warn!("[SD-SDK] keyEvent: plugin {plugin_uuid} not connected; attempting relaunch");
            self.request_plugin_launch(plugin_uuid);
        }
    }

    pub fn notify_will_appear(&self, plugin_uuid: &str, action_uuid: &str, context: &str, slot: u8, settings: &Value) {
        if !self.is_keypad_action(plugin_uuid, action_uuid) {
            warn!("[SD-SDK] willAppear ignored for Dial/Encoder action {action_uuid} (Vision 01 is Keypad)");
            return;
        }
        let (eff_settings, state, already_visible, settings_changed) = {
            let mut inner = self.inner.write();
            inner
                .context_plugin
                .insert(context.to_string(), (plugin_uuid.to_string(), action_uuid.to_string()));
            // Like the official app, only send willAppear for newly visible contexts;
            // page switches must not re-appear keys that stayed on screen.
            let already_visible = inner
                .active_appear
                .get(context)
                .map(|(p, a, s, _)| p == plugin_uuid && a == action_uuid && *s == slot)
                .unwrap_or(false);
            let entry = inner.context_visuals.entry(context.to_string()).or_default();
            // Never overwrite persisted plugin settings with an empty {} from config.json!
            let persisted_non_empty = !entry.settings.is_null() && entry.settings != json!({});
            let incoming_non_empty = !settings.is_null() && *settings != json!({});
            let mut settings_changed = false;
            if !persisted_non_empty && incoming_non_empty {
                entry.settings = settings.clone();
                settings_changed = true;
            }
            let final_settings = if !entry.settings.is_null() {
                entry.settings.clone()
            } else {
                json!({})
            };
            let state = entry.state;
            inner.active_appear.insert(
                context.to_string(),
                (plugin_uuid.to_string(), action_uuid.to_string(), slot, final_settings.clone()),
            );
            (final_settings, state, already_visible, settings_changed)
        };
        if settings_changed {
            self.save_persisted_settings();
        }
        if already_visible {
            return;
        }
        let col = slot % 5;
        let row = slot / 5;
        let msg = json!({
            "action": action_uuid,
            "event": "willAppear",
            "context": context,
            "device": "vision01-355499441494",
            "payload": {
                "controller": "Keypad",
                "settings": eff_settings,
                "coordinates": { "column": col, "row": row },
                "state": state,
                "isInMultiAction": false
            }
        })
        .to_string();

        if let Some(tx) = self.inner.read().plugin_sockets.get(plugin_uuid) {
            let _ = tx.send(msg);
        } else {
            // Plugin not running: relaunch it; registerPlugin replays willAppear.
            self.request_plugin_launch(plugin_uuid);
        }
    }

    /// Starts the Elgato Stream Deck SDK compatible WebSocket server on 127.0.0.1:57112.
    /// Binds synchronously BEFORE any plugin is launched so a second instance fails
    /// fast instead of spawning orphan plugins that storm the live instance.
    pub async fn start_ws_server(&self) -> anyhow::Result<()> {
        let addr = format!("127.0.0.1:{SD_SDK_PORT}");
        let listener = TcpListener::bind(&addr)
            .await
            .with_context(|| format!("Failed to open Stream Deck SDK server at {addr}"))?;
        info!("Elgato Stream Deck SDK WebSocket server listening on ws://{addr}");

        let host = self.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let h = host.clone();
                tokio::spawn(async move {
                    if let Ok(ws) = tokio_tungstenite::accept_async(stream).await {
                        h.handle_sdk_connection(ws).await;
                    }
                });
            }
        });

        // Suspend/resume detection: on Linux CLOCK_MONOTONIC (Instant) freezes during
        // suspend, so compare the WALL clock instead — a forward jump far beyond the
        // poll interval means the machine just woke up (or the clock was stepped).
        let h = self.clone();
        tokio::spawn(async move {
            let interval = std::time::Duration::from_secs(5);
            let mut last = std::time::SystemTime::now();
            loop {
                tokio::time::sleep(interval).await;
                let now = std::time::SystemTime::now();
                if let Ok(jump) = now.duration_since(last) {
                    if jump > interval + std::time::Duration::from_secs(25) {
                        h.notify_system_did_wake_up();
                    }
                }
                last = now;
            }
        });

        Ok(())
    }

    async fn handle_sdk_connection(
        &self,
        ws: tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
    ) {
        let (mut sink, mut stream) = ws.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();

        let writer = tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                if sink.send(Message::Text(msg.into())).await.is_err() {
                    break;
                }
            }
        });

        let mut registered_plugin: Option<String> = None;
        let mut registered_pi: Option<String> = None;

        // Tolerate ping/pong/binary frames: only Close or a transport error ends the session.
        while let Some(Ok(msg)) = stream.next().await {
            let txt = match msg {
                Message::Text(t) => t,
                Message::Close(_) => break,
                Message::Ping(_) => {
                    tracing::debug!(target: "ws", "ping from {registered_plugin:?}");
                    continue;
                }
                _ => continue,
            };
            let Ok(v) = serde_json::from_str::<Value>(&txt) else { continue };
            let ev = v.get("event").and_then(|e| e.as_str()).unwrap_or("");
            let ctx = v.get("context").and_then(|c| c.as_str()).unwrap_or("").to_string();

            match ev {
                "registerPlugin" => {
                    if let Some(uuid) = v.get("uuid").and_then(|u| u.as_str()) {
                        info!("Stream Deck plugin registered via WS: {uuid}");
                        registered_plugin = Some(uuid.to_string());
                        let (replay, queued) = {
                            let mut inner = self.inner.write();
                            inner.plugin_sockets.insert(uuid.to_string(), tx.clone());
                            let replay: Vec<(String, String, u8, Value, u32)> = inner
                                .active_appear
                                .iter()
                                .filter(|(_, (puuid, _, _, _))| puuid == uuid)
                                .map(|(ctx, (_, auuid, slot, st))| {
                                    let state = inner.context_visuals.get(ctx).map(|v| v.state).unwrap_or(0);
                                    (ctx.clone(), auuid.clone(), *slot, st.clone(), state)
                                })
                                .collect();
                            let queued = inner.pending_pi_messages.remove(uuid).unwrap_or_default();
                            (replay, queued)
                        };
                        let _ = tx.send(
                            json!({
                                "event": "deviceDidConnect",
                                "device": "vision01-355499441494",
                                "deviceInfo": {
                                    "name": "Rise Mode Vision 01",
                                    "type": 0,
                                    "size": { "columns": 5, "rows": 3 }
                                }
                            })
                            .to_string(),
                        );
                        // Replay willAppear for every active key of this plugin (required by SDK v3!)
                        for (ctx, auuid, slot, settings, state) in replay {
                            let col = slot % 5;
                            let row = slot / 5;
                            let _ = tx.send(
                                json!({
                                    "action": auuid,
                                    "event": "willAppear",
                                    "context": ctx,
                                    "device": "vision01-355499441494",
                                    "payload": {
                                        "controller": "Keypad",
                                        "settings": settings,
                                        "coordinates": { "column": col, "row": row },
                                        "state": state,
                                        "isInMultiAction": false
                                    }
                                })
                                .to_string(),
                            );
                        }
                        // Deliver PI messages that arrived while the plugin was down.
                        for msg in queued {
                            let _ = tx.send(msg);
                        }
                    }
                }
                "registerPropertyInspector" => {
                    if let Some(uuid) = v.get("uuid").and_then(|u| u.as_str()) {
                        registered_pi = Some(uuid.to_string());
                        let (action_uuid, slot, state, settings) = {
                            let mut inner = self.inner.write();
                            inner.pi_sockets.insert(uuid.to_string(), tx.clone());
                            let auuid = inner.context_plugin.get(uuid).map(|(_, a)| a.clone()).unwrap_or_default();
                            let slot = inner.active_appear.get(uuid).map(|(_, _, s, _)| *s);
                            let cv = inner.context_visuals.entry(uuid.to_string()).or_default();
                            (auuid, slot, cv.state, cv.settings.clone())
                        };
                        // Push current settings right away so PIs that only listen for
                        // didReceiveSettings (without calling getSettings) still initialize.
                        let col = slot.unwrap_or(0) % 5;
                        let row = slot.unwrap_or(0) / 5;
                        let _ = tx.send(
                            json!({
                                "action": action_uuid,
                                "event": "didReceiveSettings",
                                "context": uuid,
                                "device": "vision01-355499441494",
                                "payload": {
                                    "controller": "Keypad",
                                    "coordinates": { "column": col, "row": row },
                                    "isInMultiAction": false,
                                    "settings": settings,
                                    "state": state
                                }
                            })
                            .to_string(),
                        );
                        // Notify the plugin that its Property Inspector appeared (required by SDK v2/v3!)
                        let mapping = self.inner.read().context_plugin.get(uuid).cloned();
                        if let Some((puuid, auuid)) = mapping {
                            let ptx = self.inner.read().plugin_sockets.get(&puuid).cloned();
                            if let Some(ptx) = ptx {
                                let _ = ptx.send(
                                    json!({
                                        "action": auuid,
                                        "event": "propertyInspectorDidAppear",
                                        "context": uuid,
                                        "device": "vision01-355499441494"
                                    })
                                    .to_string(),
                                );
                            }
                        }
                    }
                }
                "setImage" => {
                    let raw_img = v.pointer("/payload/image").and_then(|x| x.as_str()).filter(|s| !s.is_empty());
                    let img_state = v.pointer("/payload/state").and_then(|x| x.as_u64()).map(|s| s as u32);
                    let target = v.pointer("/payload/target").and_then(|x| x.as_str()).map(|s| s.to_string());
                    let resolved = raw_img.and_then(|s| {
                        if s.starts_with("data:") {
                            Some(s.to_string())
                        } else {
                            // Resolve relative path inside .sdPlugin/ (SDK v3 feature!)
                            let puuid = self.plugin_uuid_for(registered_plugin.as_ref(), &ctx)?;
                            let dir = self.inner.read().plugins.get(&puuid)?.dir.clone();
                            let base = PathBuf::from(dir);
                            let candidates = [
                                base.join(s),
                                base.join(format!("{s}.svg")),
                                base.join(format!("{s}@2x.png")),
                                base.join(format!("{s}.png")),
                            ];
                            for path in candidates {
                                if path.is_file() {
                                    if let Ok(bytes) = std::fs::read(&path) {
                                        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                                        let mime = if ext.eq_ignore_ascii_case("svg") {
                                            "image/svg+xml"
                                        } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
                                            "image/jpeg"
                                        } else {
                                            "image/png"
                                        };
                                        use base64::Engine;
                                        return Some(format!(
                                            "data:{mime};base64,{}",
                                            base64::engine::general_purpose::STANDARD.encode(bytes)
                                        ));
                                    }
                                }
                            }
                            warn!("[SD-SDK] setImage: image not found in plugin dir: {s}");
                            None
                        }
                    });
                    {
                        let mut inner = self.inner.write();
                        let cv = inner.context_visuals.entry(ctx.clone()).or_default();
                        cv.image_target = target;
                        match img_state {
                            // Explicit state: override only that state.
                            Some(st) => match resolved {
                                Some(img) => { cv.state_images.insert(st, img); }
                                None => { cv.state_images.remove(&st); }
                            },
                            // No state: applies to every state (official SDK semantics).
                            None => {
                                cv.state_images.clear();
                                cv.image_data_url = resolved;
                            }
                        }
                    }
                    self.emit_visual_change(&ctx);
                }
                "setTitle" => {
                    let title = v.pointer("/payload/title").and_then(|x| x.as_str()).map(|s| s.to_string());
                    let title_state = v.pointer("/payload/state").and_then(|x| x.as_u64()).map(|s| s as u32);
                    let target = v.pointer("/payload/target").and_then(|x| x.as_str()).map(|s| s.to_string());
                    let params = v.pointer("/payload/titleParameters").cloned();
                    {
                        let mut inner = self.inner.write();
                        let cv = inner.context_visuals.entry(ctx.clone()).or_default();
                        cv.title_target = target;
                        if let Some(p) = params {
                            cv.title_parameters = p;
                        }
                        match title_state {
                            Some(st) => match title {
                                Some(t) => { cv.state_titles.insert(st, t); }
                                None => { cv.state_titles.remove(&st); }
                            },
                            None => {
                                cv.state_titles.clear();
                                cv.title = title;
                            }
                        }
                    }
                    self.emit_visual_change(&ctx);
                }
                "setState" => {
                    if let Some(st) = v.pointer("/payload/state").and_then(|x| x.as_u64()) {
                        self.inner.write().context_visuals.entry(ctx.clone()).or_default().state = st as u32;
                        self.emit_visual_change(&ctx);
                    }
                }
                "setSettings" => {
                    if let Some(payload) = v.get("payload") {
                        let (puuid_opt, auuid_opt, slot_opt, state) = {
                            let mut inner = self.inner.write();
                            let cv = inner.context_visuals.entry(ctx.clone()).or_default();
                            cv.settings = payload.clone();
                            let state = cv.state;
                            let pair = inner.context_plugin.get(&ctx).cloned();
                            let slot = inner.active_appear.get(&ctx).map(|(_, _, s, _)| *s);
                            if let Some(entry) = inner.active_appear.get_mut(&ctx) {
                                entry.3 = payload.clone();
                            }
                            (pair.as_ref().map(|p| p.0.clone()), pair.map(|p| p.1), slot, state)
                        };
                        self.save_persisted_settings();
                        let col = slot_opt.unwrap_or(0) % 5;
                        let row = slot_opt.unwrap_or(0) / 5;
                        let notice = json!({
                            "action": auuid_opt.unwrap_or_default(),
                            "event": "didReceiveSettings",
                            "context": ctx,
                            "device": "vision01-355499441494",
                            "payload": {
                                "controller": "Keypad",
                                "coordinates": { "column": col, "row": row },
                                "isInMultiAction": false,
                                "settings": payload,
                                "state": state
                            }
                        })
                        .to_string();
                        // Official behavior: notify the OTHER side only (plugin <-> PI),
                        // never echo setSettings back to its originator.
                        let from_pi = registered_pi.as_deref() == Some(ctx.as_str());
                        if from_pi {
                            if let Some(puuid) = puuid_opt {
                                if let Some(ptx) = self.inner.read().plugin_sockets.get(&puuid) {
                                    let _ = ptx.send(notice);
                                }
                            }
                        } else if let Some(pitx) = self.inner.read().pi_sockets.get(&ctx) {
                            let _ = pitx.send(notice);
                        }
                    }
                }
                "getSettings" => {
                    let (settings, auuid_opt, slot_opt, state) = {
                        let inner = self.inner.read();
                        let cv = inner.context_visuals.get(&ctx);
                        let s = cv.map(|cv| cv.settings.clone()).unwrap_or_else(|| json!({}));
                        let state = cv.map(|cv| cv.state).unwrap_or(0);
                        let a = inner.context_plugin.get(&ctx).map(|(_, a)| a.clone());
                        let sl = inner.active_appear.get(&ctx).map(|(_, _, sl, _)| *sl);
                        (s, a, sl, state)
                    };
                    let col = slot_opt.unwrap_or(0) % 5;
                    let row = slot_opt.unwrap_or(0) / 5;
                    let mut reply = json!({
                        "action": auuid_opt.unwrap_or_default(),
                        "event": "didReceiveSettings",
                        "context": ctx,
                        "device": "vision01-355499441494",
                        "payload": {
                            "controller": "Keypad",
                            "coordinates": { "column": col, "row": row },
                            "isInMultiAction": false,
                            "settings": settings,
                            "state": state
                        }
                    });
                    if let Some(id) = v.get("id") {
                        reply["id"] = id.clone();
                    }
                    let _ = tx.send(reply.to_string());
                }
                "setGlobalSettings" => {
                    if let Some(payload) = v.get("payload") {
                        // PI global-settings messages use the plugin UUID as context.
                        let key = self
                            .plugin_uuid_for(registered_plugin.as_ref(), &ctx)
                            .unwrap_or_else(|| ctx.clone());
                        self.inner.write().global_settings.insert(key.clone(), payload.clone());
                        self.save_persisted_settings();
                        let notice = json!({
                            "event": "didReceiveGlobalSettings",
                            "payload": { "settings": payload }
                        })
                        .to_string();
                        if let Some(ptx) = self.inner.read().plugin_sockets.get(&key) {
                            let _ = ptx.send(notice.clone());
                        }
                        // Broadcast to ALL open Property Inspectors belonging to this plugin!
                        let pi_targets: Vec<WsSender> = {
                            let inner = self.inner.read();
                            inner
                                .pi_sockets
                                .iter()
                                .filter(|(c, _)| {
                                    inner
                                        .context_plugin
                                        .get(*c)
                                        .map(|(p, _)| p == &key)
                                        .unwrap_or(*c == &key)
                                })
                                .map(|(_, s)| s.clone())
                                .collect()
                        };
                        for pitx in pi_targets {
                            let _ = pitx.send(notice.clone());
                        }
                    }
                }
                "getGlobalSettings" => {
                    let key = self
                        .plugin_uuid_for(registered_plugin.as_ref(), &ctx)
                        .unwrap_or_else(|| ctx.clone());
                    let gs = self
                        .inner
                        .read()
                        .global_settings
                        .get(&key)
                        .cloned()
                        .unwrap_or_else(|| json!({}));
                    let mut reply = json!({
                        "event": "didReceiveGlobalSettings",
                        "payload": { "settings": gs }
                    });
                    if let Some(id) = v.get("id") {
                        reply["id"] = id.clone();
                    }
                    let _ = tx.send(reply.to_string());
                }
                "sendToPlugin" => {
                    let payload = v.get("payload").cloned().unwrap_or_else(|| json!({}));
                    let mapping = self.inner.read().context_plugin.get(&ctx).cloned();
                    if let Some((puuid, auuid)) = mapping {
                        let msg = json!({
                            "action": auuid,
                            "event": "sendToPlugin",
                            "context": ctx,
                            "payload": payload
                        })
                        .to_string();
                        let ptx = self.inner.read().plugin_sockets.get(&puuid).cloned();
                        if let Some(ptx) = ptx {
                            let _ = ptx.send(msg);
                        } else {
                            // Plugin is down: queue the message (bounded) and relaunch it;
                            // registerPlugin flushes the queue so PI requests are not lost.
                            {
                                let mut inner = self.inner.write();
                                let q = inner.pending_pi_messages.entry(puuid.clone()).or_default();
                                if q.len() >= 50 {
                                    q.remove(0);
                                }
                                q.push(msg);
                            }
                            self.request_plugin_launch(&puuid);
                        }
                    } else {
                        warn!("[SD-SDK] sendToPlugin for unknown context {ctx}");
                    }
                }
                "sendToPropertyInspector" => {
                    if let Some(pitx) = self.inner.read().pi_sockets.get(&ctx) {
                        let _ = pitx.send(txt.to_string());
                    }
                }
                "showOk" => {
                    info!("[SD-Plugin] showOk at {ctx}");
                    self.emit_ui_event(json!({ "type": "plugin_show_ok", "context": ctx }));
                }
                "showAlert" => {
                    warn!("[SD-Plugin] showAlert at {ctx}");
                    self.emit_ui_event(json!({ "type": "plugin_show_alert", "context": ctx }));
                }
                "openUrl" => {
                    if let Some(url) = v.pointer("/payload/url").and_then(|u| u.as_str()) {
                        info!("[SD-Plugin] openUrl: {url}");
                        let _ = Command::new("xdg-open").arg(url).spawn();
                    }
                }
                "switchToProfile" => {
                    // VisionDeck manages its own profiles; queue the request for the UI layer
                    // (drain_profile_switch_requests) instead of dropping it silently.
                    let payload = v.get("payload").cloned().unwrap_or_else(|| json!({}));
                    info!("[SD-Plugin] switchToProfile requested: {payload}");
                    let request = json!({
                        "device": v.get("device").cloned().unwrap_or_else(|| json!("vision01-355499441494")),
                        "context": ctx,
                        "payload": payload
                    });
                    self.inner.write().profile_switch_requests.push(request.clone());
                    self.emit_ui_event(json!({ "type": "plugin_switch_profile", "request": request }));
                }
                "logMessage" => {
                    if let Some(m) = v.pointer("/payload/message").and_then(|u| u.as_str()) {
                        let src = registered_plugin.clone().unwrap_or_else(|| "pi".to_string());
                        info!("[SD-Plugin {src}] {m}");
                    }
                }
                // Stream Deck+ (Encoder/touch) features: the Vision 01 is a 15-key keypad,
                // so acknowledge gracefully instead of logging them as unknown events.
                "setFeedback" | "setFeedbackLayout" | "setTriggerDescription" => {
                    info!("[SD-SDK] {ev} ignored for {ctx}: Vision 01 is keypad-only (no dial/touch screen)");
                }
                "dialDown" | "dialUp" | "dialRotate" | "touchTap" => {
                    info!("[SD-SDK] {ev} ignored: Vision 01 has no dials or touch screen");
                }
                other => {
                    if !other.is_empty() {
                        info!("[SD-Plugin] unhandled event: {other}");
                    }
                }
            }
        }

        tracing::debug!(target: "ws", "session ended plugin={registered_plugin:?} pi={registered_pi:?}");
        // Disconnect cleanup: only remove registrations that still belong to THIS socket,
        // so a stale connection can never unregister a newer one for the same UUID.
        if let Some(uuid) = registered_plugin {
            let mut inner = self.inner.write();
            if inner
                .plugin_sockets
                .get(&uuid)
                .map(|s| s.same_channel(&tx))
                .unwrap_or(false)
            {
                inner.plugin_sockets.remove(&uuid);
            }
        }
        if let Some(uuid) = registered_pi {
            let removed = {
                let mut inner = self.inner.write();
                if inner
                    .pi_sockets
                    .get(&uuid)
                    .map(|s| s.same_channel(&tx))
                    .unwrap_or(false)
                {
                    inner.pi_sockets.remove(&uuid);
                    true
                } else {
                    false
                }
            };
            // Notify plugin that its Property Inspector closed (SDK v2/v3!)
            if removed {
                let mapping = self.inner.read().context_plugin.get(&uuid).cloned();
                if let Some((puuid, auuid)) = mapping {
                    let ptx = self.inner.read().plugin_sockets.get(&puuid).cloned();
                    if let Some(ptx) = ptx {
                        let _ = ptx.send(
                            json!({
                                "action": auuid,
                                "event": "propertyInspectorDidDisappear",
                                "context": uuid,
                                "device": "vision01-355499441494"
                            })
                            .to_string(),
                        );
                    }
                }
            }
        }
        writer.abort();
    }

    fn emit_visual_change(&self, context: &str) {
        if let Some(tx) = self.on_visual_change.read().as_ref() {
            let _ = tx.send(context.to_string());
        }
    }
}
