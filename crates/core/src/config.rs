use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::platform::CaptureRegion;
use anyhow::{anyhow, Context, Result};
use directories::BaseDirs;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use wakfocus_combat_meter::{log_family_root, prompter::AlertKind, MetricKind};

const LEGACY_FOLDER_NAME: &str = ".wakfocus";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    #[serde(default)]
    pub game_dir: Option<PathBuf>,
    #[serde(default = "default_true")]
    pub setup_done: bool,
    #[serde(default)]
    pub follow_turn: bool,
    #[serde(default)]
    pub turn_method: TurnMethod,
    #[serde(default)]
    pub detection: DetectionConfig,
    #[serde(default)]
    pub detection_profiles: Vec<DetectionProfile>,
    #[serde(default)]
    pub active_profile: Option<String>,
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
    pub souffleur: SouffleurConfig,
    #[serde(default)]
    pub stratfu: StratfuConfig,
    #[serde(default)]
    pub ui_defaults_version: u32,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            game_dir: None,
            setup_done: false,
            follow_turn: true,
            turn_method: TurnMethod::default(),
            detection: DetectionConfig::default(),
            detection_profiles: Vec::new(),
            active_profile: None,
            notify_user: false,
            notify_user_end_turn: false,
            enable_song: false,
            notification_position: NotificationPosition::BottomRight,
            theme: Theme::Dark,
            aux_window: AuxWindowConfig::default(),
            kikimeter: KikimeterConfig::default(),
            souffleur: SouffleurConfig::default(),
            stratfu: StratfuConfig::default(),
            ui_defaults_version: 2,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnMethod {
    #[default]
    Journal,
    Ocr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectionConfig {
    #[serde(default)]
    pub pass_region: Option<CaptureRegion>,
    #[serde(default)]
    pub pass_template: Option<PassTemplate>,
    #[serde(default = "default_pattern_size")]
    pub pass_template_size: u32,
    #[serde(default = "default_match_threshold")]
    pub match_threshold: f32,
    #[serde(default = "default_pass_detection_enabled")]
    pub pass_detection_enabled: bool,
    #[serde(default)]
    pub player_name_region: Option<CaptureRegion>,
    #[serde(default)]
    pub timeline_region: Option<CaptureRegion>,
    #[serde(default)]
    pub pa_pm_region: Option<CaptureRegion>,
    #[serde(default = "default_scan_interval_ms")]
    pub scan_interval_ms: u64,
    #[serde(default = "default_true")]
    pub ocr_enabled: bool,
    #[serde(default = "default_ocr_sample_interval_ms")]
    pub ocr_sample_interval_ms: u64,
    #[serde(default = "default_ocr_confirmations")]
    pub ocr_confirmations: u32,
}

impl Default for DetectionConfig {
    fn default() -> Self {
        Self {
            pass_region: None,
            pass_template: None,
            pass_template_size: default_pattern_size(),
            match_threshold: default_match_threshold(),
            pass_detection_enabled: true,
            player_name_region: None,
            timeline_region: None,
            pa_pm_region: None,
            scan_interval_ms: default_scan_interval_ms(),
            ocr_enabled: true,
            ocr_sample_interval_ms: default_ocr_sample_interval_ms(),
            ocr_confirmations: default_ocr_confirmations(),
        }
    }
}

fn default_match_threshold() -> f32 {
    0.10
}

fn default_pattern_size() -> u32 {
    32
}

fn default_pass_detection_enabled() -> bool {
    true
}

fn default_ocr_sample_interval_ms() -> u64 {
    100
}

fn default_scan_interval_ms() -> u64 {
    200
}

fn default_ocr_confirmations() -> u32 {
    5
}

fn round_match_threshold(value: f32) -> f32 {
    ((value * 100.0).round() / 100.0).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectionProfile {
    pub name: String,
    pub detection: DetectionConfig,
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
#[serde(default)]
pub struct SouffleurConfig {
    pub enabled: bool,
    pub voice: bool,
    pub click_through: bool,
    pub characters: BTreeSet<String>,
    pub hunted: Vec<String>,
    pub alerts: BTreeSet<AlertKind>,
    pub position: Option<WindowPosition>,
}

impl Default for SouffleurConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            voice: false,
            click_through: true,
            characters: BTreeSet::new(),
            hunted: vec!["Coiffe du Bouftou".into()],
            alerts: [AlertKind::PointeAffutee, AlertKind::ResistanceChampetre]
                .into_iter()
                .collect(),
            position: None,
        }
    }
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
        dir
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

    pub fn load_with_paths(paths: ConfigPaths) -> Result<Self> {
        let mut state = match load_config_from_disk(&paths) {
            Ok(cfg) => cfg,
            Err(err) => {
                tracing::error!(
                    %err,
                    path = %paths.config_file.display(),
                    "failed to load config; backing up corrupt file before writing defaults"
                );
                if paths.config_file.exists() {
                    let backup = paths.config_file.with_extension("json.bak");
                    if let Err(backup_err) = fs::rename(&paths.config_file, &backup) {
                        tracing::error!(
                            %backup_err,
                            from = %paths.config_file.display(),
                            to = %backup.display(),
                            "failed to back up unreadable config"
                        );
                    }
                }
                UserConfig::default()
            }
        };
        normalize_ui_defaults(&mut state);
        normalize_profiles(&mut state);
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

    pub fn set_turn_method(&self, method: TurnMethod) {
        self.update(|cfg| cfg.turn_method = method);
    }

    pub fn set_pass_region(&self, region: Option<CaptureRegion>) {
        self.update(|cfg| {
            cfg.detection.pass_region = region.map(normalize_region);
            normalize_profiles(cfg);
            cfg.detection.pass_region
        });
    }

    pub fn set_player_name_region(&self, region: Option<CaptureRegion>) {
        self.update(|cfg| {
            cfg.detection.player_name_region = region.map(normalize_region);
            normalize_profiles(cfg);
            cfg.detection.player_name_region
        });
    }

    pub fn set_timeline_region(&self, region: Option<CaptureRegion>) {
        self.update(|cfg| {
            cfg.detection.timeline_region = region.map(normalize_region);
            normalize_profiles(cfg);
            cfg.detection.timeline_region
        });
    }

    pub fn set_pa_pm_region(&self, region: Option<CaptureRegion>) {
        self.update(|cfg| {
            cfg.detection.pa_pm_region = region.map(normalize_region);
            normalize_profiles(cfg);
            cfg.detection.pa_pm_region
        });
    }

    pub fn set_pass_template(&self, template: Option<PassTemplate>) {
        self.update(|cfg| {
            cfg.detection.pass_template = template;
            normalize_profiles(cfg);
            cfg.detection.pass_template.clone()
        });
    }

    pub fn set_pass_template_size(&self, size: u32) -> u32 {
        self.update(|cfg| {
            cfg.detection.pass_template_size = clamp_template_size(size);
            normalize_profiles(cfg);
            cfg.detection.pass_template_size
        })
    }

    pub fn set_match_threshold(&self, value: f32) -> f32 {
        self.update(|cfg| {
            let rounded = round_match_threshold(value);
            cfg.detection.match_threshold = rounded;
            normalize_profiles(cfg);
            cfg.detection.match_threshold
        })
    }

    pub fn set_pass_detection_enabled(&self, enabled: bool) -> bool {
        self.update(|cfg| {
            cfg.detection.pass_detection_enabled = enabled;
            normalize_profiles(cfg);
            cfg.detection.pass_detection_enabled
        })
    }

    pub fn set_ocr_sample_interval_ms(&self, value: u64) -> u64 {
        self.update(|cfg| {
            let clamped = clamp_ocr_sample_interval_ms(value);
            cfg.detection.ocr_sample_interval_ms = clamped;
            normalize_profiles(cfg);
            cfg.detection.ocr_sample_interval_ms
        })
    }

    pub fn set_scan_interval_ms(&self, value: u64) -> u64 {
        self.update(|cfg| {
            let clamped = clamp_scan_interval_ms(value);
            cfg.detection.scan_interval_ms = clamped;
            normalize_profiles(cfg);
            cfg.detection.scan_interval_ms
        })
    }

    pub fn set_ocr_confirmations(&self, value: u32) -> u32 {
        self.update(|cfg| {
            let clamped = clamp_ocr_confirmations(value);
            cfg.detection.ocr_confirmations = clamped;
            normalize_profiles(cfg);
            cfg.detection.ocr_confirmations
        })
    }

    pub fn set_ocr_enabled(&self, enabled: bool) -> bool {
        self.update(|cfg| {
            cfg.detection.ocr_enabled = enabled;
            normalize_profiles(cfg);
            cfg.detection.ocr_enabled
        })
    }

    pub fn save_detection_profile(&self, name: String) -> UserConfig {
        self.update(|cfg| {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return cfg.clone();
            }
            upsert_profile(cfg, trimmed.to_string(), cfg.detection.clone());
            cfg.active_profile = Some(trimmed.to_string());
            normalize_profiles(cfg);
            cfg.clone()
        })
    }

    pub fn load_detection_profile(&self, name: String) -> Result<UserConfig> {
        self.update(|cfg| {
            let target = name.trim();
            if target.is_empty() {
                return Err(anyhow!("profile name required"));
            }
            if let Some(profile) = cfg
                .detection_profiles
                .iter()
                .find(|p| p.name == target)
                .cloned()
            {
                cfg.detection = profile.detection;
                cfg.active_profile = Some(profile.name);
                normalize_profiles(cfg);
                Ok(cfg.clone())
            } else {
                Err(anyhow!("profile not found"))
            }
        })
    }

    pub fn delete_detection_profile(&self, name: String) -> UserConfig {
        self.update(|cfg| {
            let target = name.trim();
            cfg.detection_profiles.retain(|p| p.name != target);
            if cfg.detection_profiles.is_empty() {
                cfg.detection_profiles.push(DetectionProfile {
                    name: "default".into(),
                    detection: cfg.detection.clone(),
                });
            }
            if cfg.active_profile.as_deref() == Some(target) {
                if let Some(first) = cfg.detection_profiles.first() {
                    cfg.active_profile = Some(first.name.clone());
                    cfg.detection = first.detection.clone();
                } else {
                    cfg.active_profile = None;
                }
            }
            normalize_profiles(cfg);
            cfg.clone()
        })
    }

    pub fn set_game_dir(&self, dir: Option<PathBuf>) {
        self.update(|cfg| cfg.game_dir = dir);
    }

    pub fn finish_setup(&self) {
        self.update(|cfg| cfg.setup_done = true);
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

    pub fn set_souffleur(
        &self,
        enabled: bool,
        voice: bool,
        click_through: bool,
        alerts: BTreeSet<AlertKind>,
        hunted: Vec<String>,
    ) {
        let mut unique = BTreeSet::new();
        let hunted = hunted
            .into_iter()
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty() && unique.insert(name.clone()))
            .take(5)
            .collect();
        self.update(|cfg| {
            cfg.souffleur.hunted = hunted;
            cfg.souffleur.enabled = enabled;
            cfg.souffleur.voice = voice;
            cfg.souffleur.click_through = click_through;
            cfg.souffleur.alerts = alerts;
        });
    }

    pub fn learn_souffleur_characters(&self, names: BTreeSet<String>) -> bool {
        let mut guard = self.state.write();
        let old_len = guard.souffleur.characters.len();
        guard.souffleur.characters.extend(names);
        if guard.souffleur.characters.len() == old_len {
            return false;
        }
        if let Err(err) = save_config(&self.paths.config_file, &guard) {
            tracing::error!(%err, "failed to persist config");
        }
        true
    }

    pub fn set_souffleur_position(&self, position: Option<WindowPosition>) {
        self.update(|cfg| cfg.souffleur.position = position);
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
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, data)
        .with_context(|| format!("unable to write temp config at {}", tmp.display()))?;
    fs::rename(&tmp, path)
        .with_context(|| format!("unable to replace config at {}", path.display()))
}

