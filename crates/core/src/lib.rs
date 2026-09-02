pub mod config;
pub mod events;
pub mod platform;
pub mod rules;
pub mod runtime;
pub mod state;
pub mod telemetry;

#[cfg(test)]
pub mod tests;

pub use config::{
    ConfigPaths, ConfigStore, KikimeterConfig, NotificationPosition, Theme, UserConfig,
};
pub use events::{RuntimeSnapshot, TurnEvent};
pub use platform::{
    CaptureRegion, FrameBuffer, PermissionState, Platform, Rect, WindowHandle, WindowInfo,
};
pub use runtime::{FocusRuntime, FocusRuntimeHandle};
