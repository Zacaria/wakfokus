use std::{cell::RefCell, collections::HashMap, fs};
use wakfocus_dungeons::{
    catalog::Refresh,
    monsters::{MonsterStore, HP_URL, INDEX_URL},
};

const CHUNK1: &str = "https://stratfu.fr/data/monster_sheets/chunk-1.json";
const CHUNK2: &str = "https://stratfu.fr/data/monster_sheets/chunk-2.json";

#[test]
fn indexed_monster_outside_dungeons_has_a_sheet() {
    let hp = r#"{"donjons":{"/dungeon/":[[42,"Test",1]]}}"#;
    let index =
        r#"{"monsters":[{"id":42,"file":"chunk-1.json"},{"id":4079,"file":"chunk-2.json"}]}"#;
    let sheet = |id| {
        format!(
            r#"{{"id":{id},"name":"Test","level":{{"min":1,"max":2}},"stats":{{"hp":{{"base":10}}}}}}"#
        )
    };
    let fetch = |url: &str| {
        Ok(format!(
            r#"{{"monsters":[{}]}}"#,
            sheet(if url == CHUNK1 { 42 } else { 4079 })
        ))
    };
    let data: serde_json::Value =
        serde_json::from_str(&wakfocus_dungeons::monsters::build(hp, index, &fetch).unwrap())
            .unwrap();
    assert!(data["monsters"]["4079"].is_object());
    assert_eq!(data["dungeons"]["dungeon"], serde_json::json!([42]));
}

#[test]
fn sheet_without_name_uses_index_name() {
    let hp = r#"{"donjons":{}}"#;
    let index = r#"{"monsters":[{"id":5324,"name":"Monstre","file":"chunk-1.json"}]}"#;
    let chunk =
        r#"{"monsters":[{"id":5324,"level":{"min":1,"max":2},"stats":{"hp":{"base":10}}}]}"#;
    let data: serde_json::Value = serde_json::from_str(
        &wakfocus_dungeons::monsters::build(hp, index, &|_| Ok(chunk.into())).unwrap(),
    )
    .unwrap();
    assert_eq!(data["monsters"]["5324"]["name"], "Monstre");
}

#[test]
fn sheet_carries_its_illustration_id() {
    let hp = r#"{"donjons":{}}"#;
    let index = r#"{"monsters":[{"id":1,"illustration":100200001,"file":"chunk-1.json"},{"id":2,"illustration":555,"file":"chunk-1.json"},{"id":3,"file":"chunk-1.json"}]}"#;
    let sheet = |id, portrait: &str| {
        format!(
            r#"{{"id":{id},"name":"M","portrait":{portrait},"level":{{"min":1,"max":2}},"stats":{{"hp":{{"base":10}}}}}}"#
        )
    };
    let chunk = format!(
        r#"{{"monsters":[{},{},{}]}}"#,
        sheet(1, r#""data/monsters/100200001.png""#),
        sheet(2, "null"),
        sheet(3, r#""../evil.png""#)
    );
    let data: serde_json::Value = serde_json::from_str(
        &wakfocus_dungeons::monsters::build(hp, index, &|_| Ok(chunk.clone())).unwrap(),
    )
    .unwrap();
    assert_eq!(data["monsters"]["1"]["image"], 100200001);
    assert_eq!(data["monsters"]["2"]["image"], 555);
    assert!(data["monsters"]["3"]["image"].is_null());
}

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
        (CHUNK1.to_owned(), chunk.to_owned()),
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
    // Like an HTTP ETag: changes whenever the served file changes.
    let stamp = |url: &str| {
        sources
            .borrow()
            .get(url)
            .map(|body| format!("{}:{}", body.len(), body))
            .ok_or_else(|| "offline".to_string())
    };
    assert!(matches!(
        store.refresh(&fetch, &stamp),
        Refresh::Updated { .. }
    ));
    assert_eq!(store.load().dungeons["new"], vec![42]);

    calls.borrow_mut().clear();
    assert!(matches!(store.refresh(&fetch, &stamp), Refresh::Unchanged));
    assert_eq!(
        *calls.borrow(),
        vec![HP_URL, INDEX_URL],
        "no chunk download"
    );

    // Stratfu edits one sheet without touching the HP table or the index.
    sources
        .borrow_mut()
        .insert(CHUNK1.into(), chunk.replace("10", "15"));
    assert!(matches!(
        store.refresh(&fetch, &stamp),
        Refresh::Updated { .. }
    ));
    assert!(store.load().raw.contains("15"));

    sources
        .borrow_mut()
        .insert(INDEX_URL.into(), index.replace("chunk-1", "chunk-2"));
    sources
        .borrow_mut()
        .insert(CHUNK2.into(), chunk.replace("10", "20"));
    assert!(matches!(
        store.refresh(&fetch, &stamp),
        Refresh::Updated { .. }
    ));
    let path = dir.path().join("monsters.json");
    let before = fs::read(&path).unwrap();
    assert!(String::from_utf8_lossy(&before).contains("20"));

    sources
        .borrow_mut()
        .insert(INDEX_URL.into(), "invalid".into());
    assert!(matches!(
        store.refresh(&fetch, &stamp),
        Refresh::Kept { .. }
    ));
    assert_eq!(fs::read(&path).unwrap(), before);

    // A missing chunk (e.g. 403) keeps the previous sheets.
    sources
        .borrow_mut()
        .insert(INDEX_URL.into(), index.replace("chunk-1", "chunk-3"));
    assert!(matches!(
        store.refresh(&fetch, &stamp),
        Refresh::Kept { .. }
    ));
    assert_eq!(fs::read(&path).unwrap(), before);

    let offline = |_: &str| Err("offline".to_string());
    assert!(matches!(
        store.refresh(&offline, &offline),
        Refresh::Kept { .. }
    ));
    assert_eq!(fs::read(&path).unwrap(), before);
}