fn migrate_legacy_properties(path: &Path) -> Result<Option<UserConfig>> {
    if !path.exists() {
        return Ok(None);
    }

    let file = fs::File::open(path)
        .with_context(|| format!("unable to open legacy config at {}", path.display()))?;
    let reader = BufReader::new(file);
    let mut map = HashMap::new();

    // Preserve legacy migration's behavior of skipping unreadable lines.
    #[allow(clippy::lines_filter_map_ok)]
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

fn normalize_region(region: CaptureRegion) -> CaptureRegion {
    CaptureRegion {
        x: region.x.max(0),
        y: region.y.max(0),
        width: region.width.max(1),
        height: region.height.max(1),
    }
}

fn normalize_profiles(config: &mut UserConfig) {
    config.detection.match_threshold = round_match_threshold(config.detection.match_threshold);
    config.detection.ocr_sample_interval_ms =
        clamp_ocr_sample_interval_ms(config.detection.ocr_sample_interval_ms);
    config.detection.ocr_confirmations =
        clamp_ocr_confirmations(config.detection.ocr_confirmations);
    config.detection.scan_interval_ms = clamp_scan_interval_ms(config.detection.scan_interval_ms);
    if config.detection_profiles.is_empty() {
        config.detection_profiles.push(DetectionProfile {
            name: "default".into(),
            detection: config.detection.clone(),
        });
    }
    if config.active_profile.is_none() {
        config
            .active_profile
            .clone_from(&config.detection_profiles.first().map(|p| p.name.clone()));
    }
    if let Some(active) = &config.active_profile {
        if !config.detection_profiles.iter().any(|p| p.name == *active) {
            if let Some(first) = config.detection_profiles.first() {
                config.active_profile = Some(first.name.clone());
            }
        }
    }

    sync_active_profile_data(config);
}

fn sync_active_profile_data(config: &mut UserConfig) {
    config.detection.match_threshold = round_match_threshold(config.detection.match_threshold);
    config.detection.pass_template_size = clamp_template_size(config.detection.pass_template_size);
    config.detection.ocr_sample_interval_ms =
        clamp_ocr_sample_interval_ms(config.detection.ocr_sample_interval_ms);
    config.detection.ocr_confirmations =
        clamp_ocr_confirmations(config.detection.ocr_confirmations);
    config.detection.scan_interval_ms = clamp_scan_interval_ms(config.detection.scan_interval_ms);
    if let Some(active) = &config.active_profile {
        if let Some(profile) = config
            .detection_profiles
            .iter_mut()
            .find(|p| p.name == *active)
        {
            profile.detection = config.detection.clone();
        }
    }
}

fn upsert_profile(config: &mut UserConfig, name: String, detection: DetectionConfig) {
    if let Some(profile) = config
        .detection_profiles
        .iter_mut()
        .find(|p| p.name == name)
    {
        profile.detection = detection;
    } else {
        config
            .detection_profiles
            .push(DetectionProfile { name, detection });
    }
}

fn clamp_template_size(size: u32) -> u32 {
    match size {
        12 => 12,
        32 => 32,
        64 => 64,
        128 => 128,
        256 => 256,
        _ => default_pattern_size(),
    }
}

fn clamp_ocr_sample_interval_ms(value: u64) -> u64 {
    value.clamp(50, 2_000)
}

fn clamp_scan_interval_ms(value: u64) -> u64 {
    value.clamp(200, 2_000)
}

fn clamp_ocr_confirmations(value: u32) -> u32 {
    value.clamp(1, 10)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PassTemplate {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl PassTemplate {
    pub fn from_frame(frame: &crate::platform::FrameBuffer) -> Option<Self> {
        Self::from_frame_with_size(frame, default_pattern_size())
    }

    pub fn from_frame_with_size(frame: &crate::platform::FrameBuffer, target: u32) -> Option<Self> {
        const TARGET_MAX: u32 = 256;
        const TARGET_MIN: u32 = 12;
        if frame.width == 0 || frame.height == 0 {
            return None;
        }
        let side = frame
            .width
            .min(frame.height)
            .clamp(TARGET_MIN, TARGET_MAX)
            .min(target.max(TARGET_MIN));
        let data = downsample_grayscale(frame, side, side)?;
        Some(Self {
            width: side,
            height: side,
            data,
        })
    }

    pub fn similarity(&self, frame: &crate::platform::FrameBuffer) -> Option<f32> {
        if self.width == 0
            || self.height == 0
            || self.data.len() != (self.width as usize * self.height as usize)
        {
            return None;
        }
        let live = downsample_grayscale(frame, self.width, self.height)?;
        if live.len() != self.data.len() || live.is_empty() {
            return None;
        }
        let mut diff: u64 = 0;
        for (a, b) in live.iter().zip(self.data.iter()) {
            diff += (*a as i32 - *b as i32).unsigned_abs() as u64;
        }
        let max = 255u64.saturating_mul(live.len() as u64).max(1);
        Some(diff as f32 / max as f32)
    }
}

fn downsample_grayscale(
    frame: &crate::platform::FrameBuffer,
    target_w: u32,
    target_h: u32,
) -> Option<Vec<u8>> {
    if target_w == 0 || target_h == 0 {
        return None;
    }
    let src_w = frame.width as usize;
    let src_h = frame.height as usize;
    if src_w == 0 || src_h == 0 || frame.pixels.is_empty() {
        return None;
    }
    let stride = frame.row_stride();
    if stride == 0 {
        return None;
    }
    let mut out = Vec::with_capacity((target_w * target_h) as usize);

    for ty in 0..target_h as usize {
        let y0 = ty * src_h / target_h as usize;
        let y1 = ((ty + 1) * src_h / target_h as usize).max(y0 + 1);
        for tx in 0..target_w as usize {
            let x0 = tx * src_w / target_w as usize;
            let x1 = ((tx + 1) * src_w / target_w as usize).max(x0 + 1);

            let mut sum = 0u64;
            let mut count = 0u64;
            for y in y0..y1.min(src_h) {
                let base_y = y * stride;
                for x in x0..x1.min(src_w) {
                    let idx = base_y + x * 4;
                    if idx + 2 >= frame.pixels.len() {
                        continue;
                    }
                    let b = frame.pixels[idx] as u64;
                    let g = frame.pixels[idx + 1] as u64;
                    let r = frame.pixels[idx + 2] as u64;
                    sum += r + g + b;
                    count += 1;
                }
            }
            let avg = (sum.checked_div(count).unwrap_or(0) / 3) as u8;
            out.push(avg);
        }
    }

    // Stretch contrast so the template retains shape even if the box is dim.
    if let (Some(min), Some(max)) = (out.iter().min(), out.iter().max()) {
        if min != max {
            let min = *min as i32;
            let max = *max as i32;
            for v in out.iter_mut() {
                let scaled = ((*v as i32 - min) * 255) / (max - min);
                *v = scaled.clamp(0, 255) as u8;
            }
        }
    }

    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ocr_detection_defaults_are_usable_and_explicit_values_survive() {
        let defaults = super::DetectionConfig::default();
        assert_eq!(defaults.pass_template_size, 32);
        assert_eq!(defaults.match_threshold, 0.10);
        assert_eq!(defaults.scan_interval_ms, 200);
        assert_eq!(defaults.ocr_sample_interval_ms, 100);
        assert_eq!(defaults.ocr_confirmations, 5);
        assert!(defaults.pass_detection_enabled && defaults.ocr_enabled);
        let missing: super::DetectionConfig = serde_json::from_str("{}").unwrap();
        let disabled: super::DetectionConfig =
            serde_json::from_str("{\"ocr_enabled\":false,\"pass_detection_enabled\":false}")
                .unwrap();
        assert!(missing.ocr_enabled);
        assert!(!disabled.ocr_enabled && !disabled.pass_detection_enabled);
    }

    #[test]
    fn legacy_detection_calibration_is_preserved_in_journal_mode() {
        let mut raw = serde_json::to_value(super::UserConfig::default()).unwrap();
        raw["focus_application"] = true.into();
        raw["detection"] = serde_json::json!({"pass_region":{"x":1,"y":2,"width":30,"height":40},"pass_template":{"width":1,"height":1,"data":[23]},"match_threshold":0.14,"pass_colors":[{"r":1,"g":2,"b":3}]});
        raw["detection_profiles"] = serde_json::json!([{ "name":"first", "detection":raw["detection"] }, {"name":"second", "detection":raw["detection"]}]);
        raw["active_profile"] = "first".into();
        raw["overlay"] = serde_json::json!({"show_pass_preview": true});
        raw.as_object_mut().unwrap().remove("turn_method");
        let dir = std::env::temp_dir().join(format!(
            "wakfocus-ocr-config-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let paths = super::ConfigPaths {
            base_dir: dir.clone(),
            config_file: dir.join("config.json"),
            sounds_dir: dir.join("sounds"),
            custom_sound: dir.join("sound.wav"),
            legacy_properties: dir.join("config.properties"),
        };
        std::fs::write(&paths.config_file, serde_json::to_vec(&raw).unwrap()).unwrap();
        let store = super::ConfigStore::load_with_paths(paths.clone()).unwrap();
        assert_eq!(store.snapshot().turn_method, super::TurnMethod::Journal);
        let reloaded = super::ConfigStore::load_with_paths(paths).unwrap();
        reloaded.set_turn_method(super::TurnMethod::Ocr);
        let saved = serde_json::to_value(reloaded.snapshot()).unwrap();
        assert_eq!(saved["turn_method"], "ocr");
        assert_eq!(
            saved["detection"]["pass_template"]["data"],
            serde_json::json!([23])
        );
        assert_eq!(
            saved["detection"]["pass_region"],
            raw["detection"]["pass_region"]
        );
        assert!((saved["detection"]["match_threshold"].as_f64().unwrap() - 0.14).abs() < 0.00001);
        assert_eq!(saved["detection_profiles"].as_array().unwrap().len(), 2);
        assert_eq!(saved["active_profile"], "first");
        assert!(reloaded.load_detection_profile("second".into()).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }
    use serde_json::json;

    use super::*;

    #[test]
    fn first_run_defaults_differ_from_existing_config() {
        let fresh = UserConfig::default();
        assert!(fresh.follow_turn);
        assert!(!fresh.setup_done);
        let mut old = serde_json::to_value(&fresh).unwrap();
        old.as_object_mut().unwrap().remove("follow_turn");
        old.as_object_mut().unwrap().remove("setup_done");
        old.as_object_mut().unwrap().remove("game_dir");
        old.as_object_mut().unwrap().remove("souffleur");
        let existing: UserConfig = serde_json::from_value(old).unwrap();
        assert!(existing.souffleur.enabled);
        assert!(!existing.souffleur.voice);
        assert_eq!(existing.souffleur.alerts, SouffleurConfig::default().alerts);
        assert!(existing.souffleur.position.is_none());
        assert!(existing.souffleur.click_through);
        assert!(existing.souffleur.characters.is_empty());
        let old_souffleur: SouffleurConfig =
            serde_json::from_value(json!({"enabled": true, "voice": false})).unwrap();
        assert!(old_souffleur.click_through);
        assert!(old_souffleur.characters.is_empty());
        assert_eq!(old_souffleur.hunted, vec!["Coiffe du Bouftou"]);
        assert_eq!(existing.souffleur.hunted, vec!["Coiffe du Bouftou"]);
        assert!(!existing.follow_turn);
        assert!(existing.setup_done);
        assert!(existing.game_dir.is_none());
    }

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
        assert_eq!(saved["detection"]["ocr_enabled"], true);
        assert_eq!(saved["turn_method"], "journal");
        assert!(saved.get("overlay").is_none());
    }

    #[test]
    fn archived_log_path_is_normalized_on_config_load() {
        let mut config = KikimeterConfig {
            log_path: Some(PathBuf::from("/logs/wakfu.log.1")),
            ..Default::default()
        };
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
        store.set_souffleur(
            true,
            false,
            true,
            BTreeSet::new(),
            [" A ", "", "A", "B", "C", "D", "E", "F"]
                .into_iter()
                .map(String::from)
                .collect(),
        );
        assert_eq!(
            load_config_from_disk(&paths).unwrap().souffleur.hunted,
            vec!["A", "B", "C", "D", "E"]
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

    #[test]
    fn corrupt_config_is_backed_up_before_defaults_are_written() {
        let dir =
            std::env::temp_dir().join(format!("wakfokus-corrupt-config-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let config_file = dir.join("config.json");
        let raw = b"{ truncated json";
        fs::write(&config_file, raw).unwrap();

        let paths = ConfigPaths {
            base_dir: dir.clone(),
            config_file: config_file.clone(),
            sounds_dir: dir.join("sounds"),
            custom_sound: dir.join("sound.wav"),
            legacy_properties: dir.join("legacy.properties"),
        };
        let _store = ConfigStore::load_with_paths(paths).unwrap();

        let backup = dir.join("config.json.bak");
        assert!(
            backup.exists(),
            "expected corrupt config backup at {}",
            backup.display()
        );
        assert_eq!(fs::read(&backup).unwrap(), raw);
        let written = fs::read_to_string(&config_file).unwrap();
        let _: UserConfig = serde_json::from_str(&written).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
