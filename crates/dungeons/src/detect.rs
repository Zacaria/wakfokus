use crate::catalog::Catalog;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

static JOIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"fightId=\d+\s+(.+?)\s+breed\s*:\s*(\d+)\s+\[(-?\d+)\]\s+isControlledByAI=true")
        .unwrap()
});
static LEVEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:level|niveau|niv\.)\s*[:=]?\s*(\d+)").unwrap());
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresentMonster {
    pub breed: u32,
    pub name: String,
    pub level: Option<u32>,
}
#[derive(Deserialize)]
struct BreedPages {
    dungeons: HashMap<String, Vec<u32>>,
}
fn norm(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .trim()
        .to_owned()
}
pub struct DungeonDetector {
    pages: HashMap<String, Vec<u32>>,
    catalog: Catalog,
    fighters: BTreeMap<i64, PresentMonster>,
    phase: Option<String>,
}
impl DungeonDetector {
    pub fn new(catalog: &Catalog) -> Self {
        let pages: BreedPages = serde_json::from_str(include_str!(
            "../../../apps/desktop/public/data/stratfu/monsters.json"
        ))
        .expect("valid bundled breeds");
        Self {
            pages: pages.dungeons,
            catalog: catalog.clone(),
            fighters: BTreeMap::new(),
            phase: None,
        }
    }
    pub fn set_catalog(&mut self, catalog: &Catalog) {
        self.catalog = catalog.clone();
    }
    pub fn reset(&mut self) {
        self.fighters.clear();
        self.phase = None;
    }
    pub fn process_line(&mut self, line: &str) {
        if line.contains("CREATION DU COMBAT") {
            self.reset();
            return;
        }
        if let Some(c) = JOIN.captures(line) {
            if let (Ok(breed), Ok(id)) = (c[2].parse(), c[3].parse()) {
                let level = LEVEL.captures(line).and_then(|c| c[1].parse().ok());
                self.fighters.insert(
                    id,
                    PresentMonster {
                        breed,
                        name: c[1].trim().to_string(),
                        level,
                    },
                );
            }
        }
        if let Some((_, msg)) = line.split_once("[Information (combat)]") {
            if let Some((_, msg)) = msg.split_once(": ") {
                let text = norm(msg);
                self.phase = match text.as_str() {
                    "protection prismatique retiree" => Some("nogord".into()),
                    "protection elementaire brisee" => Some("talkasha".into()),
                    "armure d'ombres retiree" | "protection des ombres retiree" => {
                        Some("ombrage".into())
                    }
                    _ => self.phase.take(),
                };
            }
        }
    }
    pub fn slug(&self) -> Option<String> {
        if self.phase.is_some() {
            return self.phase.clone();
        }
        self.catalog
            .dungeons
            .iter()
            .filter_map(|d| {
                let key = d
                    .page
                    .trim_start_matches('/')
                    .trim_end_matches("/index.html");
                let breeds = self.pages.get(key);
                let score = self
                    .fighters
                    .values()
                    .filter(|m| breeds.is_some_and(|b| b.contains(&m.breed)))
                    .count();
                let names = self
                    .fighters
                    .values()
                    .filter(|m| d.monsters.iter().any(|n| norm(&m.name) == norm(&n.name)))
                    .count();
                (score > 0 || names > 0).then_some((score, names, d.slug.clone()))
            })
            .max_by(|a, b| {
                a.0.cmp(&b.0)
                    .then(a.1.cmp(&b.1))
                    .then_with(|| b.2.cmp(&a.2))
            })
            .map(|x| x.2)
    }
    pub fn monsters(&self) -> Vec<PresentMonster> {
        let mut list = Vec::new();
        for monster in self.fighters.values() {
            if !list
                .iter()
                .any(|m: &PresentMonster| m.breed == monster.breed && m.name == monster.name)
            {
                list.push(monster.clone());
            }
        }
        list
    }
}
