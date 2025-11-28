use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};

use crate::events::DetectionSnapshot;
use crate::platform::{WindowHandle, WindowInfo};

#[derive(Debug, Clone)]
pub struct WindowTurnState {
    pub character_name: String,
    pub is_player_turn: bool,
    pub end_turn_sent: bool,
    pub last_update: DateTime<Utc>,
    pub detection: DetectionSnapshot,
    pub last_name_scan: Option<std::time::Instant>,
    pub last_name_text: Option<String>,
    pub last_name_confidence: Option<f32>,
    pub ocr_pending_text: Option<String>,
    pub ocr_pending_count: u32,
    pub ocr_raw_text: Option<String>,
}

impl WindowTurnState {
    pub fn new(info: &WindowInfo) -> Self {
        Self {
            character_name: info.character_name(),
            is_player_turn: false,
            end_turn_sent: false,
            last_update: Utc::now(),
            detection: DetectionSnapshot::default(),
            last_name_scan: None,
            last_name_text: None,
            last_name_confidence: None,
            ocr_pending_text: None,
            ocr_pending_count: 0,
            ocr_raw_text: None,
        }
    }

    pub fn set_player_turn(&mut self, value: bool) {
        self.is_player_turn = value;
        if value {
            self.end_turn_sent = false;
        }
        self.last_update = Utc::now();
    }

    pub fn set_character_name(&mut self, name: String) {
        if self.character_name != name {
            self.character_name = name;
        }
        self.last_update = Utc::now();
    }

    pub fn mark_end_turn(&mut self) -> bool {
        if self.is_player_turn && !self.end_turn_sent {
            self.is_player_turn = false;
            self.end_turn_sent = true;
            self.last_update = Utc::now();
            return true;
        }
        false
    }

    pub fn set_detection(&mut self, detection: DetectionSnapshot) {
        self.detection = detection;
    }
}

#[derive(Default)]
pub struct TurnStateMap {
    entries: HashMap<WindowHandle, WindowTurnState>,
}

impl TurnStateMap {
    pub fn upsert(&mut self, info: &WindowInfo) -> &mut WindowTurnState {
        self.entries
            .entry(info.handle)
            .or_insert_with(|| WindowTurnState::new(info))
    }

    pub fn mark_missing(&mut self, active: &HashSet<WindowHandle>) {
        self.entries.retain(|handle, _| active.contains(handle));
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&WindowHandle, &mut WindowTurnState)> {
        self.entries.iter_mut()
    }

    pub fn get(&self, handle: &WindowHandle) -> Option<&WindowTurnState> {
        self.entries.get(handle)
    }

    pub fn any_player_turn(&self) -> bool {
        self.entries.values().any(|state| state.is_player_turn)
    }

    pub fn set_all_not_player(&mut self) {
        for state in self.entries.values_mut() {
            state.is_player_turn = false;
        }
    }
}
