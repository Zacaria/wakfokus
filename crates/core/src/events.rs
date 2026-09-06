use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::platform::{PermissionState, WindowHandle, WindowInfo};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowSnapshot {
    pub handle: WindowHandle,
    pub title: String,
    pub character_name: String,
    pub is_player_turn: bool,
    pub last_update: DateTime<Utc>,
    pub detection: DetectionSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSnapshot {
    pub permission: PermissionState,
    pub windows: Vec<WindowSnapshot>,
}

impl RuntimeSnapshot {
    pub fn empty(permission: PermissionState) -> Self {
        Self {
            permission,
            windows: Vec::new(),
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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DetectionSnapshot {
    pub in_fight: bool,
    pub boutique_match: bool,
    pub pa_pm_match: bool,
    pub timeline_pass: bool,
    pub timeline_allies: bool,
    pub timeline_opponents: bool,
    pub pass_similarity: Option<f32>,
    pub pass_preview_width: Option<u32>,
    pub pass_preview_height: Option<u32>,
    pub pass_preview_rgba: Option<Vec<u8>>,
    pub name_ocr_text: Option<String>,
    pub name_ocr_confidence: Option<f32>,
    pub raw_name_ocr_text: Option<String>,
    pub raw_name_ocr_confirmed: bool,
    pub raw_name_ocr_count: u32,
    pub overlay_show_pass_preview: bool,
    pub overlay_show_pass_similarity: bool,
    pub overlay_show_check_flash: bool,
    pub overlay_show_fight_flag: bool,
    pub overlay_show_pass_flag: bool,
}
