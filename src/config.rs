use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionConfig {
    None,
    Shell {
        command: String,
    },
    OpenUrl {
        url: String,
    },
    TypeText {
        text: String,
    },
    LockScreen,
    Timer {
        seconds: u32,
    },
    AgentAction {
        op: String, // "clear_tray" | "ping" | "open_orca"
        #[serde(default)]
        agent: String,
    },
    Hotkey {
        keys: String,
    },
    Http {
        url: String,
        #[serde(default = "default_get")]
        method: String,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        headers: HashMap<String, String>,
    },
    Audio {
        op: String, // vol_up, vol_down, mute, media_play, media_next, media_prev
    },
    Docker {
        op: String, // restart, start, stop, toggle
        container: String,
    },
    Obs {
        host: String,
        #[serde(default)]
        password: Option<String>,
        request: String, // ToggleRecord, ToggleStream, SetCurrentProgramScene
        #[serde(default)]
        scene: Option<String>,
    },
    Brightness {
        delta: i8,
    },
    SwitchPage {
        page: usize,
    },
    NextPage,
    PrevPage,
    OpenFolder {
        folder_id: String,
    },
    FolderBack,
    SwitchProfile {
        profile: String,
    },
    Multi {
        steps: Vec<MultiStep>,
    },
    StreamDeckPlugin {
        plugin_uuid: String,
        action_uuid: String,
        context: String,
        #[serde(default)]
        settings: serde_json::Value,
    },
}

