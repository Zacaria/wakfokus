use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use directories::BaseDirs;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use wakfocus_combat_meter::{log_family_root, MetricKind};

const LEGACY_FOLDER_NAME: &str = ".wakfocus";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    #[serde(default)]
    pub follow_turn: bool,
    pub notify_user: bool,
    pub notify_user_end_turn: bool,
    pub enable_song: bool,
    pub notification_position: NotificationPosition,
    pub theme: Theme,
    #[serde(default)]
    pub aux_window: AuxWindowConfig,
    #[serde(default)]
    pub kikimeter: KikimeterConfig,
    #[serde(default)]
    pub stratfu: StratfuConfig,
    #[serde(default)]
    pub ui_defaults_version: u32,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            follow_turn: false,
            notify_user: false,
            notify_user_end_turn: false,
            enable_song: false,
            notification_position: NotificationPosition::BottomRight,
            theme: Theme::Dark,
            aux_window: AuxWindowConfig::default(),
            kikimeter: KikimeterConfig::default(),
            stratfu: StratfuConfig::default(),
            ui_defaults_version: 2,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StratfuConfig {
    #[serde(default)]
    pub expanded: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuxWindowConfig {
    pub visible: bool,
    #[serde(default)]
    pub position: Option<WindowPosition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KikimeterConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub visible: bool,
    #[serde(default)]
    pub log_path: Option<PathBuf>,
    #[serde(default)]
    pub position: Option<WindowPosition>,
    #[serde(default = "default_kikimeter_opacity")]
    pub opacity: u8,
    #[serde(default = "default_kikimeter_scale")]
    pub scale: u16,
    #[serde(default)]
    pub click_through: bool,
    #[serde(default = "default_true")]
    pub always_on_top: bool,
    #[serde(default)]
    pub selected_metric: MetricKind,
}

impl Default for KikimeterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            visible: true,
            log_path: None,
            position: None,
            opacity: default_kikimeter_opacity(),
            scale: default_kikimeter_scale(),
            click_through: false,
            always_on_top: true,
            selected_metric: MetricKind::Dealt,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_kikimeter_opacity() -> u8 {
    42
}

fn default_kikimeter_scale() -> u16 {
    100
}

#[derive(Debug, Clone)]
pub struct ConfigPaths {
    pub base_dir: PathBuf,
    pub config_file: PathBuf,
    pub sounds_dir: PathBuf,
    pub custom_sound: PathBuf,
    pub legacy_properties: PathBuf,
}

impl ConfigPaths {
    pub fn discover() -> Result<Self> {
        let base = resolve_base_dir();
        let sounds_dir = base.join("sounds");
        fs::create_dir_all(&sounds_dir)
            .with_context(|| format!("unable to create sound dir at {}", sounds_dir.display()))?;

        let config_file = base.join("config.json");
        let legacy_properties = legacy_config_path();

        Ok(Self {
            base_dir: base,
            config_file,
            sounds_dir: sounds_dir.clone(),
            custom_sound: sounds_dir.join("custom_notification.wav"),
            legacy_properties,
        })
    }
}

fn resolve_base_dir() -> PathBuf {
    let base_dirs = BaseDirs::new().expect("unable to resolve home directory");
    #[cfg(target_os = "macos")]
    {
        let mut dir = base_dirs.home_dir().to_path_buf();
        dir.push("Library");
        dir.push("Application Support");
        dir.push("WakFocus");
        fs::create_dir_all(&dir).expect("unable to create WakFocus app support folder");
        return dir;
    }

    #[cfg(not(target_os = "macos"))]
    {
        let mut dir = base_dirs.home_dir().to_path_buf();
        dir.push(LEGACY_FOLDER_NAME);
        fs::create_dir_all(&dir).expect("unable to create .wakfocus folder");
        dir
    }
}

fn legacy_config_path() -> PathBuf {
    let base_dirs = BaseDirs::new().expect("unable to resolve home directory");
    let mut dir = base_dirs.home_dir().to_path_buf();
    dir.push(LEGACY_FOLDER_NAME);
    dir.join("config.properties")
}

#[derive(Debug)]
pub struct ConfigStore {
    paths: ConfigPaths,
    state: RwLock<UserConfig>,
}

impl ConfigStore {
    pub fn load() -> Result<Self> {
        Self::load_with_paths(ConfigPaths::discover()?)
    }

    fn load_with_paths(paths: ConfigPaths) -> Result<Self> {
        let mut state = load_config_from_disk(&paths).unwrap_or_default();
        normalize_ui_defaults(&mut state);
        normalize_kikimeter(&mut state.kikimeter);

        // Always persist once so the file exists for future runs.
        save_config(&paths.config_file, &state)?;

        Ok(Self {
            paths,
            state: RwLock::new(state),
        })
    }

    pub fn snapshot(&self) -> UserConfig {
        self.state.read().clone()
    }

    pub fn set_follow_turn(&self, enabled: bool) -> bool {
        self.update(|cfg| {
            cfg.follow_turn = enabled;
            enabled
        })
    }

    pub fn toggle_notify_user(&self) -> bool {
        self.update(|cfg| {
            cfg.notify_user = !cfg.notify_user;
            cfg.notify_user
        })
    }

    pub fn toggle_notify_user_end_turn(&self) -> bool {
        self.update(|cfg| {
            cfg.notify_user_end_turn = !cfg.notify_user_end_turn;
            cfg.notify_user_end_turn
        })
    }

    pub fn toggle_enable_song(&self) -> bool {
        self.update(|cfg| {
            cfg.enable_song = !cfg.enable_song;
            cfg.enable_song
        })
    }

    pub fn set_notification_position(&self, position: NotificationPosition) {
        self.update(|cfg| {
            cfg.notification_position = position;
            cfg.aux_window.position = None;
            cfg.notification_position
        });
    }

    pub fn set_theme(&self, theme: Theme) {
        self.update(|cfg| {
            cfg.theme = theme;
            cfg.theme
        });
    }

    pub fn set_aux_window_visible(&self, visible: bool) -> bool {
        self.update(|cfg| {
            cfg.aux_window.visible = visible;
            cfg.aux_window.visible
        })
    }

    pub fn set_aux_window_position(
        &self,
        position: Option<WindowPosition>,
    ) -> Option<WindowPosition> {
        self.update(|cfg| {
            cfg.aux_window.position = position;
            cfg.aux_window.position
        })
    }

    pub fn set_stratfu_expanded(&self, expanded: bool) {
        self.update(|cfg| cfg.stratfu.expanded = expanded);
    }

    pub fn set_kikimeter_visible(&self, visible: bool) -> bool {
        self.update(|cfg| {
            cfg.kikimeter.visible = visible;
            visible
        })
    }

    pub fn set_kikimeter_position(
        &self,
        position: Option<WindowPosition>,
    ) -> Option<WindowPosition> {
        self.update(|cfg| {
            cfg.kikimeter.position = position;
            cfg.kikimeter.position
        })
    }

    pub fn set_kikimeter_log_path(&self, path: Option<PathBuf>) -> Option<PathBuf> {
        self.update(|cfg| {
            cfg.kikimeter.log_path = path
                .filter(|value| !value.as_os_str().is_empty())
                .map(|value| log_family_root(&value));
            cfg.kikimeter.log_path.clone()
        })
    }

    pub fn set_kikimeter_opacity(&self, opacity: u8) -> u8 {
        self.update(|cfg| {
            cfg.kikimeter.opacity = opacity.min(100);
            cfg.kikimeter.opacity
        })
    }

    pub fn set_kikimeter_scale(&self, scale: u16) -> u16 {
        self.update(|cfg| {
            cfg.kikimeter.scale = scale.clamp(60, 140);
            cfg.kikimeter.scale
        })
    }

    pub fn set_kikimeter_click_through(&self, enabled: bool) -> bool {
        self.update(|cfg| {
            cfg.kikimeter.click_through = enabled;
            enabled
        })
    }

    pub fn set_kikimeter_always_on_top(&self, enabled: bool) -> bool {
        self.update(|cfg| {
            cfg.kikimeter.always_on_top = enabled;
            enabled
        })
    }

    pub fn set_kikimeter_metric(&self, metric: MetricKind) -> MetricKind {
        self.update(|cfg| {
            cfg.kikimeter.selected_metric = metric;
            metric
        })
    }

    pub fn paths(&self) -> &ConfigPaths {
        &self.paths
    }

    fn update<F, T>(&self, mutate: F) -> T
    where
        F: FnOnce(&mut UserConfig) -> T,
    {
        let mut guard = self.state.write();
        let output = mutate(&mut guard);
        if let Err(err) = save_config(&self.paths.config_file, &guard) {
            tracing::error!(%err, "failed to persist config");
        }
        output
    }
}

fn load_config_from_disk(paths: &ConfigPaths) -> Result<UserConfig> {
    if paths.config_file.exists() {
        let data = fs::read_to_string(&paths.config_file)
            .with_context(|| format!("unable to read {}", paths.config_file.display()))?;
        let config: UserConfig = serde_json::from_str(&data)
            .with_context(|| format!("invalid JSON config at {}", paths.config_file.display()))?;
        return Ok(config);
    }

    if paths.legacy_properties.exists() {
        if let Some(config) = migrate_legacy_properties(&paths.legacy_properties)? {
            return Ok(config);
        }
    }

    Ok(UserConfig::default())
}

fn save_config(path: &Path, config: &UserConfig) -> Result<()> {
    let data = serde_json::to_string_pretty(config)?;
    fs::write(path, data).with_context(|| format!("unable to write config at {}", path.display()))
}

fn migrate_legacy_properties(path: &Path) -> Result<Option<UserConfig>> {
    if !path.exists() {
        return Ok(None);
    }

    let file = fs::File::open(path)
        .with_context(|| format!("unable to open legacy config at {}", path.display()))?;
    let reader = BufReader::new(file);
    let mut map = HashMap::new();

    for line in reader.lines().flatten() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            map.insert(key.trim().to_string(), value.trim().to_string());
        }
    }

    let mut config = UserConfig::default();
    if let Some(value) = map.get("notifyUser") {
        config.notify_user = value.parse().unwrap_or(config.notify_user);
    }
    if let Some(value) = map.get("notifyUserEndTurn") {
        config.notify_user_end_turn = value.parse().unwrap_or(config.notify_user_end_turn);
    }
    if let Some(value) = map.get("enableSong") {
        config.enable_song = value.parse().unwrap_or(config.enable_song);
    }
    if let Some(value) = map.get("notificationPosition") {
        if let Ok(pos) = value.parse() {
            config.notification_position = pos;
        }
    }
    if let Some(value) = map.get("theme") {
        if let Ok(theme) = value.parse() {
            config.theme = theme;
        }
    }

    Ok(Some(config))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum NotificationPosition {
    TopLeft,
    Top,
    TopRight,
    Center,
    BottomLeft,
    Bottom,
    #[default]
    BottomRight,
}

