//! Screen detection used by the OCR method.

use std::time::Instant;

use crate::config::DetectionConfig;
use crate::events::ScreenReading;
use crate::platform::{Platform, WindowHandle, WindowInfo};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ScreenFact {
    /// A fight started or ended on screen, all windows considered.
    Fight(bool),
    /// The « Passer » button appeared in this window.
    PassShown(WindowHandle),
    /// The « Passer » button left this window.
    PassGone(WindowHandle),
    /// A new confirmed name was read in this window.
    NameRead { text: String, window: WindowHandle },
}

pub(crate) struct ScreenDetector;

impl ScreenDetector {
    /// Loads the text models. Without them only the « Passer » button is detected.
    pub(crate) fn new() -> Self {
        Self
    }
    pub(crate) fn models_missing(&self) -> bool {
        true
    }
    pub(crate) fn reading(&self, _window: WindowHandle) -> Option<ScreenReading> {
        None
    }
    /// Looks once at every window and returns what changed since the last scan.
    pub(crate) fn scan(
        &mut self,
        _platform: &dyn Platform,
        _windows: &[WindowInfo],
        _detection: &DetectionConfig,
        _now: Instant,
    ) -> Vec<ScreenFact> {
        Vec::new()
    }
}
