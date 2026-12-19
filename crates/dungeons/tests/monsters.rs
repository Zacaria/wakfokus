use std::{cell::RefCell, collections::HashMap, fs};
use wakfocus_dungeons::{
    catalog::Refresh,
    monsters::{MonsterStore, HP_URL, INDEX_URL},
};

#[test]
fn refresh_caches_sources_and_keeps_last_good_data_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = MonsterStore::new(dir.path());
    let hp = r#"{"generatedAt":"today","donjons":{"/new/":[[42,"Test",1]]}}"#;
    let index = r#"{"monsters":[{"id":42,"file":"chunk-1.json"}]}"#;
    let chunk = r#"{"monsters":[{"id":42,"name":"Test","level":{"min":1,"max":2},"stats":{"hp":{"base":10}}}]}"#;
    let sources = RefCell::new(HashMap::from([
        (HP_URL.to_owned(), hp.to_owned()),
        (INDEX_URL.to_owned(), index.to_owned()),
        (
            "https://stratfu.fr/data/monster_sheets/chunk-1.json".to_owned(),
            chunk.to_owned(),
        ),
    ]));
    let calls = RefCell::new(Vec::new());
    let fetch = |url: &str| {
        calls.borrow_mut().push(url.to_owned());
        sources
            .borrow()
            .get(url)
            .cloned()
            .ok_or_else(|| "offline".into())
    };
    assert!(matches!(store.refresh(&fetch), Refresh::Updated { .. }));
    assert_eq!(store.load().dungeons["new"], vec![42]);
    calls.borrow_mut().clear();
    assert!(matches!(store.refresh(&fetch), Refresh::Unchanged));
    assert_eq!(calls.borrow().len(), 2);
    sources
        .borrow_mut()
        .insert(INDEX_URL.into(), index.replace("chunk-1", "chunk-2"));
    sources.borrow_mut().insert(
        "https://stratfu.fr/data/monster_sheets/chunk-2.json".into(),
        chunk.replace("10", "20"),
    );
    assert!(matches!(store.refresh(&fetch), Refresh::Updated { .. }));
    let path = dir.path().join("monsters.json");
    let before = fs::read(&path).unwrap();
    assert!(String::from_utf8_lossy(&before).contains("20"));
    sources
        .borrow_mut()
        .insert(INDEX_URL.into(), "invalid".into());
    assert!(matches!(store.refresh(&fetch), Refresh::Kept { .. }));
    assert_eq!(fs::read(&path).unwrap(), before);
    sources
        .borrow_mut()
        .insert(INDEX_URL.into(), index.replace("chunk-1", "chunk-3"));
    assert!(matches!(store.refresh(&fetch), Refresh::Kept { .. }));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(matches!(
        store.refresh(&|_| Err("offline".into())),
        Refresh::Kept { .. }
    ));
    assert_eq!(fs::read(&path).unwrap(), before);
}