impl std::str::FromStr for NotificationPosition {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "TOP_LEFT" | "TopLeft" => Ok(Self::TopLeft),
            "TOP" | "Top" => Ok(Self::Top),
            "TOP_RIGHT" | "TopRight" => Ok(Self::TopRight),
            "CENTER" | "Center" => Ok(Self::Center),
            "BOTTOM_LEFT" | "BottomLeft" => Ok(Self::BottomLeft),
            "BOTTOM" | "Bottom" => Ok(Self::Bottom),
            "BOTTOM_RIGHT" | "BottomRight" => Ok(Self::BottomRight),
            _ => Err("unknown notification position"),
        }
    }
}

impl NotificationPosition {
    pub const ALL: [NotificationPosition; 7] = [
        NotificationPosition::TopLeft,
        NotificationPosition::Top,
        NotificationPosition::TopRight,
        NotificationPosition::Center,
        NotificationPosition::BottomLeft,
        NotificationPosition::Bottom,
        NotificationPosition::BottomRight,
    ];
}

impl fmt::Display for NotificationPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            NotificationPosition::TopLeft => "En haut à gauche",
            NotificationPosition::Top => "En haut",
            NotificationPosition::TopRight => "En haut à droite",
            NotificationPosition::Center => "Au centre",
            NotificationPosition::BottomLeft => "En bas à gauche",
            NotificationPosition::Bottom => "En bas",
            NotificationPosition::BottomRight => "En bas à droite",
        };
        write!(f, "{label}")
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl std::str::FromStr for Theme {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "DARK_THEME" | "dark" | "Dark" => Ok(Self::Dark),
            "LIGHT_THEME" | "light" | "Light" => Ok(Self::Light),
            _ => Err("unknown theme"),
        }
    }
}

