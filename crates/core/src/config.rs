use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use directories::BaseDirs;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::platform::CaptureRegion;

const LEGACY_FOLDER_NAME: &str = ".wakfocus";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    pub focus_application: bool,
    pub notify_user: bool,
    pub notify_user_end_turn: bool,
    pub enable_song: bool,
    pub notification_position: NotificationPosition,
    pub theme: Theme,
    #[serde(default)]
    pub aux_window: AuxWindowConfig,
    #[serde(default)]
    pub detection: DetectionConfig,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            focus_application: true,
            notify_user: false,
            notify_user_end_turn: false,
            enable_song: false,
            notification_position: NotificationPosition::BottomRight,
            theme: Theme::Dark,
            aux_window: AuxWindowConfig::default(),
            detection: DetectionConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DetectionConfig {
    #[serde(default)]
    pub pass_region: Option<CaptureRegion>,
    #[serde(default)]
    pub pass_colors: Option<Vec<PassColor>>,
    #[serde(default)]
    pub pass_template: Option<PassTemplate>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct PassColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuxWindowConfig {
    pub visible: bool,
    #[serde(default)]
    pub position: Option<WindowPosition>,
}

impl Default for AuxWindowConfig {
    fn default() -> Self {
        Self {
            visible: true,
            position: None,
        }
    }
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
        return dir;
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
        let paths = ConfigPaths::discover()?;
        let state = match load_config_from_disk(&paths) {
            Ok(config) => config,
            Err(_) => UserConfig::default(),
        };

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

    pub fn toggle_focus_application(&self) -> bool {
        self.update(|cfg| {
            cfg.focus_application = !cfg.focus_application;
            cfg.focus_application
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

    pub fn set_pass_region(&self, region: Option<CaptureRegion>) {
        self.update(|cfg| {
            cfg.detection.pass_region = region.map(normalize_region);
            cfg.detection.pass_region
        });
    }

    pub fn set_pass_colors(&self, colors: Option<Vec<PassColor>>) {
        self.update(|cfg| {
            cfg.detection.pass_colors = colors.map(normalize_colors);
            cfg.detection.pass_colors.clone()
        });
    }

    pub fn set_pass_template(&self, template: Option<PassTemplate>) {
        self.update(|cfg| {
            cfg.detection.pass_template = template;
            cfg.detection.pass_template.clone()
        });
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

    for line in reader.lines() {
        if let Ok(line) = line {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                map.insert(key.trim().to_string(), value.trim().to_string());
            }
        }
    }

    let mut config = UserConfig::default();
    if let Some(value) = map.get("focusApplication") {
        config.focus_application = value.parse().unwrap_or(config.focus_application);
    }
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
pub enum NotificationPosition {
    TopLeft,
    Top,
    TopRight,
    Center,
    BottomLeft,
    Bottom,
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

impl Default for NotificationPosition {
    fn default() -> Self {
        NotificationPosition::BottomRight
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
pub enum Theme {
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

impl Default for Theme {
    fn default() -> Self {
        Theme::Dark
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

fn normalize_region(region: CaptureRegion) -> CaptureRegion {
    CaptureRegion {
        x: region.x.max(0),
        y: region.y.max(0),
        width: region.width.max(1),
        height: region.height.max(1),
    }
}

fn normalize_colors(colors: Vec<PassColor>) -> Vec<PassColor> {
    colors
        .into_iter()
        .map(|c| PassColor {
            r: c.r,
            g: c.g,
            b: c.b,
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PassTemplate {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl PassTemplate {
    pub fn from_frame(frame: &crate::platform::FrameBuffer) -> Option<Self> {
        const TARGET_MAX: u32 = 32;
        const TARGET_MIN: u32 = 16;
        if frame.width == 0 || frame.height == 0 {
            return None;
        }
        let target = frame
            .width
            .min(frame.height)
            .min(TARGET_MAX)
            .max(TARGET_MIN);
        let data = downsample_grayscale(frame, target, target)?;
        Some(Self {
            width: target,
            height: target,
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
            let avg = if count == 0 {
                0
            } else {
                ((sum / count) / 3) as u8
            };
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
    use serde_json::json;

    use super::*;

    #[test]
    fn detection_defaults_when_missing() {
        let raw = json!({
            "focus_application": true,
            "notify_user": false,
            "notify_user_end_turn": false,
            "enable_song": false,
            "notification_position": "bottom_right",
            "theme": "dark"
        });

        let config: UserConfig = serde_json::from_value(raw).unwrap();
        assert!(config.detection.pass_region.is_none());
        assert!(config.aux_window.visible);
        assert!(config.aux_window.position.is_none());
    }

    #[test]
    fn pass_region_round_trips_in_config() {
        let original = UserConfig {
            detection: DetectionConfig {
                pass_region: Some(CaptureRegion {
                    x: 10,
                    y: 20,
                    width: 30,
                    height: 40,
                }),
                pass_colors: Some(vec![PassColor { r: 1, g: 2, b: 3 }]),
                pass_template: Some(PassTemplate {
                    width: 2,
                    height: 2,
                    data: vec![10, 20, 30, 40],
                }),
            },
            ..UserConfig::default()
        };

        let encoded = serde_json::to_string(&original).unwrap();
        let decoded: UserConfig = serde_json::from_str(&encoded).unwrap();

        assert_eq!(
            decoded.detection.pass_region,
            original.detection.pass_region
        );
        assert_eq!(
            decoded.detection.pass_colors,
            original.detection.pass_colors
        );
        assert_eq!(
            decoded.detection.pass_template,
            original.detection.pass_template
        );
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
    fn normalize_region_clamps_values() {
        let normalized = normalize_region(CaptureRegion {
            x: -5,
            y: -10,
            width: 0,
            height: -2,
        });

        assert_eq!(normalized.x, 0);
        assert_eq!(normalized.y, 0);
        assert_eq!(normalized.width, 1);
        assert_eq!(normalized.height, 1);
    }

    #[test]
    fn pass_template_from_frame_downsamples() {
        let frame = crate::platform::FrameBuffer {
            width: 2,
            height: 2,
            pixels: vec![
                0, 0, 0, 255, // black
                255, 255, 255, 255, // white
                30, 60, 90, 255, // mixed
                10, 20, 30, 255, // darker
            ],
        };
        let template = PassTemplate::from_frame(&frame).expect("template");
        assert!(template.width >= 16 && template.width <= 32);
        assert_eq!(template.width, template.height);
        assert!(!template.data.is_empty());
    }
}
