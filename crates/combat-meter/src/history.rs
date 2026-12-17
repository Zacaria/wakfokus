use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::{EncounterSnapshot, EncounterStatus, PlayerStats};

const HISTORY_VERSION: u32 = 2;
const MAX_ENCOUNTER_HISTORY: usize = 50;

fn history_version() -> u32 {
    HISTORY_VERSION
}

fn first_encounter_id() -> u64 {
    1
}

type HistoryResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sex {
    Male,
    Female,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterHistory {
    pub name: String,
    #[serde(default, alias = "breed")]
    pub detected_breed: Option<u8>,
    #[serde(default)]
    pub class_override: Option<u8>,
    #[serde(default)]
    pub sex: Option<Sex>,
    #[serde(default)]
    pub hair_color: Option<String>,
    #[serde(default)]
    pub skin_color: Option<String>,
    #[serde(default)]
    pub player_id: Option<i64>,
    #[serde(default)]
    pub damage_dealt: u64,
    #[serde(default)]
    pub damage_received: u64,
    #[serde(default)]
    pub healing: u64,
    #[serde(default)]
    pub shields: u64,
    #[serde(default)]
    pub fights: u64,
    #[serde(default)]
    pub eliminations: u64,
    #[serde(default)]
    pub suffered_kos: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterHistorySnapshot {
    pub version: u32,
    pub characters: Vec<CharacterHistory>,
    pub encounters: Vec<EncounterHistory>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterHistory {
    pub id: u64,
    pub completed_at_ms: u64,
    pub partial: bool,
    pub players: Vec<PlayerStats>,
}

impl Default for CharacterHistorySnapshot {
    fn default() -> Self {
        Self {
            version: HISTORY_VERSION,
            characters: Vec::new(),
            encounters: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedHistory {
    #[serde(default = "history_version")]
    version: u32,
    #[serde(default)]
    characters: Vec<CharacterHistory>,
    #[serde(default)]
    encounters: Vec<EncounterHistory>,
    #[serde(default = "first_encounter_id")]
    next_encounter_id: u64,
}

impl Default for PersistedHistory {
    fn default() -> Self {
        Self {
            version: HISTORY_VERSION,
            characters: Vec::new(),
            encounters: Vec::new(),
            next_encounter_id: first_encounter_id(),
        }
    }
}

#[derive(Debug)]
pub struct CharacterHistoryStore {
    path: PathBuf,
    characters: BTreeMap<String, CharacterHistory>,
    encounters: Vec<EncounterHistory>,
    next_encounter_id: u64,
    revision: u64,
}

impl CharacterHistoryStore {
    pub fn open(path: impl AsRef<Path>) -> HistoryResult<Self> {
        let path = path.as_ref().to_path_buf();
        let mut persisted = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<PersistedHistory>(&bytes)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                PersistedHistory::default()
            }
            Err(error) => return Err(error.into()),
        };
        if persisted.version == 0 || persisted.version > HISTORY_VERSION {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "unsupported Kikimeter history version {}; expected {HISTORY_VERSION}",
                    persisted.version
                ),
            )
            .into());
        }
        persisted.version = HISTORY_VERSION;
        if persisted.encounters.len() > MAX_ENCOUNTER_HISTORY {
            let overflow = persisted.encounters.len() - MAX_ENCOUNTER_HISTORY;
            persisted.encounters.drain(..overflow);
        }
        let next_encounter_id = persisted
            .encounters
            .iter()
            .map(|encounter| encounter.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
            .max(persisted.next_encounter_id);
        let characters = persisted
            .characters
            .into_iter()
            .filter(|character| !character.name.trim().is_empty())
            .map(|character| (canonical_name(&character.name), character))
            .collect();
        Ok(Self {
            path,
            characters,
            encounters: persisted.encounters,
            next_encounter_id,
            revision: 0,
        })
    }

    pub fn snapshot(&self) -> CharacterHistorySnapshot {
        CharacterHistorySnapshot {
            version: HISTORY_VERSION,
            characters: self.characters.values().cloned().collect(),
            encounters: self.encounters.clone(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn observe_players(&mut self, players: &[PlayerStats]) -> HistoryResult<()> {
        let mut next = self.characters.clone();
        for player in players {
            if player.name.trim().is_empty() {
                continue;
            }
            let character =
                next.entry(canonical_name(&player.name))
                    .or_insert_with(|| CharacterHistory {
                        name: player.name.clone(),
                        ..CharacterHistory::default()
                    });
            character.name = player.name.clone();
            character.detected_breed = player.breed.or(character.detected_breed);
            character.player_id = player.player_id.or(character.player_id);
        }
        if next == self.characters {
            return Ok(());
        }
        self.persist(&next, &self.encounters, self.next_encounter_id)?;
        self.characters = next;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn record_completed_encounter(
        &mut self,
        encounter: &EncounterSnapshot,
    ) -> HistoryResult<bool> {
        if encounter.status != EncounterStatus::Ended {
            return Ok(false);
        }

        let players = encounter
            .players
            .iter()
            .filter(|player| !player.name.trim().is_empty())
            .cloned()
            .collect::<Vec<_>>();
        if players.is_empty() {
            return Ok(false);
        }

        let mut next_characters = self.characters.clone();
        if !encounter.partial {
            for player in &players {
                let key = canonical_name(&player.name);
                let character = next_characters
                    .entry(key)
                    .or_insert_with(|| CharacterHistory {
                        name: player.name.clone(),
                        ..CharacterHistory::default()
                    });
                character.name = player.name.clone();
                character.detected_breed = player.breed.or(character.detected_breed);
                character.player_id = player.player_id.or(character.player_id);
                character.damage_dealt = character.damage_dealt.saturating_add(player.damage_dealt);
                character.damage_received = character
                    .damage_received
                    .saturating_add(player.damage_received);
                character.healing = character.healing.saturating_add(player.healing);
                character.shields = character.shields.saturating_add(player.shields);
                character.fights = character.fights.saturating_add(1);
                character.eliminations = character.eliminations.saturating_add(player.eliminations);
                character.suffered_kos = character.suffered_kos.saturating_add(player.suffered_kos);
            }
        }

        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .min(u64::MAX as u128) as u64;
        let mut next_encounters = self.encounters.clone();
        next_encounters.push(EncounterHistory {
            id: self.next_encounter_id,
            completed_at_ms,
            partial: encounter.partial,
            players,
        });
        if next_encounters.len() > MAX_ENCOUNTER_HISTORY {
            let overflow = next_encounters.len() - MAX_ENCOUNTER_HISTORY;
            next_encounters.drain(..overflow);
        }
        let next_encounter_id = self.next_encounter_id.saturating_add(1);

        self.persist(&next_characters, &next_encounters, next_encounter_id)?;
        self.characters = next_characters;
        self.encounters = next_encounters;
        self.next_encounter_id = next_encounter_id;
        self.revision = self.revision.saturating_add(1);
        Ok(true)
    }

    pub fn clear_encounters(&mut self) -> HistoryResult<bool> {
        if self.encounters.is_empty() {
            return Ok(false);
        }
        self.persist(&self.characters, &[], self.next_encounter_id)?;
        self.encounters.clear();
        self.revision = self.revision.saturating_add(1);
        Ok(true)
    }

    pub fn set_class_override(&mut self, name: &str, breed: Option<u8>) -> HistoryResult<bool> {
        if breed.is_some_and(|value| !(1..=20).contains(&value) || value == 17) {
            return Ok(false);
        }
        self.update_character(name, |character| character.class_override = breed)
    }

    pub fn set_appearance(
        &mut self,
        name: &str,
        sex: Option<Sex>,
        hair: Option<String>,
        skin: Option<String>,
    ) -> HistoryResult<bool> {
        let valid = |color: &str| {
            let bytes = color.as_bytes();
            bytes.len() == 7
                && bytes[0] == b'#'
                && bytes[1..]
                    .iter()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
        };
        if hair.as_deref().is_some_and(|c| !valid(c)) || skin.as_deref().is_some_and(|c| !valid(c))
        {
            return Ok(false);
        }
        self.update_character(name, |character| {
            character.sex = sex;
            character.hair_color = hair;
            character.skin_color = skin;
        })
    }

    pub fn reset_character(&mut self, name: &str) -> HistoryResult<bool> {
        self.update_character(name, |character| {
            character.damage_dealt = 0;
            character.damage_received = 0;
            character.healing = 0;
            character.shields = 0;
            character.fights = 0;
            character.eliminations = 0;
            character.suffered_kos = 0;
        })
    }

    pub fn delete_character(&mut self, name: &str) -> HistoryResult<bool> {
        let mut next = self.characters.clone();
        if next.remove(&canonical_name(name)).is_none() {
            return Ok(false);
        }
        self.persist(&next, &self.encounters, self.next_encounter_id)?;
        self.characters = next;
        self.revision = self.revision.saturating_add(1);
        Ok(true)
    }

    fn update_character(
        &mut self,
        name: &str,
        update: impl FnOnce(&mut CharacterHistory),
    ) -> HistoryResult<bool> {
        let mut next = self.characters.clone();
        let Some(character) = next.get_mut(&canonical_name(name)) else {
            return Ok(false);
        };
        update(character);
        self.persist(&next, &self.encounters, self.next_encounter_id)?;
        self.characters = next;
        self.revision = self.revision.saturating_add(1);
        Ok(true)
    }

    fn persist(
        &self,
        characters: &BTreeMap<String, CharacterHistory>,
        encounters: &[EncounterHistory],
        next_encounter_id: u64,
    ) -> HistoryResult<()> {
        let parent = self.path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let persisted = PersistedHistory {
            version: HISTORY_VERSION,
            characters: characters.values().cloned().collect(),
            encounters: encounters.to_vec(),
            next_encounter_id,
        };
        let bytes = serde_json::to_vec_pretty(&persisted)?;
        let mut temp = NamedTempFile::new_in(parent)?;
        temp.write_all(&bytes)?;
        temp.flush()?;
        temp.as_file().sync_all()?;
        temp.persist(&self.path).map_err(|error| error.error)?;
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        Ok(())
    }
}

fn canonical_name(name: &str) -> String {
    name.trim().to_lowercase()
}
