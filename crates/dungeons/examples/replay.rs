use serde_json::json;
use wakfocus_combat_meter::CombatMeter;
use wakfocus_dungeons::detect::DungeonDetector;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: replay <log>")?;
    // Always use the bundled seed, independent of any desktop catalog.
    let catalog: wakfocus_dungeons::catalog::Catalog = {
        let raw = include_str!("../data/dungeon-catalog.seed.json");
        let mut catalog: wakfocus_dungeons::catalog::Catalog = serde_json::from_str(raw)?;
        catalog.raw = raw.to_string();
        catalog
    };
    let mut detector = DungeonDetector::new(
        &catalog,
        &wakfocus_dungeons::monsters::MonsterData::parse(include_str!(
            "../../../apps/desktop/public/data/stratfu/monsters.json"
        ))?,
    );
    let mut meter = CombatMeter::default();
    for line in std::fs::read_to_string(path)?.lines() {
        meter.process_line(line);
        detector.process_line(line);
    }
    let version: serde_json::Value =
        serde_json::from_str(include_str!("../data/dungeon-overlay-version.seed.json"))?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"dungeonSlug":detector.slug(),"manual":false,"monsters":detector.monsters(),"catalog":{"version":version["version"],"generatedAt":catalog.generated_at,"fetchedAt":null,"checkedAt":null,"status":"seed","message":""}})
        )?
    );
    Ok(())
}
