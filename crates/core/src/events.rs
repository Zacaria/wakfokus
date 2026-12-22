use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::platform::{PermissionState, WindowHandle, WindowInfo};

/// What the OCR method last saw in a window.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScreenReading {
    pub in_fight: bool,
    pub pass_visible: bool,
    pub pass_similarity: Option<f32>,
    pub name_read: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowSnapshot {
    pub handle: WindowHandle,
    pub title: String,
    pub character_name: String,
    pub is_player_turn: bool,
    pub last_update: DateTime<Utc>,
    pub in_fight: bool,
    /// Set with the OCR method only.
    pub screen: Option<ScreenReading>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSnapshot {
    pub permission: PermissionState,
    pub windows: Vec<WindowSnapshot>,
    /// OCR is selected but the text models are not installed.
    pub ocr_models_missing: bool,
}

impl RuntimeSnapshot {
    pub fn empty(permission: PermissionState) -> Self {
        Self {
            permission,
            windows: Vec::new(),
            ocr_models_missing: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TurnEvent {
    PlayerTurn {
        window: WindowInfo,
        character_name: String,
        timestamp: DateTime<Utc>,
    },
    ActiveCharacterObserved {
        window: WindowInfo,
        character_name: String,
        timestamp: DateTime<Utc>,
    },
    ActiveCharacterCleared {
        timestamp: DateTime<Utc>,
    },
    EndTurn {
        window: WindowInfo,
        character_name: String,
        timestamp: DateTime<Utc>,
    },
    PermissionRequired(PermissionState),
    PermissionRestored,
}
