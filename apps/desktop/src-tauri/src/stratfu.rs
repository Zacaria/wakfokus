use serde::Serialize;
use std::path::Path;
use wakfocus_dungeons::{
    catalog::{CatalogStore, CATALOG_URL, VERSION_URL},
    detect::{DungeonDetector, PresentMonster},
    monsters::{MonsterData, MonsterStore},
};

pub struct StratfuState {
    pub store: CatalogStore,
    pub catalog: wakfocus_dungeons::catalog::Catalog,
    pub monster_store: MonsterStore,
    pub monster_data: MonsterData,
    detector: DungeonDetector,
    detected_slug: Option<String>,
    pub manual: Option<String>,
    pub fighting: bool,
    pub picker_open: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Payload {
    dungeon_slug: Option<String>,
    manual: bool,
    monsters: Vec<PresentMonster>,
    catalog: CatalogPayload,
    monster_data: MonsterPayload,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CatalogPayload {
    version: String,
    generated_at: String,
    fetched_at: Option<String>,
    checked_at: Option<String>,
    status: String,
    message: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MonsterPayload {
    generated_at: String,
    fetched_at: Option<String>,
    checked_at: Option<String>,
    status: String,
    message: String,
}
impl StratfuState {
    pub fn new(dir: &Path) -> Self {
        let store = CatalogStore::new(dir);
        let catalog = store.load();
        let monster_store = MonsterStore::new(dir);
        let monster_data = monster_store.load();
        let detector = DungeonDetector::new(&catalog, &monster_data);
        Self {
            store,
            catalog,
            monster_store,
            monster_data,
            detector,
            detected_slug: None,
            manual: None,
            fighting: false,
            picker_open: false,
        }
    }
    pub fn payload(&self) -> Payload {
        Payload {
            dungeon_slug: self.manual.clone().or_else(|| self.detected_slug.clone()),
            manual: self.manual.is_some(),
            monsters: self.detector.monsters(),
            monster_data: MonsterPayload {
                generated_at: self.monster_data.generated_at.clone(),
                fetched_at: self.monster_store.meta.fetched_at.clone(),
                checked_at: self.monster_store.meta.checked_at.clone(),
                status: self.monster_store.status.clone(),
                message: self.monster_store.message.clone(),
            },
            catalog: CatalogPayload {
                version: if self.store.meta.version.is_empty() {
                    serde_json::from_str::<serde_json::Value>(include_str!(
                        "../../../../crates/dungeons/data/dungeon-overlay-version.seed.json"
                    ))
                    .ok()
                    .and_then(|v| v["version"].as_str().map(str::to_owned))
                    .unwrap_or_default()
                } else {
                    self.store.meta.version.clone()
                },
                generated_at: self.catalog.generated_at.clone(),
                fetched_at: self.store.meta.fetched_at.clone(),
                checked_at: self.store.meta.checked_at.clone(),
                status: self.store.status.clone(),
                message: self.store.message.clone(),
            },
        }
    }
    pub fn apply_monsters(&mut self, store: MonsterStore) {
        self.monster_data = store.load();
        self.detector.set_monsters(&self.monster_data);
        self.detected_slug = self.detector.slug();
        self.monster_store = store;
    }
    pub fn dungeon_available(&self) -> bool {
        self.picker_open || self.manual.is_some() || self.detected_slug.is_some()
    }
    pub fn monsters_available(&self) -> bool {
        self.fighting && !self.detector.monsters().is_empty()
    }
    pub fn recover(&mut self, lines: &[String]) {
        self.detector.reset();
        self.detected_slug = None;
        self.fighting = !lines.is_empty();
        for line in lines {
            self.process_line(line);
        }
    }
    pub fn process_line(&mut self, line: &str) {
        if line.contains("CREATION DU COMBAT") {
            self.fighting = true;
        }
        if line.contains("[FIGHT] End fight")
            || line.contains("Combat terminé")
            || line.contains("NetInFight Removed")
            || line.contains("on quitte le monde")
        {
            self.fighting = false;
        }
        if line.contains("CREATION DU COMBAT")
            || line.contains("isControlledByAI=true")
            || line.contains("[Information (combat)]")
        {
            self.detector.process_line(line);
            self.detected_slug = self.detector.slug();
        }
    }
    pub fn refresh(&mut self, version: Result<String, String>, catalog: Result<String, String>) {
        self.store.refresh(&|url| {
            if url == VERSION_URL {
                version.clone()
            } else if url == CATALOG_URL {
                catalog.clone()
            } else {
                Err("unknown catalog URL".into())
            }
        });
        self.catalog = self.store.load();
        self.detector.set_catalog(&self.catalog);
        self.detected_slug = self.detector.slug();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_reaches_frontend_payload_and_manual_selection() {
        let dir =
            std::env::temp_dir().join(format!("wakfocus-stratfu-test-{}", std::process::id()));
        let mut state = StratfuState::new(&dir);
        for line in
            include_str!("../../../../crates/combat-meter/tests/fixtures/dungeon-womewo.log")
                .lines()
        {
            state.process_line(line);
        }
        let payload = serde_json::to_value(state.payload()).unwrap();
        assert_eq!(payload["dungeonSlug"], "womewo");
        assert_eq!(payload["manual"], false);
        assert!(payload["monsters"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["breed"] == 2604));
        state.manual = Some("nogord".into());
        assert_eq!(
            serde_json::to_value(state.payload()).unwrap()["dungeonSlug"],
            "nogord"
        );
        state.manual = None;
        state.process_line("CREATION DU COMBAT");
        assert!(!state.monsters_available());
        state.process_line("fightId=1 Womewo breed : 2604 [-1] isControlledByAI=true");
        assert!(state.monsters_available());
        state.process_line("[FIGHT] End fight");
        assert!(!state.monsters_available());
        state.process_line("CREATION DU COMBAT");
        assert!(!state.monsters_available());
    }
}
