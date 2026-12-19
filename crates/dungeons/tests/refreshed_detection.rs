use wakfocus_dungeons::{catalog::CatalogStore, detect::DungeonDetector, monsters::MonsterData};

#[test]
fn refreshed_breed_map_updates_existing_combat_detection() {
    let tmp = tempfile::tempdir().unwrap();
    let catalog = CatalogStore::new(tmp.path()).load();
    let mut seed = wakfocus_dungeons::monsters::MonsterStore::new(tmp.path()).load();
    assert!(!seed.dungeons.is_empty());
    let page = catalog
        .dungeons
        .iter()
        .find(|d| d.slug == "womewo")
        .unwrap()
        .page
        .trim_start_matches('/')
        .trim_end_matches("/index.html")
        .to_string();
    let mut detector = DungeonDetector::new(&catalog, &seed);
    detector.process_line("fightId=1 Unrelated breed : 999999 [-1] isControlledByAI=true");
    assert_eq!(detector.slug(), None);
    seed.dungeons.insert(page, vec![999999]);
    let data = MonsterData { ..seed };
    detector.set_monsters(&data);
    assert_eq!(detector.slug().as_deref(), Some("womewo"));
}
