use wakfocus_dungeons::{
    catalog::{CatalogStore, Refresh},
    detect::DungeonDetector,
};

#[test]
fn seed_and_fixture_detection() {
    let tmp = tempfile::tempdir().unwrap();
    let store = CatalogStore::new(tmp.path());
    let catalog = store.load();
    let mut detector = DungeonDetector::new(
        &catalog,
        &wakfocus_dungeons::monsters::MonsterStore::new(tmp.path()).load(),
    );
    let mut meter = wakfocus_combat_meter::CombatMeter::default();
    for line in include_str!("../../combat-meter/tests/fixtures/dungeon-womewo.log").lines() {
        meter.process_line(line);
        detector.process_line(line);
    }
    assert_eq!(detector.slug().as_deref(), Some("womewo"));
    for breed in [2604, 2606, 2607, 2608] {
        assert!(detector.monsters().iter().any(|m| m.breed == breed));
    }
}

#[test]
fn phase_identifies_dungeon() {
    let tmp = tempfile::tempdir().unwrap();
    let catalog = CatalogStore::new(tmp.path()).load();
    let mut detector = DungeonDetector::new(
        &catalog,
        &wakfocus_dungeons::monsters::MonsterStore::new(tmp.path()).load(),
    );
    detector.process_line("[Information (combat)] Nogord: Protection Prismatique retirée");
    assert_eq!(detector.slug().as_deref(), Some("nogord"));
    detector.process_line("CREATION DU COMBAT");
    assert_eq!(detector.slug(), None);
}

#[test]
fn refresh_keeps_valid_data_on_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let mut store = CatalogStore::new(tmp.path());
    let seed = store.load();
    assert!(!seed.dungeons.is_empty());
    let changed = seed.raw.replace(&seed.generated_at, "different-generation");
    let version = "{\"version\":\"different\"}";
    assert!(matches!(
        store.refresh(&|url| Ok(if url.contains("version") {
            version.into()
        } else {
            changed.clone()
        })),
        Refresh::Updated { .. }
    ));
    let path = tmp.path().join("dungeon-catalog.json");
    let bytes = std::fs::read(&path).unwrap();
    assert!(matches!(
        store.refresh(&|url| Ok(if url.contains("version") {
            version.into()
        } else {
            changed.clone()
        })),
        Refresh::Unchanged
    ));
    assert!(matches!(
        store.refresh(&|_| Err("offline".into())),
        Refresh::Kept { .. }
    ));
    assert_eq!(bytes, std::fs::read(&path).unwrap());
    assert!(matches!(
        store.refresh(&|url| Ok(if url.contains("version") {
            version.into()
        } else {
            "invalid".into()
        })),
        Refresh::Kept { .. }
    ));
    assert_eq!(bytes, std::fs::read(&path).unwrap());
    std::fs::write(path, "invalid").unwrap();
    assert_eq!(store.load().generated_at, seed.generated_at);
}
