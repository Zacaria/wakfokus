use crate::events::TurnEvent;
use chrono::Utc;
use directories::BaseDirs;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

static TELEMETRY_LOG: Lazy<Mutex<Option<File>>> = Lazy::new(|| {
    let path = default_log_path();
    let file = OpenOptions::new().create(true).append(true).open(path).ok();
    Mutex::new(file)
});

fn default_log_path() -> PathBuf {
    let base = BaseDirs::new()
        .map(|b| b.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let mut dir = base;
    dir.push(".wakfocus");
    let _ = std::fs::create_dir_all(&dir);
    dir.push("telemetry.log");
    dir
}

pub fn log_event(event: &TurnEvent) {
    let mut guard = TELEMETRY_LOG.lock();
    if let Some(file) = guard.as_mut() {
        let (kind, detail) = summarize(event);
        let line = format!("{}\t{}\t{}\n", Utc::now().to_rfc3339(), kind, detail);
        let _ = file.write_all(line.as_bytes());
    }
}

fn summarize(event: &TurnEvent) -> (&'static str, String) {
    match event {
        TurnEvent::PlayerTurn {
            window,
            character_name,
            ..
        } => (
            "player_turn",
            format!("{} ({})", character_name, window.title),
        ),
        TurnEvent::ActiveCharacterObserved {
            window,
            character_name,
            ..
        } => (
            "active_character_observed",
            format!("{} ({})", character_name, window.title),
        ),
        TurnEvent::ActiveCharacterCleared { .. } => ("active_character_cleared", String::new()),
        TurnEvent::EndTurn {
            window,
            character_name,
            ..
        } => ("end_turn", format!("{} ({})", character_name, window.title)),
        TurnEvent::PermissionRequired(state) => ("permission_required", format!("{:?}", state)),
        TurnEvent::PermissionRestored => ("permission_restored", String::new()),
    }
}

/// Read the last `limit` lines from the telemetry log, if it exists.
pub fn read_recent(limit: usize) -> Vec<String> {
    let path = default_log_path();
    let file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };

    let reader = BufReader::new(file);
    let mut lines = Vec::new();
    for line in reader.lines().flatten() {
        lines.push(line);
    }

    if lines.len() > limit {
        lines[lines.len() - limit..].to_vec()
    } else {
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_character_clear_has_an_explicit_telemetry_kind() {
        let event = TurnEvent::ActiveCharacterCleared {
            timestamp: Utc::now(),
        };

        assert_eq!(
            summarize(&event),
            ("active_character_cleared", String::new())
        );
    }
}