impl Theme {
    pub const ALL: [Theme; 2] = [Theme::Dark, Theme::Light];
}

impl fmt::Display for Theme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Theme::Dark => write!(f, "Dark thème"),
            Theme::Light => write!(f, "Light thème"),
        }
    }
}

fn normalize_ui_defaults(config: &mut UserConfig) {
    if config.ui_defaults_version < 1 {
        if config.aux_window.visible && !config.kikimeter.visible {
            config.aux_window.visible = false;
            config.kikimeter.visible = true;
        }
        config.ui_defaults_version = 1;
    }
    if config.ui_defaults_version < 2 {
        config.theme = Theme::Dark;
        config.ui_defaults_version = 2;
    }
}

fn normalize_kikimeter(config: &mut KikimeterConfig) {
    config.opacity = config.opacity.min(100);
    config.scale = config.scale.clamp(60, 140);
    config.log_path = config
        .log_path
        .take()
        .filter(|path| !path.as_os_str().is_empty())
        .map(|path| log_family_root(&path));
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn removed_configuration_keys_are_ignored_and_following_defaults_off() {
        let raw = json!({"focus_application": true, "notify_user": true,
            "notify_user_end_turn": false, "enable_song": false,
            "notification_position": "bottom_right", "theme": "dark",
            "detection": {"ocr_enabled": true}, "detection_profiles": [],
            "active_profile": "default", "overlay": {}});
        let config: UserConfig = serde_json::from_value(raw).unwrap();
        let saved = serde_json::to_value(config).unwrap();
        assert_eq!(saved["follow_turn"], false);
        assert_eq!(saved["notify_user"], true);
        assert!(saved.get("detection").is_none());
    }

    #[test]
    fn archived_log_path_is_normalized_on_config_load() {
        let mut config = KikimeterConfig::default();
        config.log_path = Some(PathBuf::from("/logs/wakfu.log.1"));
        normalize_kikimeter(&mut config);
        assert_eq!(config.log_path, Some(PathBuf::from("/logs/wakfu.log")));
    }

    #[test]
    fn selecting_archived_log_persists_family_root() {
        let dir = std::env::temp_dir().join(format!(
            "wakfocus-config-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let paths = ConfigPaths {
            base_dir: dir.clone(),
            config_file: dir.join("config.json"),
            sounds_dir: dir.join("sounds"),
            custom_sound: dir.join("sound.wav"),
            legacy_properties: dir.join("config.properties"),
        };
        let archived = dir.join("wakfu.log.1");
        let mut saved = UserConfig::default();
        saved.kikimeter.log_path = Some(archived.clone());
        save_config(&paths.config_file, &saved).unwrap();
        let store = ConfigStore::load_with_paths(paths.clone()).unwrap();
        let root = dir.join("wakfu.log");
        assert_eq!(store.snapshot().kikimeter.log_path, Some(root.clone()));
        assert_eq!(
            load_config_from_disk(&paths).unwrap().kikimeter.log_path,
            Some(root.clone())
        );
        assert_eq!(
            store.set_kikimeter_log_path(Some(archived)),
            Some(root.clone())
        );
        assert_eq!(
            load_config_from_disk(&paths).unwrap().kikimeter.log_path,
            Some(root)
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn old_stratfu_config_loads_collapsed() {
        let mut raw = serde_json::to_value(UserConfig::default()).unwrap();
        raw["stratfu"] = json!({"monsters_visible":true,"dungeon_visible":false});
        let decoded: UserConfig = serde_json::from_value(raw).unwrap();
        let saved = serde_json::to_value(decoded).unwrap();
        assert_eq!(saved["stratfu"]["expanded"], false);
    }

    #[test]
    fn legacy_default_visibility_migrates_without_overwriting_custom_visibility() {
        let mut legacy = UserConfig {
            aux_window: AuxWindowConfig {
                visible: true,
                ..AuxWindowConfig::default()
            },
            kikimeter: KikimeterConfig {
                visible: false,
                ..KikimeterConfig::default()
            },
            ui_defaults_version: 0,
            ..UserConfig::default()
        };
        normalize_ui_defaults(&mut legacy);
        assert!(!legacy.aux_window.visible);
        assert!(legacy.kikimeter.visible);
        assert_eq!(legacy.ui_defaults_version, 2);

        let mut customized = UserConfig {
            aux_window: AuxWindowConfig {
                visible: false,
                ..AuxWindowConfig::default()
            },
            kikimeter: KikimeterConfig {
                visible: false,
                ..KikimeterConfig::default()
            },
            ui_defaults_version: 0,
            ..UserConfig::default()
        };
        normalize_ui_defaults(&mut customized);
        assert!(!customized.aux_window.visible);
        assert!(!customized.kikimeter.visible);
        assert_eq!(customized.ui_defaults_version, 2);
    }

    #[test]
    fn legacy_theme_defaults_to_dark_once() {
        let mut config = UserConfig {
            theme: Theme::Light,
            ui_defaults_version: 1,
            ..UserConfig::default()
        };
        normalize_ui_defaults(&mut config);
        assert_eq!(config.theme, Theme::Dark);
        assert_eq!(config.ui_defaults_version, 2);
        config.theme = Theme::Light;
        normalize_ui_defaults(&mut config);
        assert_eq!(config.theme, Theme::Light);
        assert_eq!(UserConfig::default().ui_defaults_version, 2);
    }

    #[test]
    fn kikimeter_presentation_values_are_normalized() {
        let mut config = KikimeterConfig {
            opacity: 150,
            scale: 15,
            ..KikimeterConfig::default()
        };

        normalize_kikimeter(&mut config);

        assert_eq!(config.opacity, 100);
        assert_eq!(config.scale, 60);
    }

    #[test]
    fn aux_window_position_round_trips() {
        let original = UserConfig {
            aux_window: AuxWindowConfig {
                visible: false,
                position: Some(WindowPosition { x: 120, y: -80 }),
            },
            ..UserConfig::default()
        };

        let encoded = serde_json::to_string(&original).unwrap();
        let decoded: UserConfig = serde_json::from_str(&encoded).unwrap();

        assert!(!decoded.aux_window.visible);
        assert_eq!(decoded.aux_window.position, original.aux_window.position);
    }
}
