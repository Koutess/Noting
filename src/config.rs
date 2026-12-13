use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone)]
pub struct ThemeConfig {
    pub is_dark: bool,
    pub accent: [u8; 3],
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            is_dark: true,
            accent: [0x6C, 0x5C, 0xE7],
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub theme: ThemeConfig,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default)]
    pub word_wrap: bool,
    #[serde(default = "yes")]
    pub show_line_numbers: bool,
    #[serde(default = "yes")]
    pub auto_indent: bool,
    #[serde(default)]
    pub typewriter_mode: bool,
    #[serde(default)]
    pub show_whitespace: bool,
    #[serde(default)]
    pub recent: Vec<PathBuf>,
}

fn default_font_size() -> f32 {
    14.5
}
fn yes() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemeConfig::default(),
            font_size: 14.5,
            word_wrap: true,
            show_line_numbers: true,
            auto_indent: true,
            typewriter_mode: false,
            show_whitespace: false,
            recent: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct SessionTab {
    pub path: Option<PathBuf>,
    pub content: String,
    pub title: String,
    pub dirty: bool,
    #[serde(default)]
    pub bookmarks: Vec<usize>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Session {
    pub tabs: Vec<SessionTab>,
    pub active: usize,
}

pub fn data_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().unwrap_or(Path::new("."));
    if dir.join("portable.txt").exists() {
        dir.join("data")
    } else {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("noting")
    }
}

pub fn load_config() -> Config {
    fs::read_to_string(data_dir().join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &Config) {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(
        dir.join("config.json"),
        serde_json::to_string_pretty(cfg).unwrap_or_default(),
    );
}

pub fn load_session() -> Option<Session> {
    fs::read_to_string(data_dir().join("session.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

pub fn save_session(s: &Session) {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(
        dir.join("session.json"),
        serde_json::to_string_pretty(s).unwrap_or_default(),
    );
}

pub fn add_recent(cfg: &mut Config, path: &Path) {
    cfg.recent.retain(|p| p != path);
    cfg.recent.insert(0, path.to_path_buf());
    cfg.recent.truncate(8);
}
