//! Persistent settings, account storage and asset discovery.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP_NAME: &str = "MCRustium";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_REDIRECT_URI: &str = "http://127.0.0.1:39271/oauth/ely";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home = 0,
    Play = 1,
    Account = 2,
    Settings = 3,
    About = 4,
}

pub const NAV: [(rust_glass::Icon, &str); 5] = [
    (rust_glass::Icon::Home, "Home"),
    (rust_glass::Icon::Play, "Play"),
    (rust_glass::Icon::User, "Account"),
    (rust_glass::Icon::Gear, "Settings"),
    (rust_glass::Icon::Info, "About"),
];

pub const PAGE_COUNT: usize = 5;

impl Page {
    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Page::Play,
            2 => Page::Account,
            3 => Page::Settings,
            4 => Page::About,
            _ => Page::Home,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub resources_dir: String,
    pub game_dir: String,
    pub render_distance: f32,
    pub width: f32,
    pub height: f32,
    pub window_preset: usize,
    pub fullscreen: bool,
    pub world_name: String,
    pub seed: String,
    pub server_addr: String,
    pub redirect_uri: String,
    pub prepare_minecraft_dir: String,
    pub prepare_server_jar: String,
    pub prepare_java_home: String,
    pub prepare_prism_dir: String,
    pub glass_tint: f32,
    pub reduce_transparency: bool,
    pub reduce_motion: bool,
    pub increase_contrast: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            resources_dir: String::new(),
            game_dir: data_dir().join("game").to_string_lossy().into_owned(),
            render_distance: 12.0,
            width: 1280.0,
            height: 720.0,
            window_preset: 0,
            fullscreen: false,
            world_name: "New World".into(),
            seed: String::new(),
            server_addr: String::new(),
            redirect_uri: DEFAULT_REDIRECT_URI.into(),
            prepare_minecraft_dir: String::new(),
            prepare_server_jar: String::new(),
            prepare_java_home: String::new(),
            prepare_prism_dir: String::new(),
            glass_tint: 0.22,
            reduce_transparency: false,
            reduce_motion: false,
            increase_contrast: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Account {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at: u64,
    #[serde(default)]
    pub profile_link: Option<String>,
}

impl Account {
    pub fn expired(&self) -> bool {
        self.expires_at != 0 && self.expires_at <= now_secs() + 90
    }

    pub fn remaining_label(&self) -> String {
        if self.expires_at == 0 {
            return "session active".into();
        }
        let now = now_secs();
        if self.expires_at <= now {
            return "session expired".into();
        }
        let mins = (self.expires_at - now) / 60;
        if mins >= 120 {
            format!("session valid for {}h {}m", mins / 60, mins % 60)
        } else {
            format!("session valid for {mins}m")
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub account: Option<Account>,
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `%APPDATA%\MCRustium` on Windows, `~/.config/MCRustium` elsewhere.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MCRUSTIUM_HOME") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::var_os("APPDATA") {
        return PathBuf::from(dir).join(APP_NAME);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join(APP_NAME);
    }
    PathBuf::from(".mcrustium")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        let mut config: Config = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        if config.settings.redirect_uri.trim().is_empty() {
            config.settings.redirect_uri = DEFAULT_REDIRECT_URI.into();
        }
        if config.settings.game_dir.trim().is_empty() {
            config.settings.game_dir = data_dir().join("game").to_string_lossy().into_owned();
        }
        config.settings.render_distance = config.settings.render_distance.clamp(2.0, 32.0);
        config.settings.width = config.settings.width.clamp(640.0, 3840.0);
        config.settings.height = config.settings.height.clamp(360.0, 2160.0);
        config.settings.glass_tint = config.settings.glass_tint.clamp(0.0, 1.0);
        if config.settings.window_preset > 3 {
            config.settings.window_preset = 3;
        }
        if config.settings.world_name.trim().is_empty() {
            config.settings.world_name = "New World".into();
        }
        config
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = data_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = config_path();
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The folder holding the running executable.
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Finds a bundled engine program, also covering the development layout.
pub fn engine_exe(name: &str) -> Option<PathBuf> {
    let file = format!("{name}.exe");
    let base = exe_dir();
    let mut candidates = vec![base.join(&file), base.join("engine").join(&file)];
    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../engine/target/release")
            .join(&file),
    );
    candidates.into_iter().find(|p| p.is_file())
}

/// The root `horizon-prepare` needs: it must contain `research-lock.json`.
pub fn prepare_root() -> Option<PathBuf> {
    let base = exe_dir();
    for candidate in [
        base.clone(),
        base.join("engine"),
        base.join(".."),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("engine"),
    ] {
        if candidate.join("research-lock.json").is_file() {
            return Some(candidate);
        }
    }
    None
}

/// A folder is prepared resources when Horizon's manifest is inside it.
pub fn is_resources(dir: &Path) -> bool {
    dir.join("horizon-resources.json").is_file()
}

fn modified(path: &Path) -> SystemTime {
    path.metadata()
        .and_then(|m| m.modified())
        .unwrap_or(UNIX_EPOCH)
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect()
}

/// Resources the given Horizon folder prepared, either directly or under
/// `.local/horizon-client/<version>`.
fn push_for_root(root: &Path, found: &mut Vec<(SystemTime, PathBuf)>) {
    if is_resources(root) {
        found.push((modified(&root.join("horizon-resources.json")), root.to_path_buf()));
    }
    for data in subdirs(&root.join(".local").join("horizon-client")) {
        if is_resources(&data) {
            found.push((modified(&data.join("horizon-resources.json")), data));
        }
    }
}

/// Finds prepared resources: the configured folder, bundled resources, and
/// copies prepared by Horizon's own launcher or by this program.
pub fn detect_resources(configured: &str) -> Option<PathBuf> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        if is_resources(&path) {
            return Some(path);
        }
    }
    let base = exe_dir();
    let bundled = base.join("resources");
    if is_resources(&bundled) {
        return Some(bundled);
    }
    let mut found: Vec<(SystemTime, PathBuf)> = Vec::new();
    push_for_root(&base, &mut found);
    if let Some(root) = prepare_root() {
        if root != base {
            push_for_root(&root, &mut found);
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let launcher = PathBuf::from(appdata).join("horizon-launcher");
        for version in subdirs(&launcher.join("versions")) {
            if is_resources(&version) {
                found.push((
                    modified(&version.join("horizon-resources.json")),
                    version.clone(),
                ));
            }
            push_for_root(&version, &mut found);
        }
        push_for_root(&launcher.join("native").join("stage"), &mut found);
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().next().map(|(_, path)| path)
}

pub fn open_folder(path: &Path) {
    if let Err(error) = std::fs::create_dir_all(path) {
        eprintln!("could not create {}: {error}", path.display());
    }
    let _ = open::that(path);
}
