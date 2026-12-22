use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct WindowHandle(pub u64);

impl WindowHandle {
    pub fn new(value: u64) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.width.max(0)
    }

    pub fn height(&self) -> i32 {
        self.height.max(0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub handle: WindowHandle,
    pub title: String,
    pub bounds: Rect,
}

impl WindowInfo {
    pub fn character_name(&self) -> String {
        let parts: Vec<&str> = self.title.split("- WAKFU").collect();
        parts
            .first()
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| self.title.clone())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum PermissionState {
    #[default]
    Granted,
    ScreenRecordingRequired,
    AccessibilityRequired,
    Unknown,
}

pub trait Platform: Send + Sync {
    fn name(&self) -> &'static str;
    /// Returns a human-readable identity for the foreground application or window.
    ///
    /// macOS exposes the active application name while Windows exposes the
    /// foreground top-level window title. Callers must therefore treat this as
    /// an identity hint rather than a stable executable identifier.
    fn foreground_identity(&self) -> anyhow::Result<Option<String>>;
    fn enumerate_windows(&self) -> anyhow::Result<Vec<WindowInfo>>;
    fn focus_window(&self, handle: WindowHandle) -> anyhow::Result<()>;
    fn permission_state(&self) -> PermissionState {
        PermissionState::Granted
    }
}
