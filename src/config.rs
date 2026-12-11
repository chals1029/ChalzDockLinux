use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_DOCK_STACKS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DockPosition {
    #[default]
    Bottom,
    Left,
    Right,
    Top,
}

impl DockPosition {
    pub const ALL: [Self; 4] = [Self::Bottom, Self::Left, Self::Right, Self::Top];

    pub fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    pub fn is_top(self) -> bool {
        matches!(self, Self::Top)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bottom => "Bottom",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Top => "Top",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreset {
    SmokedObsidian,
    #[default]
    LiquidGlass,
}

impl ThemePreset {
    pub const ALL: [Self; 2] = [Self::LiquidGlass, Self::SmokedObsidian];

    pub fn label(self) -> &'static str {
        match self {
            Self::LiquidGlass => "Liquid Glass",
            Self::SmokedObsidian => "Smoked Obsidian",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StackIcon {
    #[default]
    Auto,
    Folder,
    Downloads,
    Documents,
    Code,
    Pictures,
    Music,
    Videos,
    Desktop,
    Games,
    Star,
}

impl StackIcon {
    pub fn resolve_for_folder(self, name: &str, path: &str) -> Self {
        if self != Self::Auto {
            return self;
        }
        let leaf = path
            .trim_end_matches(['\\', '/'])
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or_default();
        Self::from_folder_hint(name)
            .or_else(|| Self::from_folder_hint(leaf))
            .unwrap_or(Self::Folder)
    }

    fn from_folder_hint(hint: &str) -> Option<Self> {
        let hint = hint.trim().to_ascii_lowercase();
        match hint.as_str() {
            "downloads" | "download" => Some(Self::Downloads),
            "documents" | "document" | "docs" => Some(Self::Documents),
            "pictures" | "picture" | "photos" | "images" | "screenshots" => Some(Self::Pictures),
            "music" | "audio" | "songs" => Some(Self::Music),
            "videos" | "video" | "movies" | "recordings" | "clips" => Some(Self::Videos),
            "desktop" => Some(Self::Desktop),
            "code" | "project" | "projects" | "dev" | "repo" | "repos" | "github" | "workspace"
            | "src" | "work" => Some(Self::Code),
            "games" | "game" | "steam" => Some(Self::Games),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StackColor {
    #[default]
    Auto,
    Blue,
    Amber,
    Teal,
    Violet,
    Cobalt,
    Pink,
    Orange,
    Emerald,
    Purple,
    Gold,
    Graphite,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedWeatherLocation {
    pub city: String,
    pub region: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockStackConfig {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub icon: StackIcon,
    #[serde(default)]
    pub color: StackColor,
    #[serde(default)]
    pub custom_icon_path: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_dock_corner_radius() -> f32 {
    14.0
}

fn default_dock_height() -> f32 {
    48.0
}

fn default_dock_bottom_gap() -> f32 {
    8.0
}

fn default_dock_opacity() -> f32 {
    0.76
}

fn default_magnification_max_scale() -> f32 {
    1.48
}

fn default_dynamic_island_opacity() -> f32 {
    0.84
}

fn default_dynamic_island_scale() -> f32 {
    1.0
}

fn default_glass_tint() -> f32 {
    1.0
}

fn default_glass_refraction() -> f32 {
    1.0
}

fn default_glass_dispersion() -> f32 {
    0.45
}

fn default_glass_frost() -> f32 {
    0.35
}

pub fn default_downloads_stack_in(home_dir: &Path) -> Option<DockStackConfig> {
    let downloads = home_dir.join("Downloads");
    if downloads.is_dir() {
        Some(DockStackConfig {
            id: "stack:downloads".to_string(),
            name: "Downloads".to_string(),
            path: downloads.to_string_lossy().to_string(),
            icon: StackIcon::Auto,
            color: StackColor::Auto,
            custom_icon_path: None,
        })
    } else {
        None
    }
}

pub fn default_downloads_stack() -> Option<DockStackConfig> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    default_downloads_stack_in(&PathBuf::from(home))
}

pub fn ensure_default_dock_stacks(stacks: &mut Vec<DockStackConfig>) {
    if stacks.is_empty() {
        if let Some(dl) = default_downloads_stack() {
            stacks.push(dl);
        }
    }
}

fn default_dock_stacks() -> Vec<DockStackConfig> {
    let mut stacks = Vec::new();
    ensure_default_dock_stacks(&mut stacks);
    stacks
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    #[serde(default = "default_true")]
    pub smart_auto_hide: bool,
    #[serde(default = "default_dock_corner_radius")]
    pub dock_corner_radius: f32,
    #[serde(default = "default_dock_height")]
    pub dock_height: f32,
    #[serde(default = "default_dock_bottom_gap")]
    pub dock_bottom_gap: f32,
    #[serde(default = "default_dock_opacity")]
    pub dock_opacity: f32,
    #[serde(default)]
    pub dock_position: DockPosition,
    #[serde(default = "default_true")]
    pub magnification_enabled: bool,
    #[serde(default = "default_true")]
    pub liquid_lens_enabled: bool,
    #[serde(default = "default_magnification_max_scale")]
    pub magnification_max_scale: f32,
    #[serde(default = "default_true")]
    pub dynamic_island_enabled: bool,
    #[serde(default = "default_true")]
    pub dynamic_island_hide_in_fullscreen: bool,
    #[serde(default = "default_dynamic_island_opacity")]
    pub dynamic_island_opacity: f32,
    #[serde(default = "default_dynamic_island_scale")]
    pub dynamic_island_scale: f32,
    #[serde(default = "default_true")]
    pub island_notifications_enabled: bool,
    #[serde(default)]
    pub dnd_enabled: bool,
    #[serde(default)]
    pub theme: ThemePreset,
    #[serde(default = "default_glass_tint")]
    pub glass_tint: f32,
    #[serde(default = "default_glass_refraction")]
    pub glass_refraction: f32,
    #[serde(default = "default_glass_dispersion")]
    pub glass_dispersion: f32,
    #[serde(default = "default_glass_frost")]
    pub glass_frost: f32,
    #[serde(default)]
    pub weather_location: Option<SavedWeatherLocation>,
    #[serde(default = "default_dock_stacks")]
    pub dock_stacks: Vec<DockStackConfig>,
    #[serde(default)]
    pub pinned_apps: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            smart_auto_hide: true,
            dock_corner_radius: default_dock_corner_radius(),
            dock_height: default_dock_height(),
            dock_bottom_gap: default_dock_bottom_gap(),
            dock_opacity: default_dock_opacity(),
            dock_position: DockPosition::Bottom,
            magnification_enabled: true,
            liquid_lens_enabled: true,
            magnification_max_scale: default_magnification_max_scale(),
            dynamic_island_enabled: true,
            dynamic_island_hide_in_fullscreen: true,
            dynamic_island_opacity: default_dynamic_island_opacity(),
            dynamic_island_scale: default_dynamic_island_scale(),
            island_notifications_enabled: true,
            dnd_enabled: false,
            theme: ThemePreset::LiquidGlass,
            glass_tint: default_glass_tint(),
            glass_refraction: default_glass_refraction(),
            glass_dispersion: default_glass_dispersion(),
            glass_frost: default_glass_frost(),
            weather_location: None,
            dock_stacks: default_dock_stacks(),
            pinned_apps: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        self.dock_height = self.dock_height.clamp(36.0, 96.0);
        self.dock_corner_radius = self.dock_corner_radius.clamp(6.0, 28.0);
        self.dock_bottom_gap = self.dock_bottom_gap.clamp(0.0, 48.0);
        self.dock_opacity = self.dock_opacity.clamp(0.35, 0.98);
        self.magnification_max_scale = self.magnification_max_scale.clamp(1.0, 2.0);
        self.dynamic_island_opacity = self.dynamic_island_opacity.clamp(0.40, 0.98);
        self.dynamic_island_scale = self.dynamic_island_scale.clamp(0.75, 1.5);
        self.dock_stacks.truncate(MAX_DOCK_STACKS);
    }

    pub fn load_or_default() -> Self {
        let path = config_file_path();
        Self::load_from_path(&path).unwrap_or_default()
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let mut cfg: Self =
            serde_json::from_str(&raw).map_err(|e| format!("parse {}: {e}", path.display()))?;
        cfg.sanitize();
        Ok(cfg)
    }

    pub fn save(&self) -> Result<(), String> {
        Self::save_to_path(self, &config_file_path())
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("create dir {}: {e}", parent.display()))?;
        }
        let mut sanitized = self.clone();
        sanitized.sanitize();
        let json = serde_json::to_string_pretty(&sanitized)
            .map_err(|e| format!("serialize config: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("write {}: {e}", tmp.display()))?;
        fs::rename(&tmp, path).map_err(|e| format!("rename to {}: {e}", path.display()))
    }
}

pub fn resolve_config_dir_with(xdg_config_home: Option<&OsStr>, home: Option<&OsStr>) -> PathBuf {
    if let Some(xdg) = xdg_config_home.filter(|s| !s.is_empty()) {
        return PathBuf::from(xdg).join("chalzdock");
    }
    if let Some(home_dir) = home.filter(|s| !s.is_empty()) {
        return PathBuf::from(home_dir).join(".config").join("chalzdock");
    }
    PathBuf::from(".config").join("chalzdock")
}

pub fn config_dir() -> PathBuf {
    let xdg = std::env::var_os("XDG_CONFIG_HOME");
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    resolve_config_dir_with(xdg.as_deref(), home.as_deref())
}

pub fn config_file_path() -> PathBuf {
    config_dir().join("config.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn xdg_config_path_prefers_xdg_config_home() {
        let xdg = OsString::from("/tmp/custom-xdg");
        let home = OsString::from("/home/alice");
        let dir = resolve_config_dir_with(Some(&xdg), Some(&home));
        assert_eq!(dir, PathBuf::from("/tmp/custom-xdg").join("chalzdock"));
    }

    #[test]
    fn xdg_config_path_falls_back_to_dot_config() {
        let home = OsString::from("/home/alice");
        let dir = resolve_config_dir_with(None, Some(&home));
        assert_eq!(
            dir,
            PathBuf::from("/home/alice")
                .join(".config")
                .join("chalzdock")
        );

        let empty_xdg = OsString::from("");
        let dir2 = resolve_config_dir_with(Some(&empty_xdg), Some(&home));
        assert_eq!(dir2, dir);
    }

    #[test]
    fn partial_json_uses_chalzdock_defaults_and_preserves_fields() {
        let json = r#"{
            "dock_position": "left",
            "dock_height": 56.0,
            "dnd_enabled": true,
            "dynamic_island_enabled": false,
            "weather_location": {
                "city": "Singapore",
                "region": "Central Singapore",
                "country": "Singapore",
                "lat": 1.3521,
                "lon": 103.8198
            },
            "dock_stacks": [
                {
                    "id": "stack:code",
                    "name": "Projects",
                    "path": "/home/alice/Projects"
                }
            ]
        }"#;

        let mut cfg: AppConfig = serde_json::from_str(json).expect("valid partial config");
        cfg.sanitize();

        assert_eq!(cfg.dock_position, DockPosition::Left);
        assert_eq!(cfg.dock_height, 56.0);
        assert!(cfg.dnd_enabled);
        assert!(!cfg.dynamic_island_enabled);
        assert!(cfg.magnification_enabled);
        assert_eq!(cfg.theme, ThemePreset::LiquidGlass);
        assert_eq!(
            cfg.weather_location.as_ref().map(|w| w.city.as_str()),
            Some("Singapore")
        );
        assert_eq!(cfg.dock_stacks.len(), 1);
        assert_eq!(cfg.dock_stacks[0].icon, StackIcon::Auto);
        assert_eq!(
            cfg.dock_stacks[0]
                .icon
                .resolve_for_folder(&cfg.dock_stacks[0].name, &cfg.dock_stacks[0].path),
            StackIcon::Code
        );
    }

    #[test]
    fn save_and_load_roundtrip_clamps_bounds() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("chalzdock_cfg_test_{nonce}"));
        let path = dir.join("config.json");

        let cfg = AppConfig {
            dock_position: DockPosition::Top,
            dock_height: 200.0,
            dnd_enabled: true,
            pinned_apps: vec!["firefox.desktop".to_string(), "kitty.desktop".to_string()],
            ..Default::default()
        };

        cfg.save_to_path(&path).expect("save config");
        let loaded = AppConfig::load_from_path(&path).expect("load config");
        assert_eq!(loaded.dock_position, DockPosition::Top);
        assert_eq!(loaded.dock_height, 96.0);
        assert!(loaded.dnd_enabled);
        assert_eq!(loaded.pinned_apps.len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_downloads_stack_in_seeds_only_when_downloads_exists() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let home = std::env::temp_dir().join(format!("chalzdock_dl_test_{nonce}"));
        fs::create_dir_all(&home).unwrap();
        assert!(default_downloads_stack_in(&home).is_none());

        let dl_dir = home.join("Downloads");
        fs::create_dir_all(&dl_dir).unwrap();
        let stack = default_downloads_stack_in(&home).expect("downloads stack seeded");
        assert_eq!(stack.id, "stack:downloads");
        assert_eq!(stack.name, "Downloads");
        assert_eq!(
            stack.icon.resolve_for_folder(&stack.name, &stack.path),
            StackIcon::Downloads
        );

        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn explicit_empty_dock_stacks_is_preserved_across_load_and_sanitize() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("chalzdock_empty_stacks_{nonce}"));
        let path = dir.join("config.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, r#"{ "dock_stacks": [] }"#).unwrap();

        let loaded = AppConfig::load_from_path(&path).expect("load config");
        assert!(loaded.dock_stacks.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