fn default_get() -> String {
    "GET".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiStep {
    pub action: Box<ActionConfig>,
    #[serde(default)]
    pub delay_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WidgetConfig {
    None,
    Clock,
    Cpu,
    Ram,
    Temp,
    Gpu,
    Disk,
    Network,
    Timer,
    AgentStatus {
        #[serde(default)]
        agent: String,
    },
    AudioVolume,
    MediaNowPlaying,
    DockerStatus,
    MultiPcStatus,
    HttpMetric {
        url: String,
        #[serde(default)]
        json_path: Option<String>,
        #[serde(default)]
        unit: String,
    },
    RemoteMetric {
        peer: String,
        metric: String, // cpu, ram, temp
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyConfig {
    pub slot: u8, // 0..14 main keys, 15..17 side display
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub sublabel: String,
    #[serde(default = "default_bg")]
    pub bg_color: String,
    #[serde(default = "default_fg")]
    pub fg_color: String,
    #[serde(default = "default_accent")]
    pub accent_color: String,
    #[serde(default)]
    pub icon_name: Option<String>,
    #[serde(default)]
    pub icon_data_url: Option<String>,
    #[serde(default)]
    pub gif_path: Option<String>,
    #[serde(default = "default_target")]
    pub target: String, // "local" or remote peer name
    #[serde(default = "default_action")]
    pub action: ActionConfig,
    #[serde(default = "default_widget")]
    pub widget: WidgetConfig,
}

fn default_bg() -> String { "#141824".into() }
fn default_fg() -> String { "#F8FAFC".into() }
fn default_accent() -> String { "#6366F1".into() }
fn default_target() -> String { "local".into() }
fn default_action() -> ActionConfig { ActionConfig::None }
fn default_widget() -> WidgetConfig { WidgetConfig::None }

impl KeyConfig {
    pub fn empty(slot: u8) -> Self {
        Self {
            slot,
            label: String::new(),
            sublabel: String::new(),
            bg_color: default_bg(),
            fg_color: default_fg(),
            accent_color: default_accent(),
            icon_name: None,
            icon_data_url: None,
            gif_path: None,
            target: default_target(),
            action: ActionConfig::None,
            widget: WidgetConfig::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageConfig {
    pub name: String,
    pub keys: Vec<KeyConfig>, // 18 slots
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub name: String,
    #[serde(default)]
    pub match_window: Option<String>, // regex/substring for auto-switch by active window
    pub pages: Vec<PageConfig>,
    #[serde(default)]
    pub folders: HashMap<String, PageConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideAgent {
    pub id: String,
    pub name: String,
    #[serde(default = "default_shape")]
    pub shape: String, // "square" | "triangle" | "circle"
    #[serde(default = "default_agent_color")]
    pub color: String,
    /// Manual agent activation (pin); real activity (process/notification) is detected live.
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub badge_count: u32,
}

fn default_shape() -> String { "square".into() }
fn default_agent_color() -> String { "#F59E0B".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideScreenConfig {
    /// Schema version for one-time migrations of persisted dock configs.
    #[serde(default)]
    pub version: u32,
    #[serde(default = "default_true")]
    pub show_clock: bool,
    #[serde(default = "default_true")]
    pub show_agents: bool,
    #[serde(default = "default_true")]
    pub show_notifications: bool,
    #[serde(default = "default_true")]
    pub show_stats: bool,
    #[serde(default = "default_side_agents")]
    pub agents: Vec<SideAgent>,
}

fn default_t3_agent() -> SideAgent {
    SideAgent {
        id: "t3code".into(),
        name: "T3 Code".into(),
        shape: "diamond".into(),
        color: "#A78BFA".into(),
        active: false,
        badge_count: 0,
    }
}

fn default_side_agents() -> Vec<SideAgent> {
    vec![
        SideAgent {
            id: "orca".into(),
            name: "Orca".into(),
            shape: "square".into(),
            color: "#F59E0B".into(),
            active: false,
            badge_count: 0,
        },
        SideAgent {
            id: "openbot".into(),
            name: "OpenBot".into(),
            shape: "triangle".into(),
            color: "#EF4444".into(),
            active: false,
            badge_count: 0,
        },
        default_t3_agent(),
        SideAgent {
            id: "tasks".into(),
            name: "Tasks".into(),
            shape: "circle".into(),
            color: "#2DD4BF".into(),
            active: false,
            badge_count: 0,
        },
    ]
}

impl SideScreenConfig {
    /// Adds the T3 Code default agent to configs created before T3 integration.
    pub fn normalize(&mut self) {
        if self.version < 1 {
            let has_t3 = self.agents.iter().any(|a| {
                let k = format!("{} {}", a.id, a.name).to_lowercase();
                k.contains("t3")
            });
            if !has_t3 {
                let pos = self
                    .agents
                    .iter()
                    .position(|a| a.id.eq_ignore_ascii_case("openbot"))
                    .map(|i| i + 1)
                    .unwrap_or(self.agents.len());
                self.agents.insert(pos, default_t3_agent());
            }
            self.version = 1;
        }
    }
}

impl Default for SideScreenConfig {
    fn default() -> Self {
        Self {
            version: 1,
            show_clock: true,
            show_agents: true,
            show_notifications: true,
            show_stats: true,
            agents: default_side_agents(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub brightness: u8,
    pub active_profile: String,
    pub active_page: usize,
    pub bridge_token: String,
    pub canvas_preset: String, // "off", "aurora", "plasma", "matrix", "custom"
    #[serde(default)]
    pub canvas_image_b64: Option<String>,
    #[serde(default = "default_side_mode")]
    pub side_screen_mode: String, // "widgets" | "tray" | "full_image"
    #[serde(default)]
    pub side_config: SideScreenConfig,
    #[serde(default)]
    pub auto_switch_window: bool,
    /// Capture real desktop notifications from the session D-Bus (read-only monitor).
    #[serde(default = "default_true")]
    pub capture_desktop_notifications: bool,
    #[serde(default = "default_transition_effect")]
    pub transition_effect: String, // "wave" | "instant"
    #[serde(default = "default_transition_ms")]
    pub transition_ms: u16,
    #[serde(default = "default_true")]
    pub press_glow: bool,
    pub profiles: Vec<ProfileConfig>,
}

fn default_side_mode() -> String {
    "tray".into()
}
fn default_transition_effect() -> String {
    "wave".into()
}
fn default_transition_ms() -> u16 {
    260
}
fn default_true() -> bool {
    true
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("visiondeck")
    }

    pub fn data_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("visiondeck")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn load_or_default() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
                let before = cfg.side_config.version;
                cfg.side_config.normalize();
                if cfg.side_config.version != before {
                    let _ = cfg.save();
                }
                return cfg;
            }
        }
        let cfg = Self::default_config();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<()> {
        let dir = Self::config_dir();
        std::fs::create_dir_all(&dir)?;
        let raw = serde_json::to_string_pretty(self)?;
        std::fs::write(Self::config_path(), raw)?;
        Ok(())
    }

    pub fn active_profile_ref(&self) -> Option<&ProfileConfig> {
        self.profiles
            .iter()
            .find(|p| p.name == self.active_profile)
            .or_else(|| self.profiles.first())
    }

    pub fn active_profile_mut(&mut self) -> Option<&mut ProfileConfig> {
        let idx = self
            .profiles
            .iter()
            .position(|p| p.name == self.active_profile)
            .unwrap_or(0);
        self.profiles.get_mut(idx)
    }

    pub fn active_page_mut(&mut self) -> Option<&mut PageConfig> {
        let page_idx = self.active_page;
        let prof = self.active_profile_mut()?;
        if page_idx < prof.pages.len() {
            Some(&mut prof.pages[page_idx])
        } else {
            prof.pages.first_mut()
        }
    }

    pub fn active_page_ref(&self) -> Option<&PageConfig> {
        let prof = self.active_profile_ref()?;
        prof.pages.get(self.active_page).or_else(|| prof.pages.first())
    }

    pub fn make_folder_page(name: &str) -> PageConfig {
        let mut keys: Vec<KeyConfig> = (0..18).map(KeyConfig::empty).collect();
        keys[0] = KeyConfig {
            slot: 0,
            label: "BACK".into(),
            sublabel: "".into(),
            bg_color: "#1B1630".into(),
            fg_color: "#F8FAFC".into(),
            accent_color: "#A855F7".into(),
            icon_name: Some("arrow-left".into()),
            action: ActionConfig::FolderBack,
            ..KeyConfig::empty(0)
        };
        PageConfig {
            name: name.to_string(),
            keys,
        }
    }

    pub fn default_config() -> Self {
        let mut keys: Vec<KeyConfig> = (0..18).map(KeyConfig::empty).collect();

        // Row 0: Media & Audio (with crisp vector icons!)
        keys[0] = KeyConfig {
            slot: 0, label: "VOL -".into(), sublabel: "".into(),
            bg_color: "#161B2E".into(), fg_color: "#F8FAFC".into(), accent_color: "#38BDF8".into(),
            icon_name: Some("volume-1".into()),
            action: ActionConfig::Audio { op: "vol_down".into() },
            ..KeyConfig::empty(0)
        };
        keys[1] = KeyConfig {
            slot: 1, label: "AUDIO".into(), sublabel: "".into(),
            bg_color: "#221528".into(), fg_color: "#F8FAFC".into(), accent_color: "#F43F5E".into(),
            icon_name: Some("volume-x".into()),
            action: ActionConfig::Audio { op: "mute".into() },
            widget: WidgetConfig::AudioVolume,
            ..KeyConfig::empty(1)
        };
        keys[2] = KeyConfig {
            slot: 2, label: "VOL +".into(), sublabel: "".into(),
            bg_color: "#161B2E".into(), fg_color: "#F8FAFC".into(), accent_color: "#38BDF8".into(),
            icon_name: Some("volume-2".into()),
            action: ActionConfig::Audio { op: "vol_up".into() },
            ..KeyConfig::empty(2)
        };
        keys[3] = KeyConfig {
            slot: 3, label: "PLAY".into(), sublabel: "".into(),
            bg_color: "#11241E".into(), fg_color: "#F8FAFC".into(), accent_color: "#10B981".into(),
            icon_name: Some("play".into()),
            action: ActionConfig::Audio { op: "media_play".into() },
            widget: WidgetConfig::MediaNowPlaying,
            ..KeyConfig::empty(3)
        };
        keys[4] = KeyConfig {
            slot: 4, label: "NEXT".into(), sublabel: "".into(),
            bg_color: "#11241E".into(), fg_color: "#F8FAFC".into(), accent_color: "#10B981".into(),
            icon_name: Some("skip-forward".into()),
            action: ActionConfig::Audio { op: "media_next".into() },
            ..KeyConfig::empty(4)
        };

        // Row 1: Live Dev / System Widgets + Folder
        keys[5] = KeyConfig {
            slot: 5, label: "TEMP".into(), sublabel: "".into(),
            bg_color: "#241914".into(), fg_color: "#F8FAFC".into(), accent_color: "#F59E0B".into(),
            icon_name: Some("thermometer".into()),
            widget: WidgetConfig::Temp,
            ..KeyConfig::empty(5)
        };
        keys[6] = KeyConfig {
            slot: 6, label: "DOCKER".into(), sublabel: "".into(),
            bg_color: "#0F2233".into(), fg_color: "#F8FAFC".into(), accent_color: "#0EA5E9".into(),
            icon_name: Some("box".into()),
            widget: WidgetConfig::DockerStatus,
            action: ActionConfig::Shell { command: "docker ps --format '{{.Names}}' | head -3".into() },
            ..KeyConfig::empty(6)
        };
        keys[7] = KeyConfig {
            slot: 7, label: "TERM".into(), sublabel: "".into(),
            bg_color: "#1B1630".into(), fg_color: "#F8FAFC".into(), accent_color: "#8B5CF6".into(),
            icon_name: Some("terminal".into()),
            action: ActionConfig::Shell { command: "kgx || gnome-terminal || alacritty || kitty &".into() },
            ..KeyConfig::empty(7)
        };
        keys[8] = KeyConfig {
            slot: 8, label: "MULTI-PC".into(), sublabel: "".into(),
            bg_color: "#14242B".into(), fg_color: "#F8FAFC".into(), accent_color: "#06B6D4".into(),
            icon_name: Some("network".into()),
            widget: WidgetConfig::MultiPcStatus,
            ..KeyConfig::empty(8)
        };
        keys[9] = KeyConfig {
            slot: 9, label: "APPS".into(), sublabel: "FOLDER".into(),
            bg_color: "#241B0F".into(), fg_color: "#F8FAFC".into(), accent_color: "#F59E0B".into(),
            icon_name: Some("folder".into()),
            action: ActionConfig::OpenFolder { folder_id: "apps".into() },
            ..KeyConfig::empty(9)
        };

        // Row 2: Deck Controls
        keys[10] = KeyConfig {
            slot: 10, label: "BRIGHT -".into(), sublabel: "".into(),
            bg_color: "#1E1E28".into(), fg_color: "#F8FAFC".into(), accent_color: "#94A3B8".into(),
            icon_name: Some("moon".into()),
            action: ActionConfig::Brightness { delta: -20 },
            ..KeyConfig::empty(10)
        };
        keys[11] = KeyConfig {
            slot: 11, label: "BRIGHT +".into(), sublabel: "".into(),
            bg_color: "#1E1E28".into(), fg_color: "#F8FAFC".into(), accent_color: "#FACC15".into(),
            icon_name: Some("sun".into()),
            action: ActionConfig::Brightness { delta: 20 },
            ..KeyConfig::empty(11)
        };
        keys[12] = KeyConfig {
            slot: 12, label: "OBS REC".into(), sublabel: "".into(),
            bg_color: "#26121A".into(), fg_color: "#F8FAFC".into(), accent_color: "#F43F5E".into(),
            icon_name: Some("video".into()),
            action: ActionConfig::Obs { host: "127.0.0.1:4455".into(), password: None, request: "ToggleRecord".into(), scene: None },
            ..KeyConfig::empty(12)
        };
        keys[13] = KeyConfig {
            slot: 13, label: "PANEL".into(), sublabel: "".into(),
            bg_color: "#142033".into(), fg_color: "#F8FAFC".into(), accent_color: "#60A5FA".into(),
            icon_name: Some("globe".into()),
            action: ActionConfig::Shell { command: "xdg-open http://127.0.0.1:57111 &".into() },
            ..KeyConfig::empty(13)
        };
        keys[14] = KeyConfig {
            slot: 14, label: "PAGE >".into(), sublabel: "".into(),
            bg_color: "#181C2F".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            icon_name: Some("arrow-right".into()),
            action: ActionConfig::NextPage,
            ..KeyConfig::empty(14)
        };

        // Side display (15, 16, 17): Live Clock, CPU, RAM!
        keys[15] = KeyConfig {
            slot: 15, label: "TIME".into(), sublabel: "".into(),
            bg_color: "#0C1020".into(), fg_color: "#F8FAFC".into(), accent_color: "#38BDF8".into(),
            widget: WidgetConfig::Clock,
            ..KeyConfig::empty(15)
        };
        keys[16] = KeyConfig {
            slot: 16, label: "CPU".into(), sublabel: "".into(),
            bg_color: "#0C1020".into(), fg_color: "#F8FAFC".into(), accent_color: "#10B981".into(),
            widget: WidgetConfig::Cpu,
            ..KeyConfig::empty(16)
        };
        keys[17] = KeyConfig {
            slot: 17, label: "RAM".into(), sublabel: "".into(),
            bg_color: "#0C1020".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            widget: WidgetConfig::Ram,
            ..KeyConfig::empty(17)
        };

        // Page 2 (template for plugins / Multi-PC / custom macros)
        let mut keys2: Vec<KeyConfig> = (0..18).map(KeyConfig::empty).collect();
        keys2[10] = KeyConfig {
            slot: 10, label: "< PAGE".into(), sublabel: "".into(),
            bg_color: "#181C2F".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            icon_name: Some("arrow-left".into()),
            action: ActionConfig::PrevPage,
            ..KeyConfig::empty(10)
        };
        keys2[15] = keys[15].clone();
        keys2[16] = keys[16].clone();
        keys2[17] = keys[17].clone();

        // Sample Folder "apps"
        let mut apps_folder = Self::make_folder_page("Apps & Stream");
        apps_folder.keys[1] = KeyConfig {
            slot: 1, label: "SPOTIFY".into(), sublabel: "".into(),
            bg_color: "#0F2418".into(), fg_color: "#F8FAFC".into(), accent_color: "#1DB954".into(),
            icon_name: Some("music".into()),
            action: ActionConfig::Shell { command: "spotify &".into() },
            ..KeyConfig::empty(1)
        };
        apps_folder.keys[2] = KeyConfig {
            slot: 2, label: "OBS REC".into(), sublabel: "".into(),
            bg_color: "#26121A".into(), fg_color: "#F8FAFC".into(), accent_color: "#F43F5E".into(),
            icon_name: Some("video".into()),
            action: ActionConfig::Obs { host: "127.0.0.1:4455".into(), password: None, request: "ToggleRecord".into(), scene: None },
            ..KeyConfig::empty(2)
        };
        apps_folder.keys[3] = KeyConfig {
            slot: 3, label: "HOME".into(), sublabel: "".into(),
            bg_color: "#132230".into(), fg_color: "#F8FAFC".into(), accent_color: "#38BDF8".into(),
            icon_name: Some("home".into()),
            action: ActionConfig::Http { url: "http://localhost:8123/api/webhook/visiondeck".into(), method: "POST".into(), body: None, headers: HashMap::new() },
            ..KeyConfig::empty(3)
        };
        apps_folder.keys[15] = keys[15].clone();
        apps_folder.keys[16] = keys[16].clone();
        apps_folder.keys[17] = keys[17].clone();

        let mut folders = HashMap::new();
        folders.insert("apps".into(), apps_folder);

        Self {
            brightness: 100,
            active_profile: "Default".into(),
            active_page: 0,
            bridge_token: uuid::Uuid::new_v4().to_string()[..8].to_string(),
            canvas_preset: "off".into(),
            canvas_image_b64: None,
            side_screen_mode: "tray".into(),
            side_config: SideScreenConfig::default(),
            auto_switch_window: false,
            capture_desktop_notifications: true,
            transition_effect: default_transition_effect(),
            transition_ms: default_transition_ms(),
            press_glow: true,
            profiles: vec![ProfileConfig {
                name: "Default".into(),
                match_window: None,
                pages: vec![
                    PageConfig { name: "Main".into(), keys },
                    PageConfig { name: "Plugins & Multi-PC".into(), keys: keys2 },
                ],
                folders,
            }],
        }
    }
}
