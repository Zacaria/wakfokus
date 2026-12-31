use chrono::{DateTime, Utc};
use serde::Serialize;
use std::{
    path::Path,
    time::{Duration, Instant},
};
use wakfocus_combat_meter::turns::{is_network_line, TurnStart, TurnTracker};
use wakfocus_core::{turn_log, TurnMethod, UserConfig};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TurnFollowPayload {
    pub enabled: bool,
    pub java_option: String,
    pub signal: Signal,
    pub last_character: Option<String>,
    pub last_turn_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub game_dir: Option<String>,
    pub needs_accessibility: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    Off,
    Missing,
    Waiting,
    Received,
}

pub struct TurnSignal {
    last_network: Option<Instant>,
    turn_seen: bool,
    last_character: Option<String>,
    last_turn_at: Option<DateTime<Utc>>,
    java_option: String,
    game_dir: Option<String>,
    error: Option<String>,
}

impl TurnSignal {
    pub fn new(java_option: String) -> Self {
        Self {
            last_network: None,
            turn_seen: false,
            last_character: None,
            last_turn_at: None,
            java_option,
            game_dir: None,
            error: None,
        }
    }
    pub fn network_seen(&mut self, now: Instant) {
        self.last_network = Some(now);
    }
    pub fn turn_read(&mut self, turn: &TurnStart, now: Instant, at: DateTime<Utc>) {
        self.network_seen(now);
        self.turn_seen = true;
        if !turn.controlled_by_ai {
            self.last_character = Some(turn.name.clone());
            self.last_turn_at = Some(at);
        }
    }
    pub fn set_game_dir(&mut self, dir: Option<&Path>) {
        self.game_dir = dir.map(|p| p.to_string_lossy().into_owned());
    }
    pub fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }
    pub fn payload(&self, follow_turn: bool, needed: bool, now: Instant) -> TurnFollowPayload {
        let signal = if !needed {
            Signal::Off
        } else if !self
            .last_network
            .is_some_and(|last| now.saturating_duration_since(last) <= Duration::from_secs(300))
        {
            Signal::Missing
        } else if self.turn_seen {
            Signal::Received
        } else {
            Signal::Waiting
        };
        TurnFollowPayload {
            enabled: follow_turn,
            java_option: self.java_option.clone(),
            signal,
            last_character: self.last_character.clone(),
            last_turn_at: self.last_turn_at,
            error: self.error.clone(),
            game_dir: self.game_dir.clone(),
            needs_accessibility: cfg!(target_os = "macos"),
        }
    }
}

pub fn log_needed_for_turns(config: &UserConfig) -> bool {
    config.turn_method == TurnMethod::Journal
        && (config.follow_turn
            || config.notify_user
            || config.notify_user_end_turn
            || config.enable_song)
}

pub struct BatchFacts {
    pub combat_lines: Vec<String>,
    pub network_seen: bool,
    pub last_turn: Option<TurnStart>,
    pub turns: Vec<TurnStart>,
    #[cfg(test)]
    pub in_fight: bool,
}

pub fn split_batch(tracker: &mut TurnTracker, lines: Vec<String>) -> BatchFacts {
    let mut combat_lines = Vec::new();
    let mut network_seen = false;
    let mut turns = Vec::new();
    for line in lines {
        if let Some(turn) = tracker.observe(&line) {
            turns.push(turn);
        }
        if is_network_line(&line) {
            network_seen = true;
        } else {
            combat_lines.push(line);
        }
    }
    let in_fight = tracker.in_fight();
    let last_turn = if in_fight {
        turns.last().cloned()
    } else {
        None
    };
    BatchFacts {
        combat_lines,
        network_seen,
        last_turn,
        turns,
        #[cfg(test)]
        in_fight,
    }
}

