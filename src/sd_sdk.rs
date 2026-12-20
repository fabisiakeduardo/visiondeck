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
    pub image_data_url: Option<String>,
    pub title: Option<String>,
    pub state: u32,
    pub settings: Value,
}

type WsSender = mpsc::UnboundedSender<String>;

struct SdkInner {
    plugins: HashMap<String, InstalledPlugin>,
    plugin_sockets: HashMap<String, WsSender>,
    pi_sockets: HashMap<String, WsSender>, // context -> PI socket
    context_visuals: HashMap<String, PluginContextVisual>,
    context_plugin: HashMap<String, (String, String)>, // context -> (plugin_uuid, action_uuid)
    active_appear: HashMap<String, (String, String, u8, Value)>, // context -> (plugin_uuid, action_uuid, slot, settings)
    global_settings: HashMap<String, Value>,
}

#[derive(Clone)]
pub struct StreamDeckSdkHost {
    inner: Arc<RwLock<SdkInner>>,
    on_visual_change: Arc<RwLock<Option<mpsc::UnboundedSender<String>>>>,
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
            })),
            on_visual_change: Arc::new(RwLock::new(None)),
        }
    }

    pub fn set_visual_notifier(&self, tx: mpsc::UnboundedSender<String>) {
        *self.on_visual_change.write() = Some(tx);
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
        let dir = {
            let mut inner = self.inner.write();
            inner.plugin_sockets.remove(plugin_uuid);
            inner.plugins.remove(plugin_uuid).map(|p| p.dir)
        };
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

    fn settings_store_path() -> PathBuf {
        AppConfig::config_dir().join("plugin_settings.json")
    }

    pub fn load_persisted_settings(&self) {
        if let Ok(raw) = std::fs::read_to_string(Self::settings_store_path()) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                let mut inner = self.inner.write();
                if let Some(ctx_map) = v.get("contexts").and_then(|x| x.as_object()) {
                    for (k, val) in ctx_map {
                        inner.context_visuals.entry(k.clone()).or_default().settings = val.clone();
                    }
                }
                if let Some(glob_map) = v.get("global").and_then(|x| x.as_object()) {
                    for (k, val) in glob_map {
                        inner.global_settings.insert(k.clone(), val.clone());
                    }
                }
            }
        }
    }

    pub fn save_persisted_settings(&self) {
        let inner = self.inner.read();
        let contexts: serde_json::Map<String, Value> = inner
            .context_visuals
            .iter()
            .map(|(k, v)| (k.clone(), v.settings.clone()))
            .collect();
        let global: serde_json::Map<String, Value> = inner
            .global_settings
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let doc = json!({ "contexts": contexts, "global": global });
        let _ = std::fs::create_dir_all(AppConfig::config_dir());
        let _ = std::fs::write(
            Self::settings_store_path(),
            serde_json::to_string_pretty(&doc).unwrap_or_default(),
        );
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
        self.inner.read().context_visuals.get(context).cloned()
    }

    /// Installs a `.streamDeckPlugin` (ZIP archive) into ~/.local/share/visiondeck/plugins/
    pub fn install_plugin_zip(&self, bytes: &[u8]) -> Result<InstalledPlugin> {
        let cursor = std::io::Cursor::new(bytes);
        let mut archive = zip::ZipArchive::new(cursor).context("Arquivo .streamDeckPlugin inválido")?;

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

        let folder = plugin_root_name.context("Pasta .sdPlugin não encontrada dentro do pacote")?;
        let plugin_dir = plugins_root.join(folder);
        match Self::parse_plugin_dir(&plugin_dir) {
            Ok(parsed) => {
                self.inner.write().plugins.insert(parsed.uuid.clone(), parsed.clone());
                Ok(parsed)
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&plugin_dir);
                Err(e)
            }
        }
    }

    /// Corrige incompatibilidades conhecidas de plugins oficiais do Stream Deck no Linux.
    /// - Spotify Essentials: a API /me parou de retornar `product`; sem isso o plugin acha que
    ///   a conta não é Premium e ignora TODOS os botões (Play/Pause, Next, etc.).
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
                tracing::info!("[SD-SDK] Patch de compatibilidade aplicado ao plugin {uuid}");
            }
        }
    }

    /// Retorna true se a ação existe no manifesto do plugin como Keypad (botão físico).
    /// Ações exclusivas de Dial/Encoder são ignoradas para não quebrar plugins de Stream Deck+.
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
            .with_context(|| format!("Lendo {}", manifest_path.display()))?;
        if bytes.starts_with(b"ELGATO") {
            bail!(
                "Este plugin foi baixado da Elgato Marketplace com criptografia DRM (cabeçalho ELGATO) e só abre no app fechado da Elgato. Use plugins .streamDeckPlugin abertos/sem DRM (ex: GitHub ou OpenDeck Marketplace) ou os widgets nativos do VisionDeck."
            );
        }
        let raw = String::from_utf8_lossy(&bytes);
        let raw = raw.trim_start_matches('\u{feff}');
        let m: Value = serde_json::from_str(raw)
            .with_context(|| format!("JSON inválido em {}", manifest_path.display()))?;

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

    /// Launches an installed Stream Deck plugin process with official Elgato SDK CLI arguments
    pub async fn launch_plugin(&self, plugin_uuid: &str) -> Result<()> {
        let plugin = self
            .inner
            .read()
            .plugins
            .get(plugin_uuid)
            .cloned()
            .context("Plugin não encontrado")?;

        let rel_code = plugin
            .code_path
            .clone()
            .context("Manifesto do plugin não define CodePath")?;
        let full_code = PathBuf::from(&plugin.dir).join(&rel_code);
        if !full_code.exists() {
            bail!("Executável do plugin não encontrado: {}", full_code.display());
        }

        let info_json = json!({
            "application": {
                "font": "Noto Sans",
                "language": "pt",
                "platform": "linux",
                "platformVersion": "6.0",
                "version": "6.6.0.20583"
            },
            "plugin": {
                "uuid": plugin.uuid,
                "version": plugin.version
            },
            "devicePixelRatio": 1,
            "colors": {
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
        .to_string();

        let ext = full_code.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext.eq_ignore_ascii_case("exe") {
            bail!(
                "Este plugin ({}) só inclui binário Windows (.exe) e não tem versão Linux/Node.js.",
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
            format!("Falha ao iniciar plugin {} ({})", plugin.uuid, full_code.display())
        })?;
        info!("Plugin Stream Deck iniciado: {} ({})", plugin.name, plugin.uuid);

        // Log plugin stderr (capped) and reap child in background so failures are visible!
        let uuid_owned = plugin.uuid.clone();
        let stderr = child.stderr.take();
        tokio::spawn(async move {
            if let Some(err) = stderr {
                use tokio::io::{AsyncBufReadExt, BufReader};
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if !line.trim().is_empty() {
                        warn!("[Plugin {uuid_owned} stderr] {line}");
                    }
                }
            }
            let status = child.wait().await;
            info!("Processo do plugin encerrado: {} ({:?})", uuid_owned, status.ok());
        });

        Ok(())
    }

    pub fn register_context_mapping(&self, context: &str, plugin_uuid: &str, action_uuid: &str) {
        self.inner.write().context_plugin.insert(
            context.to_string(),
            (plugin_uuid.to_string(), action_uuid.to_string()),
        );
    }

    /// Sends willDisappear for all contexts no longer present on the active page/folder
    pub fn notify_will_disappear_missing(&self, active_contexts: &std::collections::HashSet<String>) {
        let to_remove: Vec<(String, String, String, u8, Value)> = {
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
                    out.push((c, puuid, auuid, slot, settings));
                }
            }
            out
        };

        let sockets = self.inner.read().plugin_sockets.clone();
        for (ctx, puuid, auuid, slot, settings) in to_remove {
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
                            "state": 0,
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
            warn!("[SD-SDK] keyDown ignorado: ação {action_uuid} é exclusiva de Dial/Encoder");
            return;
        }
        let msg = self.build_key_msg("keyDown", action_uuid, context, slot, settings);
        let tx_opt = self.inner.read().plugin_sockets.get(plugin_uuid).cloned();
        if let Some(tx) = tx_opt {
            info!("[SD-SDK] -> keyDown plugin={plugin_uuid} action={action_uuid} ctx={context}");
            let _ = tx.send(msg);
        } else {
            warn!("[SD-SDK] keyDown ignorado: plugin {plugin_uuid} não conectado no WS!");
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
            warn!("[SD-SDK] keyEvent ignorado: ação {action_uuid} é exclusiva de Dial/Encoder");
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
            warn!("[SD-SDK] keyEvent ignorado: plugin {plugin_uuid} não conectado no WS!");
        }
    }

    pub fn notify_will_appear(&self, plugin_uuid: &str, action_uuid: &str, context: &str, slot: u8, settings: &Value) {
        if !self.is_keypad_action(plugin_uuid, action_uuid) {
            warn!("[SD-SDK] willAppear ignorado para ação Dial/Encoder {action_uuid} (Vision 01 é Keypad)");
            return;
        }
        let eff_settings = {
            let mut inner = self.inner.write();
            inner
                .context_plugin
                .insert(context.to_string(), (plugin_uuid.to_string(), action_uuid.to_string()));
            let entry = inner.context_visuals.entry(context.to_string()).or_default();
            // Never overwrite persisted plugin settings with an empty {} from config.json!
            let persisted_non_empty = !entry.settings.is_null() && entry.settings != json!({});
            let incoming_non_empty = !settings.is_null() && *settings != json!({});
            if !persisted_non_empty && incoming_non_empty {
                entry.settings = settings.clone();
            }
            let final_settings = if !entry.settings.is_null() {
                entry.settings.clone()
            } else {
                json!({})
            };
            inner.active_appear.insert(
                context.to_string(),
                (plugin_uuid.to_string(), action_uuid.to_string(), slot, final_settings.clone()),
            );
            final_settings
        };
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
                "state": 0,
                "isInMultiAction": false
            }
        })
        .to_string();

        if let Some(tx) = self.inner.read().plugin_sockets.get(plugin_uuid) {
            let _ = tx.send(msg);
        }
    }

    /// Starts the Elgato Stream Deck SDK compatible WebSocket server on 127.0.0.1:57112
    pub async fn start_ws_server(&self) {
        let host = self.clone();
        tokio::spawn(async move {
            let addr = format!("127.0.0.1:{SD_SDK_PORT}");
            let listener = match TcpListener::bind(&addr).await {
                Ok(l) => l,
                Err(e) => {
                    warn!("Falha ao abrir servidor Stream Deck SDK em {addr}: {e}");
                    return;
                }
            };
            info!("Elgato Stream Deck SDK WebSocket server ouvindo em ws://{addr}");

            while let Ok((stream, _)) = listener.accept().await {
                let h = host.clone();
                tokio::spawn(async move {
                    if let Ok(ws) = tokio_tungstenite::accept_async(stream).await {
                        h.handle_sdk_connection(ws).await;
                    }
                });
            }
        });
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

        while let Some(Ok(Message::Text(txt))) = stream.next().await {
            let Ok(v) = serde_json::from_str::<Value>(&txt) else { continue };
            let ev = v.get("event").and_then(|e| e.as_str()).unwrap_or("");
            let ctx = v.get("context").and_then(|c| c.as_str()).unwrap_or("").to_string();

            match ev {
                "registerPlugin" => {
                    if let Some(uuid) = v.get("uuid").and_then(|u| u.as_str()) {
                        info!("Stream Deck plugin registrado via WS: {uuid}");
                        registered_plugin = Some(uuid.to_string());
                        let replay: Vec<(String, String, u8, Value)> = {
                            let mut inner = self.inner.write();
                            inner.plugin_sockets.insert(uuid.to_string(), tx.clone());
                            inner
                                .active_appear
                                .iter()
                                .filter(|(_, (puuid, _, _, _))| puuid == uuid)
                                .map(|(ctx, (_, auuid, slot, st))| (ctx.clone(), auuid.clone(), *slot, st.clone()))
                                .collect()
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
                        for (ctx, auuid, slot, settings) in replay {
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
                                        "state": 0,
                                        "isInMultiAction": false
                                    }
                                })
                                .to_string(),
                            );
                        }
                    }
                }
                "registerPropertyInspector" => {
                    if let Some(uuid) = v.get("uuid").and_then(|u| u.as_str()) {
                        registered_pi = Some(uuid.to_string());
                        self.inner.write().pi_sockets.insert(uuid.to_string(), tx.clone());
                        // Notify the plugin that its Property Inspector appeared (required by SDK v2/v3!)
                        if let Some((puuid, auuid)) = self.inner.read().context_plugin.get(uuid).cloned() {
                            if let Some(ptx) = self.inner.read().plugin_sockets.get(&puuid) {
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
                    let resolved = raw_img.and_then(|s| {
                        if s.starts_with("data:") {
                            Some(s.to_string())
                        } else {
                            // Resolve relative path inside .sdPlugin/ (SDK v3 feature!)
                            let puuid = registered_plugin.clone().or_else(|| {
                                self.inner.read().context_plugin.get(&ctx).map(|(p, _)| p.clone())
                            })?;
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
                            None
                        }
                    });
                    {
                        let mut inner = self.inner.write();
                        inner.context_visuals.entry(ctx.clone()).or_default().image_data_url = resolved;
                    }
                    self.emit_visual_change(&ctx);
                }
                "setTitle" => {
                    let title = v.pointer("/payload/title").and_then(|x| x.as_str()).map(|s| s.to_string());
                    {
                        let mut inner = self.inner.write();
                        inner.context_visuals.entry(ctx.clone()).or_default().title = title;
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
                        let (puuid_opt, auuid_opt, slot_opt) = {
                            let mut inner = self.inner.write();
                            inner.context_visuals.entry(ctx.clone()).or_default().settings = payload.clone();
                            let pair = inner.context_plugin.get(&ctx).cloned();
                            let slot = inner.active_appear.get(&ctx).map(|(_, _, s, _)| *s);
                            if let Some(entry) = inner.active_appear.get_mut(&ctx) {
                                entry.3 = payload.clone();
                            }
                            (pair.as_ref().map(|p| p.0.clone()), pair.map(|p| p.1), slot)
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
                                "settings": payload
                            }
                        })
                        .to_string();
                        if let Some(puuid) = puuid_opt {
                            if let Some(ptx) = self.inner.read().plugin_sockets.get(&puuid) {
                                let _ = ptx.send(notice.clone());
                            }
                        }
                        if let Some(pitx) = self.inner.read().pi_sockets.get(&ctx) {
                            let _ = pitx.send(notice);
                        }
                    }
                }
                "getSettings" => {
                    let (settings, auuid_opt, slot_opt) = {
                        let inner = self.inner.read();
                        let s = inner
                            .context_visuals
                            .get(&ctx)
                            .map(|cv| cv.settings.clone())
                            .unwrap_or_else(|| json!({}));
                        let a = inner.context_plugin.get(&ctx).map(|(_, a)| a.clone());
                        let sl = inner.active_appear.get(&ctx).map(|(_, _, sl, _)| *sl);
                        (s, a, sl)
                    };
                    let col = slot_opt.unwrap_or(0) % 5;
                    let row = slot_opt.unwrap_or(0) / 5;
                    let _ = tx.send(
                        json!({
                            "action": auuid_opt.unwrap_or_default(),
                            "event": "didReceiveSettings",
                            "context": ctx,
                            "device": "vision01-355499441494",
                            "payload": {
                                "controller": "Keypad",
                                "coordinates": { "column": col, "row": row },
                                "isInMultiAction": false,
                                "settings": settings
                            }
                        })
                        .to_string(),
                    );
                }
                "setGlobalSettings" => {
                    if let Some(payload) = v.get("payload") {
                        let key = registered_plugin
                            .clone()
                            .or_else(|| {
                                self.inner
                                    .read()
                                    .context_plugin
                                    .get(&ctx)
                                    .map(|(puuid, _)| puuid.clone())
                            })
                            .unwrap_or(ctx.clone());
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
                                        .unwrap_or(*c == &ctx)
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
                    let key = registered_plugin
                        .clone()
                        .or_else(|| {
                            self.inner
                                .read()
                                .context_plugin
                                .get(&ctx)
                                .map(|(puuid, _)| puuid.clone())
                        })
                        .unwrap_or(ctx.clone());
                    let gs = self
                        .inner
                        .read()
                        .global_settings
                        .get(&key)
                        .cloned()
                        .unwrap_or_else(|| json!({}));
                    let _ = tx.send(
                        json!({
                            "event": "didReceiveGlobalSettings",
                            "payload": { "settings": gs }
                        })
                        .to_string(),
                    );
                }
                "sendToPlugin" => {
                    if let Some((puuid, auuid)) = self.inner.read().context_plugin.get(&ctx).cloned() {
                        if let Some(ptx) = self.inner.read().plugin_sockets.get(&puuid) {
                            let _ = ptx.send(
                                json!({
                                    "action": auuid,
                                    "event": "sendToPlugin",
                                    "context": ctx,
                                    "device": "vision01-355499441494",
                                    "payload": v.get("payload").cloned().unwrap_or_else(|| json!({}))
                                })
                                .to_string(),
                            );
                        }
                    }
                }
                "sendToPropertyInspector" => {
                    if let Some(pitx) = self.inner.read().pi_sockets.get(&ctx) {
                        let _ = pitx.send(txt.to_string());
                    }
                }
                "showOk" => {
                    info!("[SD-Plugin] showOk em {ctx}");
                }
                "showAlert" => {
                    warn!("[SD-Plugin] showAlert em {ctx}");
                }
                "openUrl" => {
                    if let Some(url) = v.pointer("/payload/url").and_then(|u| u.as_str()) {
                        info!("[SD-Plugin] openUrl: {url}");
                        let _ = Command::new("xdg-open").arg(url).spawn();
                    }
                }
                "logMessage" => {
                    if let Some(m) = v.pointer("/payload/message").and_then(|u| u.as_str()) {
                        info!("[SD-Plugin] {m}");
                    }
                }
                other => {
                    if !other.is_empty() {
                        info!("[SD-Plugin] evento não tratado: {other}");
                    }
                }
            }
        }

        if let Some(uuid) = registered_plugin {
            self.inner.write().plugin_sockets.remove(&uuid);
        }
        if let Some(uuid) = registered_pi {
            self.inner.write().pi_sockets.remove(&uuid);
            // Notify plugin that its Property Inspector closed (SDK v2/v3!)
            if let Some((puuid, auuid)) = self.inner.read().context_plugin.get(&uuid).cloned() {
                if let Some(ptx) = self.inner.read().plugin_sockets.get(&puuid) {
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
        writer.abort();
    }

    fn emit_visual_change(&self, context: &str) {
        if let Some(tx) = self.on_visual_change.read().as_ref() {
            let _ = tx.send(context.to_string());
        }
    }
}
