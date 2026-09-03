use std::fs;

use tempfile::TempDir;
use wakfocus_combat_meter::{
    CharacterHistoryStore, EncounterSnapshot, EncounterStatus, PlayerStats,
};

fn completed_player(damage: u64, kos: u64) -> EncounterSnapshot {
    EncounterSnapshot {
        status: EncounterStatus::Ended,
        partial: false,
        players: vec![PlayerStats {
            name: "Nim-Aster".to_string(),
            breed: Some(8),
            player_id: Some(101),
            damage_dealt: damage,
            eliminations: 2,
            suffered_kos: kos,
            ..PlayerStats::default()
        }],
        ignored_lines: 0,
    }
}

#[test]
fn lifetime_history_persists_complete_fights_and_character_controls() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("kikimeter-history.json");
    let mut history = CharacterHistoryStore::open(&path).unwrap();

    history
        .record_completed_encounter(&completed_player(120, 1))
        .unwrap();
    history
        .record_completed_encounter(&completed_player(80, 0))
        .unwrap();
    history
        .record_completed_encounter(&EncounterSnapshot {
            status: EncounterStatus::Partial,
            partial: true,
            players: completed_player(999, 9).players,
            ignored_lines: 0,
        })
        .unwrap();
    assert!(history.set_class_override("Nim-Aster", Some(9)).unwrap());

    let reopened = CharacterHistoryStore::open(&path).unwrap();
    let character = &reopened.snapshot().characters[0];
    assert_eq!(character.name, "Nim-Aster");
    assert_eq!(character.detected_breed, Some(8));
    assert_eq!(character.class_override, Some(9));
    assert_eq!(character.damage_dealt, 200);
    assert_eq!(character.fights, 2);
    assert_eq!(character.eliminations, 4);
    assert_eq!(character.suffered_kos, 1);

    let mut reopened = reopened;
    assert!(reopened.reset_character("Nim-Aster").unwrap());
    let reset = &reopened.snapshot().characters[0];
    assert_eq!(reset.damage_dealt, 0);
    assert_eq!(reset.fights, 0);
    assert_eq!(reset.eliminations, 0);
    assert_eq!(reset.suffered_kos, 0);
    assert_eq!(reset.class_override, Some(9));

    assert!(reopened.delete_character("Nim-Aster").unwrap());
    assert!(CharacterHistoryStore::open(&path)
        .unwrap()
        .snapshot()
        .characters
        .is_empty());
}

#[test]
fn observed_players_are_available_before_the_fight_completes() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("kikimeter-history.json");
    let mut store = CharacterHistoryStore::open(path).unwrap();
    assert_eq!(store.revision(), 0);

    let player = PlayerStats {
        name: "Fae-Lin".to_string(),
        breed: Some(7),
        player_id: Some(102),
        ..PlayerStats::default()
    };
    store
        .observe_players(std::slice::from_ref(&player))
        .unwrap();
    assert_eq!(store.revision(), 1);
    store.observe_players(&[player]).unwrap();
    assert_eq!(store.revision(), 1);

    let character = &store.snapshot().characters[0];
    assert_eq!(character.name, "Fae-Lin");
    assert_eq!(character.detected_breed, Some(7));
    assert_eq!(character.fights, 0);
}

#[test]
fn reset_and_delete_are_isolated_to_the_selected_character() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("kikimeter-history.json");
    let mut store = CharacterHistoryStore::open(path).unwrap();
    let mut encounter = completed_player(120, 1);
    encounter.players.push(PlayerStats {
        name: "Fae-Lin".to_string(),
        breed: Some(7),
        player_id: Some(102),
        damage_dealt: 90,
        ..PlayerStats::default()
    });
    store.record_completed_encounter(&encounter).unwrap();

    assert!(store.reset_character("Nim-Aster").unwrap());
    let fae = store
        .snapshot()
        .characters
        .into_iter()
        .find(|character| character.name == "Fae-Lin")
        .unwrap();
    assert_eq!(fae.damage_dealt, 90);
    assert_eq!(fae.fights, 1);

    assert!(store.delete_character("Nim-Aster").unwrap());
    assert_eq!(store.snapshot().characters.len(), 1);
    assert_eq!(store.snapshot().characters[0].name, "Fae-Lin");
}

#[test]
fn future_history_versions_are_rejected_without_overwriting_the_file() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("kikimeter-history.json");
    let future_history = r#"{
  "version": 99,
  "characters": [{"name": "Future-Aster", "future_total": 1234}]
}"#;
    fs::write(&path, future_history).unwrap();

    let error = CharacterHistoryStore::open(&path).unwrap_err();
    assert!(error
        .to_string()
        .contains("unsupported Kikimeter history version 99"));
    assert_eq!(fs::read_to_string(path).unwrap(), future_history);
}

#[test]
fn existing_history_without_eliminations_loads_with_a_zero_default() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("kikimeter-history.json");
    fs::write(
        &path,
        r#"{
  "version": 1,
  "characters": [{
    "name": "Legacy-Aster",
    "damage_dealt": 120,
    "fights": 2,
    "suffered_kos": 1
  }]
}"#,
    )
    .unwrap();

    let history = CharacterHistoryStore::open(path).unwrap();
    let character = &history.snapshot().characters[0];
    assert_eq!(character.eliminations, 0);
    assert_eq!(character.fights, 2);
}
