use std::fs;
use std::io::Write;
use std::path::Path;

use tempfile::{NamedTempFile, TempDir};
use wakfocus_combat_meter::{
    candidate_log_paths, CombatMeter, EncounterStatus, LogTailer, MetricKind,
};

fn replay_fixture(name: &str) -> CombatMeter {
    let content = fs::read_to_string(format!("tests/fixtures/{name}")).unwrap();
    let mut meter = CombatMeter::default();
    for line in content.lines() {
        meter.process_line(line);
    }
    meter
}

#[test]
fn aggregates_direct_metrics_and_encounter_lifecycle() {
    let meter = replay_fixture("direct-combat.log");
    let snapshot = meter.snapshot();

    assert_eq!(snapshot.status, EncounterStatus::Ended);
    assert!(!snapshot.partial);
    assert_eq!(snapshot.players.len(), 2);

    let nim = snapshot
        .players
        .iter()
        .find(|player| player.name == "Nim-Aster")
        .unwrap();
    assert_eq!(nim.breed, Some(8));
    assert_eq!(nim.damage_dealt, 120);
    assert_eq!(nim.damage_received, 70);

    let fae = snapshot
        .players
        .iter()
        .find(|player| player.name == "Fae-Lin")
        .unwrap();
    assert_eq!(fae.damage_dealt, 70);
    assert_eq!(fae.damage_received, 120);
    assert_eq!(fae.healing, 35);
    assert_eq!(fae.shields, 40);
}

#[test]
fn preserves_partial_encounter_data_and_ignores_malformed_lines() {
    let mut meter = replay_fixture("partial-combat.log");
    meter.process_line("[Information (combat)] Rook: -not-a-number PV");
    meter.process_line("java.lang.IllegalStateException: ignored stack trace");

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.status, EncounterStatus::Partial);
    assert!(snapshot.partial);
    assert_eq!(snapshot.players.len(), 1);
    assert_eq!(snapshot.players[0].damage_dealt, 25);
}

#[test]
fn ended_encounter_does_not_leak_into_late_partial_data() {
    let mut meter = replay_fixture("direct-combat.log");
    assert_eq!(meter.snapshot().players.len(), 2);

    meter.process_line("[Information (combat)] Unknown lance le sort Reprise");

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.status, EncounterStatus::Partial);
    assert!(snapshot.players.is_empty());
}

#[test]
fn pause_blocks_mutation_until_resumed() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    meter.set_paused(true);
    meter.process_line(
        "[_FL_] join the fight at fightId=1 Fae-Lin breed : 7 [102] isControlledByAI=false",
    );
    assert_eq!(meter.snapshot().status, EncounterStatus::Paused);
    assert!(meter.snapshot().players.is_empty());

    meter.set_paused(false);
    meter.process_line(
        "[_FL_] join the fight at fightId=1 Fae-Lin breed : 7 [102] isControlledByAI=false",
    );
    assert_eq!(meter.snapshot().status, EncounterStatus::Active);
    assert_eq!(meter.snapshot().players.len(), 1);
}

#[test]
fn pause_still_tracks_encounter_boundaries() {
    let mut meter = replay_fixture("direct-combat.log");
    assert_eq!(meter.snapshot().players.len(), 2);

    meter.set_paused(true);
    meter.process_line("CREATION DU COMBAT");
    meter.set_paused(false);

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.status, EncounterStatus::Active);
    assert!(snapshot.players.is_empty());
}

#[test]
fn player_metric_values_are_explicit() {
    let meter = replay_fixture("direct-combat.log");
    let fae = meter
        .snapshot()
        .players
        .into_iter()
        .find(|player| player.name == "Fae-Lin")
        .unwrap();
    assert_eq!(fae.metric(MetricKind::Dealt), 70);
    assert_eq!(fae.metric(MetricKind::Received), 120);
    assert_eq!(fae.metric(MetricKind::Healing), 35);
    assert_eq!(fae.metric(MetricKind::Shields), 40);
}

#[test]
fn parses_grouped_combat_amounts() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[_FL_] join the fight at fightId=1 Fae-Lin breed : 7 [102] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Colère",
        "[Information (combat)] Fae-Lin: -1 069 PV (Feu)",
        "[Information (combat)] Fae-Lin: +2\u{202f}345 PV",
        "[Information (combat)] Fae-Lin: 3 210 Armure",
    ] {
        meter.process_line(line);
    }

    let snapshot = meter.snapshot();
    let nim = snapshot
        .players
        .iter()
        .find(|player| player.name == "Nim-Aster")
        .unwrap();
    let fae = snapshot
        .players
        .iter()
        .find(|player| player.name == "Fae-Lin")
        .unwrap();
    assert_eq!(nim.damage_dealt, 1_069);
    assert_eq!(nim.healing, 2_345);
    assert_eq!(nim.shields, 3_210);
    assert_eq!(fae.damage_received, 1_069);
}

#[test]
fn caps_player_rosters_from_untrusted_log_input() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    for player_id in 0..100 {
        meter.process_line(&format!(
            "[_FL_] join the fight at fightId=1 Player-{player_id} breed : 8 [{player_id}] isControlledByAI=false"
        ));
    }

    assert_eq!(meter.snapshot().players.len(), 64);
}

#[test]
fn tailer_reads_appends_once_and_recovers_from_truncation() {
    let mut file = NamedTempFile::new().unwrap();
    writeln!(file, "first").unwrap();
    file.flush().unwrap();

    let mut tailer = LogTailer::from_start(file.path()).unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["first"]);
    assert!(tailer.read_available().unwrap().is_empty());

    writeln!(file, "second").unwrap();
    file.flush().unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["second"]);

    fs::write(file.path(), "replacement\n").unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["replacement"]);
}

#[test]
fn tailer_discards_an_unbounded_partial_line() {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(&vec![b'x'; 70 * 1024]).unwrap();
    file.flush().unwrap();

    let mut tailer = LogTailer::from_start(file.path()).unwrap();
    assert!(tailer.read_available().unwrap().is_empty());

    writeln!(file, "suffix that must also be discarded").unwrap();
    writeln!(file, "valid line").unwrap();
    file.flush().unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["valid line"]);
}

#[test]
fn tailer_detects_file_replacement_rotation() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("wakfu.log");
    fs::write(&path, "first\n").unwrap();
    let mut tailer = LogTailer::from_start(&path).unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["first"]);

    fs::rename(&path, directory.path().join("wakfu.log.1")).unwrap();
    fs::write(&path, "replacement\n").unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["replacement"]);
}

#[test]
fn tail_new_ignores_existing_history() {
    let mut file = NamedTempFile::new().unwrap();
    writeln!(file, "history").unwrap();
    file.flush().unwrap();

    let mut tailer = LogTailer::tail_new(file.path()).unwrap();
    assert!(tailer.read_available().unwrap().is_empty());

    writeln!(file, "new line").unwrap();
    file.flush().unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["new line"]);
}

#[test]
fn macos_log_candidates_include_the_live_zaap_location() {
    let candidates = candidate_log_paths(Some(Path::new("/Users/example")), None);
    assert!(candidates.contains(
        &Path::new("/Users/example/Library/Logs/zaap/wakfu/logs/wakfu.log").to_path_buf()
    ));
}