pub fn prepare_turn_log(game_dir: Option<&Path>, dir: &Path, own: &Path) -> Option<String> {
    let Some(game) = game_dir.filter(|p| p.join("log4j.properties").is_file()) else {
        return Some("Wakfu est introuvable. Indiquez son dossier dans la mise en route.".into());
    };
    if !turn_log::java_option_is_usable(dir) {
        return Some("Le dossier du réglage contient une espace dans son chemin : le lanceur ne peut pas lire l'option.".into());
    }
    let result = (|| -> std::io::Result<()> {
        if dir != own {
            // Never create a directory inside the game, including through a parent symlink.
            let parent = dir.parent().ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "dossier sans parent")
            })?;
            if std::fs::canonicalize(parent)?.starts_with(std::fs::canonicalize(game)?) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "le dossier du réglage est dans celui du jeu",
                ));
            }
            wakfocus_core::private_dir::create_private_dir(dir)?;
        }
        turn_log::write_turn_log_config(&game.join("log4j.properties"), dir)?;
        Ok(())
    })();
    result
        .err()
        .map(|error| format!("Impossible de préparer le réglage du signal : {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::{fs, time::Duration};

    fn turn(name: &str, ai: bool) -> TurnStart {
        TurnStart {
            fight_id: 9001,
            fighter_id: -1001,
            name: name.into(),
            controlled_by_ai: ai,
        }
    }
    fn join(id: i64, name: &str, ai: bool) -> String {
        format!("INFO 01:31:17,287 [_FL_] fightId=9001 {name} breed : 7 [{id}] isControlledByAI={ai} obstacleId : 2")
    }
    fn line(time: &str, id: i64) -> String {
        format!("DEBUG {time} (io.netty.channel.DefaultChannelPipeline:1131) - Discarded inbound message Foo@abcdef{{a={id}, b=5000, c=4, d=-1, e=9001, z=Bar@123abc}}")
    }
    #[test]
    fn signal_transitions_and_expiry() {
        let now = Instant::now();
        let at = Utc.timestamp_opt(123456, 0).unwrap();
        let mut s = TurnSignal::new("option".into());
        assert_eq!(s.payload(true, false, now).signal, Signal::Off);
        assert_eq!(s.payload(true, true, now).signal, Signal::Missing);
        s.network_seen(now);
        assert_eq!(s.payload(false, true, now).signal, Signal::Waiting);
        s.turn_read(&turn("Nim-Aster", false), now, at);
        let p = s.payload(true, true, now);
        assert_eq!(p.signal, Signal::Received);
        assert_eq!(p.last_character.as_deref(), Some("Nim-Aster"));
        assert_eq!(p.last_turn_at, Some(at));
        s.turn_read(&turn("Rook", true), now, at + chrono::Duration::seconds(1));
        let p = s.payload(true, true, now);
        assert_eq!(p.last_character.as_deref(), Some("Nim-Aster"));
        assert_eq!(p.last_turn_at, Some(at));
        assert_eq!(
            s.payload(true, true, now + Duration::from_secs(300)).signal,
            Signal::Received
        );
        assert_eq!(
            s.payload(true, true, now + Duration::from_secs(301)).signal,
            Signal::Missing
        );
        s.network_seen(now + Duration::from_secs(301));
        assert_eq!(
            s.payload(true, true, now + Duration::from_secs(301)).signal,
            Signal::Received
        );
        s.set_error(Some("error".into()));
        assert_eq!(s.payload(false, false, now).error.as_deref(), Some("error"));
        s.set_error(None);
        assert!(s.payload(false, false, now).error.is_none());
    }
    #[test]
    fn ai_turn_alone_is_received_without_character() {
        let now = Instant::now();
        let mut s = TurnSignal::new("option".into());
        s.turn_read(&turn("Rook", true), now, Utc::now());
        let p = s.payload(true, true, now);
        assert_eq!(p.signal, Signal::Received);
        assert_eq!(p.last_character, None);
        assert_eq!(p.last_turn_at, None);
    }
    #[test]
    fn json_contract() {
        let now = Instant::now();
        let mut s = TurnSignal::new("option".into());
        let p = s.payload(false, false, now);
        assert_eq!(
            serde_json::to_value(p).unwrap(),
            serde_json::json!({"enabled":false,"java_option":"option","signal":"off","last_character":null,"last_turn_at":null,"error":null,"game_dir":null,"needs_accessibility":cfg!(target_os="macos")})
        );
        for (signal, expected) in [
            (Signal::Off, "off"),
            (Signal::Missing, "missing"),
            (Signal::Waiting, "waiting"),
            (Signal::Received, "received"),
        ] {
            assert_eq!(serde_json::to_value(signal).unwrap(), expected);
        }
        s.network_seen(now);
    }
    #[test]
    fn all_settings_request_logs_independently() {
        let mut c = UserConfig {
            follow_turn: false,
            ..Default::default()
        };
        assert!(!log_needed_for_turns(&c));
        c.follow_turn = true;
        assert!(log_needed_for_turns(&c));
        c.follow_turn = false;
        c.notify_user = true;
        assert!(log_needed_for_turns(&c));
        c.notify_user = false;
        c.notify_user_end_turn = true;
        assert!(log_needed_for_turns(&c));
        c.notify_user_end_turn = false;
        c.enable_song = true;
        assert!(log_needed_for_turns(&c));
    }
    #[test]
    fn ocr_turns_do_not_need_the_log_even_with_all_turn_options() {
        let mut c = UserConfig {
            turn_method: TurnMethod::Ocr,
            follow_turn: true,
            notify_user: true,
            notify_user_end_turn: true,
            enable_song: true,
            ..Default::default()
        };
        c.kikimeter.enabled = true;
        assert!(!log_needed_for_turns(&c));
        assert!(super::super::log_needed(&c));
    }
    #[test]
    fn network_only_and_multiple_turns() {
        let mut t = TurnTracker::default();
        let n = line("01:31:20,000", -1001);
        let facts = split_batch(&mut t, vec![n.clone()]);
        assert!(facts.network_seen);
        assert!(facts.combat_lines.is_empty());
        assert!(facts.turns.is_empty());
        assert!(!facts.in_fight);
        let a = join(-1001, "Nim-Aster", false);
        let b = join(-1002, "Fae-Lin", false);
        let facts = split_batch(
            &mut t,
            vec![a.clone(), b.clone(), n, line("01:31:21,000", -1002)],
        );
        assert_eq!(facts.combat_lines, vec![a, b]);
        assert!(facts.in_fight);
        assert_eq!(facts.turns.len(), 2);
        assert_eq!(facts.last_turn.unwrap().name, "Fae-Lin");
    }
    #[test]
    fn end_clears_last_but_new_encounter_restores_it() {
        let mut t = TurnTracker::default();
        let end = "[FIGHT] End fight with id 9001".to_string();
        let facts = split_batch(
            &mut t,
            vec![
                join(-1001, "Nim-Aster", false),
                line("01:31:20,000", -1001),
                end.clone(),
            ],
        );
        assert_eq!(facts.turns.len(), 1);
        assert!(facts.last_turn.is_none());
        assert!(!facts.in_fight);
        let facts = split_batch(
            &mut t,
            vec![
                end,
                join(-1002, "Fae-Lin", false),
                line("01:31:25,000", -1002),
            ],
        );
        assert!(facts.in_fight);
        assert_eq!(facts.last_turn.unwrap().name, "Fae-Lin");
    }
    #[test]
    fn prepare_copies_and_reports_errors() {
        let root = std::env::temp_dir().join(format!("wakfocus-follow-{}", std::process::id()));
        fs::create_dir_all(root.join("game")).unwrap();
        let src = root.join("game/log4j.properties");
        let out = root.join("output");
        assert_eq!(
            prepare_turn_log(None, &out, &out).as_deref(),
            Some("Wakfu est introuvable. Indiquez son dossier dans la mise en route.")
        );
        fs::write(&src, b"original=true\n").unwrap();
        let game = root.join("game");
        let home = root.join("Jean Dupont");
        let dir = turn_log::turn_log_location(&home, &root, "123");
        assert!(turn_log::java_option_is_usable(&dir));
        assert_eq!(
            prepare_turn_log(Some(&game), &dir, &turn_log::turn_log_dir(&home)),
            None
        );
        assert!(dir
            .join("com/ankamagames/wakfu/client/log4j.properties")
            .is_file());
        assert_eq!(fs::read(&src).unwrap(), b"original=true\n");
        let spaced = root.join("with space");
        assert_eq!(prepare_turn_log(Some(&game), &spaced, &spaced).as_deref(), Some("Le dossier du réglage contient une espace dans son chemin : le lanceur ne peut pas lire l'option."));
        for own in [game.join("nested"), out.clone()] {
            assert!(prepare_turn_log(Some(&game), &game.join("nested"), &own)
                .unwrap()
                .starts_with("Impossible de préparer le réglage du signal : "));
            assert!(!game.join("nested").exists());
        }
        assert_eq!(prepare_turn_log(Some(&game), &out, &out), None);
        let bytes = fs::read(out.join("com/ankamagames/wakfu/client/log4j.properties")).unwrap();
        assert_eq!(
            bytes,
            wakfocus_core::turn_log::render_turn_log_config(b"original=true\n")
        );
        fs::remove_dir_all(root).unwrap();
    }
}
