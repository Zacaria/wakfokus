//! Refresh a local catalog copy from stratfu.fr, like the « Actualiser » button.
//!
//! `cargo run -p wakfocus-dungeons --example refresh -- <dir>`
//! Pass `--offline` to simulate an unreachable Stratfu.

use wakfocus_dungeons::catalog::{fetch, stamp, CatalogStore};

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("usage: refresh <dir> [--offline]");
    let offline = args.next().as_deref() == Some("--offline");
    let mut store = CatalogStore::new(&dir);
    let before = store.load();
    let result = store.refresh(&|url| {
        if offline {
            Err(format!("{url}: hors ligne (simulé)"))
        } else {
            fetch(url)
        }
    });
    let after = store.load();
    println!(
        "before: generatedAt={} dungeons={}",
        before.generated_at,
        before.dungeons.len()
    );
    println!("result: {result:?}");
    println!(
        "after:  generatedAt={} dungeons={}",
        after.generated_at,
        after.dungeons.len()
    );
    println!("meta:   {:?}", store.meta);
    let mut monsters = wakfocus_dungeons::monsters::MonsterStore::new(&dir);
    let before = monsters.load();
    let count = |raw: &str| {
        serde_json::from_str::<serde_json::Value>(raw).unwrap()["monsters"]
            .as_object()
            .unwrap()
            .len()
    };
    println!(
        "monsters before: generatedAt={} count={}",
        before.generated_at,
        count(&before.raw)
    );
    let offline_err = |url: &str| Err(format!("{url}: hors ligne (simulé)"));
    let result = if offline {
        monsters.refresh(&offline_err, &offline_err)
    } else {
        monsters.refresh(&fetch, &stamp)
    };
    let after = monsters.load();
    println!("monsters result: {result:?}");
    println!(
        "monsters after: generatedAt={} count={}",
        after.generated_at,
        count(&after.raw)
    );
    println!("monsters meta: {:?}", monsters.meta);
}
