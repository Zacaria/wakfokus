use std::fs;

use tempfile::TempDir;
use wakfocus_combat_meter::{
    CharacterHistoryStore, EncounterSnapshot, EncounterStatus, PlayerStats, Sex,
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

fn ended_partial_player(damage: u64) -> EncounterSnapshot {
    EncounterSnapshot {
        status: EncounterStatus::Ended,
        partial: true,
        players: vec![PlayerStats {
            name: "Nim-Aster".to_string(),
            breed: Some(8),
            player_id: Some(101),
            damage_dealt: damage,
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
    assert!(history
        .set_appearance(
            "Nim-Aster",
            Some(Sex::Female),
            Some("#3a7bd5".into()),
            Some("#8d5524".into())
        )
        .unwrap());

    let reopened = CharacterHistoryStore::open(&path).unwrap();
    let character = &reopened.snapshot().characters[0];
    assert_eq!(character.name, "Nim-Aster");
    assert_eq!(character.detected_breed, Some(8));
    assert_eq!(character.class_override, Some(9));
    assert_eq!(character.sex, Some(Sex::Female));
    assert_eq!(character.hair_color.as_deref(), Some("#3a7bd5"));
    assert_eq!(character.skin_color.as_deref(), Some("#8d5524"));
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
    assert_eq!(reset.sex, Some(Sex::Female));
    assert_eq!(reset.hair_color.as_deref(), Some("#3a7bd5"));
    assert_eq!(reset.skin_color.as_deref(), Some("#8d5524"));

    assert!(reopened.delete_character("Nim-Aster").unwrap());
    assert!(CharacterHistoryStore::open(&path)
        .unwrap()
        .snapshot()
        .characters
        .is_empty());
}

#[test]
fn invalid_appearance_and_unknown_character_do_not_change_history() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("history.json");
    let mut store = CharacterHistoryStore::open(&path).unwrap();
    store
        .record_completed_encounter(&completed_player(1, 0))
        .unwrap();
    let before = store.snapshot();
    for value in ["#ABCDEF", "#12345", "#12345g", "123456", "#１２３４５６"] {
        assert!(!store
            .set_appearance("Nim-Aster", Some(Sex::Male), Some(value.into()), None)
            .unwrap());
        assert_eq!(store.snapshot(), before);
        assert!(!store
            .set_appearance("Nim-Aster", None, None, Some(value.into()))
            .unwrap());
        assert_eq!(store.snapshot(), before);
    }
    assert!(!store.set_appearance("Unknown", None, None, None).unwrap());
    assert_eq!(store.snapshot(), before);
}

#[test]
fn class_override_accepts_all_real_breeds_only() {
    let directory = TempDir::new().unwrap();
    let mut store = CharacterHistoryStore::open(directory.path().join("history.json")).unwrap();
    store
        .record_completed_encounter(&completed_player(1, 0))
        .unwrap();
    for breed in [19, 20] {
        assert!(store.set_class_override("Nim-Aster", Some(breed)).unwrap());
    }
    for breed in [0, 17, 21] {
        assert!(!store.set_class_override("Nim-Aster", Some(breed)).unwrap());
    }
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

#[test]
fn explicitly_ended_partial_encounter_is_archived_without_aggregating() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("kikimeter-history.json");
    let mut store = CharacterHistoryStore::open(path).unwrap();

    assert!(store
        .record_completed_encounter(&ended_partial_player(9_999))
        .unwrap());

    let snapshot = store.snapshot();
    assert!(snapshot.characters.is_empty());
    assert_eq!(snapshot.encounters.len(), 1);
    assert!(snapshot.encounters[0].partial);
    assert_eq!(snapshot.encounters[0].players[0].name, "Nim-Aster");
    assert_eq!(snapshot.encounters[0].players[0].damage_dealt, 9_999);
}

#[test]
fn completed_encounter_identity_and_timestamp_survive_restart() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("kikimeter-history.json");
    let mut store = CharacterHistoryStore::open(&path).unwrap();

    store
        .record_completed_encounter(&completed_player(120, 1))
        .unwrap();
    let first = store.snapshot().encounters[0].clone();

    let reopened = CharacterHistoryStore::open(path).unwrap();
    let restored = &reopened.snapshot().encounters[0];
    assert_eq!(restored.id, first.id);
    assert_eq!(restored.completed_at_ms, first.completed_at_ms);
    assert_eq!(restored.players, first.players);
    assert!(!restored.partial);
}

#[test]
fn detailed_history_keeps_only_the_newest_fifty_encounters() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("kikimeter-history.json");
    let mut store = CharacterHistoryStore::open(path).unwrap();

    for damage in 0..51 {
        store
            .record_completed_encounter(&completed_player(damage, 0))
            .unwrap();
    }

    let encounters = &store.snapshot().encounters;
    assert_eq!(encounters.len(), 50);
    assert_eq!(encounters[0].players[0].damage_dealt, 1);
    assert_eq!(encounters[49].players[0].damage_dealt, 50);
    assert!(encounters.windows(2).all(|pair| pair[0].id < pair[1].id));
}

#[test]
fn clearing_detailed_history_preserves_character_totals() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("kikimeter-history.json");
    let mut store = CharacterHistoryStore::open(path).unwrap();
    store
        .record_completed_encounter(&completed_player(120, 1))
        .unwrap();

    assert!(store.clear_encounters().unwrap());

    let snapshot = store.snapshot();
    assert!(snapshot.encounters.is_empty());
    assert_eq!(snapshot.characters.len(), 1);
    assert_eq!(snapshot.characters[0].damage_dealt, 120);
    assert_eq!(snapshot.characters[0].fights, 1);
}

#[test]
fn version_one_history_migrates_without_losing_character_totals() {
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
    let snapshot = history.snapshot();
    assert_eq!(snapshot.version, 2);
    assert!(snapshot.encounters.is_empty());
    assert_eq!(snapshot.characters[0].name, "Legacy-Aster");
    assert_eq!(snapshot.characters[0].damage_dealt, 120);
    assert_eq!(snapshot.characters[0].fights, 2);
}
