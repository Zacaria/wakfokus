use crate::events::TurnEvent;
use chrono::Utc;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

static TELEMETRY_LOG: Lazy<Mutex<Option<File>>> = Lazy::new(|| {
    let path = default_log_path();
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok();
    Mutex::new(file)
});

fn default_log_path() -> PathBuf {
    let mut dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    dir.push(".wakfocus");
    let _ = std::fs::create_dir_all(&dir);
    dir.push("telemetry.log");
    dir
}

pub fn log_event(event: &TurnEvent) {
    let mut guard = TELEMETRY_LOG.lock();
    if let Some(file) = guard.as_mut() {
        let line = format!("{}\t{:?}\n", Utc::now().to_rfc3339(), summarize(event));
        let _ = file.write_all(line.as_bytes());
    }
}

fn summarize(event: &TurnEvent) -> (&'static str, String) {
    match event {
        TurnEvent::PlayerTurn { window, character_name, .. } => (
            "player_turn",
            format!("{} ({})", character_name, window.title),
        ),
        TurnEvent::EndTurn { window, character_name, .. } => (
            "end_turn",
            format!("{} ({})", character_name, window.title),
        ),
        TurnEvent::PermissionRequired(state) => ("permission_required", format!("{:?}", state)),
        TurnEvent::PermissionRestored => ("permission_restored", String::new()),
    }
}
