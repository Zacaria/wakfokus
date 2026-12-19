use std::fs;
use wakfocus_dungeons::{
    catalog::Refresh,
    monsters::{build, chunk_url, MonsterStore, HP_URL, INDEX_URL},
};

#[test]
fn rejects_unsafe_chunks_and_rolls_back_on_metadata_failure() {
    assert!(chunk_url("../chunk-1.json").is_err());
    assert!(chunk_url("chunk-.json").is_err());
    let hp = r#"{"generatedAt":"today","donjons":{"/new/":[[42,"Test",1]]}}"#;
    let index = r#"{"monsters":[{"id":42,"file":"chunk-1.json"}]}"#;
    let chunk = r#"{"monsters":[{"id":42,"name":"Test","level":{"min":1,"max":2},"stats":{"hp":{"base":10}}}]}"#;
    assert!(build(
        hp,
        &index.replace("chunk-1.json", "../chunk-1.json"),
        &|_| panic!("unsafe URL fetched")
    )
    .is_err());
    let dir = tempfile::tempdir().unwrap();
    let mut store = MonsterStore::new(dir.path());
    let before = store.load().raw;
    let path = dir.path().join("monsters.json");
    fs::write(&path, &before).unwrap();
    fs::create_dir(dir.path().join("monsters-meta.json")).unwrap();
    assert!(matches!(
        store.refresh(
            &|url| Ok(if url == HP_URL {
                hp
            } else if url == INDEX_URL {
                index
            } else {
                chunk
            }
            .into()),
            &|_| Ok(String::new())
        ),
        Refresh::Kept { .. }
    ));
    assert_eq!(fs::read_to_string(path).unwrap(), before);
}
