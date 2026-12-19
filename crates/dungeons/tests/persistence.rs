use wakfocus_dungeons::catalog::{CatalogStore, Refresh};

#[test]
fn metadata_write_failure_does_not_replace_catalog() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("dungeon-catalog.json");
    let mut store = CatalogStore::new(tmp.path());
    let seed = store.load();
    std::fs::write(&path, &seed.raw).unwrap();
    std::fs::create_dir(tmp.path().join("catalog-meta.json")).unwrap();
    let updated = seed.raw.replace(&seed.generated_at, "changed");
    let result = store.refresh(&|url| {
        Ok(if url.contains("version") {
            "{\"version\":\"changed\"}".into()
        } else {
            updated.clone()
        })
    });
    assert!(matches!(result, Refresh::Kept { .. }));
    assert!(std::fs::read_to_string(path).unwrap() == seed.raw);
}
