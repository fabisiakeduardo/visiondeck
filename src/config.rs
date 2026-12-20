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
    SwitchProfile {
        profile: String,
    },
    CanvasToggle {
        preset: String, // off, aurora, matrix, plasma, image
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
    #[serde(default)]
    pub auto_switch_window: bool,
    pub profiles: Vec<ProfileConfig>,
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
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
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

    pub fn active_page_mut(&mut self) -> Option<&mut PageConfig> {
        let prof_idx = self
            .profiles
            .iter()
            .position(|p| p.name == self.active_profile)
            .unwrap_or(0);
        let page_idx = self.active_page;
        let prof = self.profiles.get_mut(prof_idx)?;
        if page_idx < prof.pages.len() {
            Some(&mut prof.pages[page_idx])
        } else {
            prof.pages.first_mut()
        }
    }

    pub fn active_page_ref(&self) -> Option<&PageConfig> {
        let prof = self.profiles.iter().find(|p| p.name == self.active_profile)
            .or_else(|| self.profiles.first())?;
        prof.pages.get(self.active_page).or_else(|| prof.pages.first())
    }

    pub fn default_config() -> Self {
        let mut keys: Vec<KeyConfig> = (0..18).map(KeyConfig::empty).collect();

        // Row 0: Media & Audio
        keys[0] = KeyConfig {
            slot: 0, label: "VOL -".into(), sublabel: "AUDIO".into(),
            bg_color: "#161B2E".into(), fg_color: "#F8FAFC".into(), accent_color: "#38BDF8".into(),
            action: ActionConfig::Audio { op: "vol_down".into() },
            ..KeyConfig::empty(0)
        };
        keys[1] = KeyConfig {
            slot: 1, label: "MUTE".into(), sublabel: "PIPEWIRE".into(),
            bg_color: "#221528".into(), fg_color: "#F8FAFC".into(), accent_color: "#F43F5E".into(),
            action: ActionConfig::Audio { op: "mute".into() },
            widget: WidgetConfig::AudioVolume,
            ..KeyConfig::empty(1)
        };
        keys[2] = KeyConfig {
            slot: 2, label: "VOL +".into(), sublabel: "AUDIO".into(),
            bg_color: "#161B2E".into(), fg_color: "#F8FAFC".into(), accent_color: "#38BDF8".into(),
            action: ActionConfig::Audio { op: "vol_up".into() },
            ..KeyConfig::empty(2)
        };
        keys[3] = KeyConfig {
            slot: 3, label: "PLAY".into(), sublabel: "MEDIA".into(),
            bg_color: "#11241E".into(), fg_color: "#F8FAFC".into(), accent_color: "#10B981".into(),
            action: ActionConfig::Audio { op: "media_play".into() },
            widget: WidgetConfig::MediaNowPlaying,
            ..KeyConfig::empty(3)
        };
        keys[4] = KeyConfig {
            slot: 4, label: "NEXT".into(), sublabel: "TRACK".into(),
            bg_color: "#11241E".into(), fg_color: "#F8FAFC".into(), accent_color: "#10B981".into(),
            action: ActionConfig::Audio { op: "media_next".into() },
            ..KeyConfig::empty(4)
        };

        // Row 1: Live Dev / System Widgets
        keys[5] = KeyConfig {
            slot: 5, label: "TEMP".into(), sublabel: "SENSORS".into(),
            bg_color: "#241914".into(), fg_color: "#F8FAFC".into(), accent_color: "#F59E0B".into(),
            widget: WidgetConfig::Temp,
            ..KeyConfig::empty(5)
        };
        keys[6] = KeyConfig {
            slot: 6, label: "DOCKER".into(), sublabel: "CONTAINERS".into(),
            bg_color: "#0F2233".into(), fg_color: "#F8FAFC".into(), accent_color: "#0EA5E9".into(),
            widget: WidgetConfig::DockerStatus,
            action: ActionConfig::Shell { command: "docker ps --format '{{.Names}}' | head -3".into() },
            ..KeyConfig::empty(6)
        };
        keys[7] = KeyConfig {
            slot: 7, label: "TERM".into(), sublabel: "SHELL".into(),
            bg_color: "#1B1630".into(), fg_color: "#F8FAFC".into(), accent_color: "#8B5CF6".into(),
            action: ActionConfig::Shell { command: "kgx || gnome-terminal || alacritty || kitty &".into() },
            ..KeyConfig::empty(7)
        };
        keys[8] = KeyConfig {
            slot: 8, label: "MULTI-PC".into(), sublabel: "BRIDGE".into(),
            bg_color: "#14242B".into(), fg_color: "#F8FAFC".into(), accent_color: "#06B6D4".into(),
            widget: WidgetConfig::MultiPcStatus,
            ..KeyConfig::empty(8)
        };
        keys[9] = KeyConfig {
            slot: 9, label: "AURORA".into(), sublabel: "CANVAS".into(),
            bg_color: "#231433".into(), fg_color: "#F8FAFC".into(), accent_color: "#EC4899".into(),
            action: ActionConfig::CanvasToggle { preset: "aurora".into() },
            ..KeyConfig::empty(9)
        };

        // Row 2: Deck Controls
        keys[10] = KeyConfig {
            slot: 10, label: "BRILHO -".into(), sublabel: "DECK".into(),
            bg_color: "#1E1E28".into(), fg_color: "#F8FAFC".into(), accent_color: "#94A3B8".into(),
            action: ActionConfig::Brightness { delta: -20 },
            ..KeyConfig::empty(10)
        };
        keys[11] = KeyConfig {
            slot: 11, label: "BRILHO +".into(), sublabel: "DECK".into(),
            bg_color: "#1E1E28".into(), fg_color: "#F8FAFC".into(), accent_color: "#FACC15".into(),
            action: ActionConfig::Brightness { delta: 20 },
            ..KeyConfig::empty(11)
        };
        keys[12] = KeyConfig {
            slot: 12, label: "PLASMA".into(), sublabel: "FX".into(),
            bg_color: "#2B1426".into(), fg_color: "#F8FAFC".into(), accent_color: "#F472B6".into(),
            action: ActionConfig::CanvasToggle { preset: "plasma".into() },
            ..KeyConfig::empty(12)
        };
        keys[13] = KeyConfig {
            slot: 13, label: "UI WEB".into(), sublabel: "OPEN".into(),
            bg_color: "#142033".into(), fg_color: "#F8FAFC".into(), accent_color: "#60A5FA".into(),
            action: ActionConfig::Shell { command: "xdg-open http://127.0.0.1:57111 &".into() },
            ..KeyConfig::empty(13)
        };
        keys[14] = KeyConfig {
            slot: 14, label: "PAG 2 >".into(), sublabel: "SWITCH".into(),
            bg_color: "#181C2F".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            action: ActionConfig::SwitchPage { page: 1 },
            ..KeyConfig::empty(14)
        };

        // Side display (15, 16, 17): Live Clock, CPU, RAM!
        keys[15] = KeyConfig {
            slot: 15, label: "HORA".into(), sublabel: "".into(),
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
            slot: 10, label: "< PAG 1".into(), sublabel: "VOLTAR".into(),
            bg_color: "#181C2F".into(), fg_color: "#F8FAFC".into(), accent_color: "#A855F7".into(),
            action: ActionConfig::SwitchPage { page: 0 },
            ..KeyConfig::empty(10)
        };
        keys2[15] = keys[15].clone();
        keys2[16] = keys[16].clone();
        keys2[17] = keys[17].clone();

        Self {
            brightness: 100,
            active_profile: "Default".into(),
            active_page: 0,
            bridge_token: uuid::Uuid::new_v4().to_string()[..8].to_string(),
            canvas_preset: "off".into(),
            canvas_image_b64: None,
            auto_switch_window: false,
            profiles: vec![ProfileConfig {
                name: "Default".into(),
                match_window: None,
                pages: vec![
                    PageConfig { name: "Principal".into(), keys },
                    PageConfig { name: "Plugins & Multi-PC".into(), keys: keys2 },
                ],
            }],
        }
    }
}
