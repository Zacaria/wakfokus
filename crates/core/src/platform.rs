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
pub struct CaptureRegion {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl CaptureRegion {
    pub fn clamp(&self, bounds: &Rect) -> Self {
        let width = self.width.min(bounds.width()).max(1);
        let height = self.height.min(bounds.height()).max(1);
        let max_x = (bounds.width() - width).max(0);
        let max_y = (bounds.height() - height).max(0);
        let x = self.x.clamp(0, max_x);
        let y = self.y.clamp(0, max_y);
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl FrameBuffer {
    pub fn as_slice(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns the stride (bytes per row) if the buffer includes padding; falls back to width*4.
    pub fn row_stride(&self) -> usize {
        if self.height == 0 {
            return self.width as usize * 4;
        }
        self.pixels
            .len()
            .checked_div(self.height as usize)
            .unwrap_or(self.width as usize * 4)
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
    /// Pixels of a window region, relative to the window. Used by the OCR method only.
    fn capture_region(
        &self,
        handle: WindowHandle,
        region: CaptureRegion,
    ) -> anyhow::Result<FrameBuffer>;
    /// Screen recording is only required when `needs_capture` is true.
    fn permission_state(&self, _needs_capture: bool) -> PermissionState {
        PermissionState::Granted
    }
}
