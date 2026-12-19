//! Refresh a local catalog copy from stratfu.fr, like the « Actualiser » button.
//!
//! `cargo run -p wakfocus-dungeons --example refresh -- <dir>`
//! Pass `--offline` to simulate an unreachable Stratfu.

use wakfocus_dungeons::catalog::{fetch, CatalogStore};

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
}
