use std::collections::BTreeMap;
use std::fs::{self, File, Metadata};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

const MAX_PLAYERS: usize = 64;
const MAX_LINE_BYTES: usize = 64 * 1024;
const MAX_READ_BYTES: usize = 4 * 1024 * 1024;

static PLAYER_JOIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"fightId=\d+\s+(.+?)\s+breed\s*:\s*(\d+)\s+\[(-?\d+)\]\s+isControlledByAI=(true|false)",
    )
    .expect("valid player join regex")
});
static SPELL_CAST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?)\s+lance\s+le\s+sort\s+(.+)")
        .expect("valid spell cast regex")
});
static DAMAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?):\s+-([0-9][0-9 ]*)\s+PV")
        .expect("valid damage regex")
});
static HEALING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?):\s+\+([0-9][0-9 ]*)\s+PV")
        .expect("valid healing regex")
});
static SHIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?):\s+([0-9][0-9 ]*)\s+Armure")
        .expect("valid shield regex")
});

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncounterStatus {
    #[default]
    Waiting,
    Active,
    Partial,
    Ended,
    Paused,
    Error,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricKind {
    #[default]
    Dealt,
    Received,
    Healing,
    Shields,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerStats {
    pub name: String,
    pub breed: Option<u8>,
    pub player_id: Option<i64>,
    pub damage_dealt: u64,
    pub damage_received: u64,
    pub healing: u64,
    pub shields: u64,
}

impl PlayerStats {
    pub fn metric(&self, metric: MetricKind) -> u64 {
        match metric {
            MetricKind::Dealt => self.damage_dealt,
            MetricKind::Received => self.damage_received,
            MetricKind::Healing => self.healing,
            MetricKind::Shields => self.shields,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterSnapshot {
    pub status: EncounterStatus,
    pub partial: bool,
    pub players: Vec<PlayerStats>,
    pub ignored_lines: u64,
}

#[derive(Debug, Default)]
pub struct CombatMeter {
    status: EncounterStatus,
    partial: bool,
    paused: bool,
    players: BTreeMap<String, PlayerStats>,
    current_caster: Option<String>,
    ignored_lines: u64,
}

impl CombatMeter {
    pub fn process_line(&mut self, line: &str) {
        if line.len() > MAX_LINE_BYTES {
            self.ignored_lines += 1;
            return;
        }

        let line = normalize_line(line);
        if line.is_empty() || should_skip_line(&line) {
            return;
        }

        if line.contains("CREATION DU COMBAT") {
            self.reset();
            self.status = EncounterStatus::Active;
            return;
        }

        if line.contains("[FIGHT] End fight")
            || line.contains("Combat terminé")
            || line.contains("NetInFight Removed")
        {
            if self.status != EncounterStatus::Waiting {
                self.status = EncounterStatus::Ended;
            }
            return;
        }

        if self.paused {
            return;
        }

        if let Some(captures) = PLAYER_JOIN.captures(&line) {
            self.ensure_encounter();
            if captures
                .get(4)
                .is_some_and(|value| value.as_str() == "true")
            {
                return;
            }
            let name = normalize_entity(&captures[1]);
            if name.is_empty() {
                return;
            }
            if !self.players.contains_key(&name) && self.players.len() >= MAX_PLAYERS {
                self.ignored_lines += 1;
                return;
            }
            let breed = captures[2].parse::<u8>().ok();
            let player_id = captures[3].parse::<i64>().ok();
            self.players
                .entry(name.clone())
                .and_modify(|player| {
                    player.breed = breed.or(player.breed);
                    player.player_id = player_id.or(player.player_id);
                })
                .or_insert(PlayerStats {
                    name,
                    breed,
                    player_id,
                    ..PlayerStats::default()
                });
            return;
        }

        if let Some(captures) = SPELL_CAST.captures(&line) {
            self.ensure_encounter();
            self.current_caster = Some(normalize_entity(&captures[1]));
            return;
        }

        if let Some(captures) = DAMAGE.captures(&line) {
            self.ensure_encounter();
            let target = normalize_entity(&captures[1]);
            let Some(amount) = parse_amount(&captures[2]) else {
                self.ignored_lines += 1;
                return;
            };
            if let Some(player) = self.players.get_mut(&target) {
                player.damage_received = player.damage_received.saturating_add(amount);
            }
            if let Some(caster) = self.current_caster.clone() {
                if let Some(player) = self.players.get_mut(&caster) {
                    player.damage_dealt = player.damage_dealt.saturating_add(amount);
                }
            }
            return;
        }

        if let Some(captures) = HEALING.captures(&line) {
            self.ensure_encounter();
            let target = normalize_entity(&captures[1]);
            let Some(amount) = parse_amount(&captures[2]) else {
                self.ignored_lines += 1;
                return;
            };
            let owner = self.current_caster.clone().unwrap_or(target);
            if let Some(player) = self.players.get_mut(&owner) {
                player.healing = player.healing.saturating_add(amount);
            }
            return;
        }

        if let Some(captures) = SHIELD.captures(&line) {
            self.ensure_encounter();
            let Some(amount) = parse_amount(&captures[2]) else {
                self.ignored_lines += 1;
                return;
            };
            if let Some(caster) = self.current_caster.clone() {
                if let Some(player) = self.players.get_mut(&caster) {
                    player.shields = player.shields.saturating_add(amount);
                }
            }
        }
    }

    pub fn snapshot(&self) -> EncounterSnapshot {
        EncounterSnapshot {
            status: if self.paused {
                EncounterStatus::Paused
            } else {
                self.status
            },
            partial: self.partial,
            players: self.players.values().cloned().collect(),
            ignored_lines: self.ignored_lines,
        }
    }

    pub fn reset(&mut self) {
        self.status = EncounterStatus::Waiting;
        self.partial = false;
        self.players.clear();
        self.current_caster = None;
        self.ignored_lines = 0;
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    fn ensure_encounter(&mut self) {
        if self.status == EncounterStatus::Ended {
            self.players.clear();
            self.current_caster = None;
            self.ignored_lines = 0;
        }
        if self.status == EncounterStatus::Waiting || self.status == EncounterStatus::Ended {
            self.status = EncounterStatus::Partial;
            self.partial = true;
        }
    }
}

fn normalize_line(value: &str) -> String {
    let value = value.replace(
        ['\u{00a0}', '\u{202f}', '\u{2007}', '\u{2009}', '\u{feff}'],
        " ",
    );
    let mut normalized = String::with_capacity(value.len());
    let mut previous_space = false;
    for character in value.trim().chars() {
        let is_space = character == ' ' || character == '\t';
        if is_space {
            if !previous_space {
                normalized.push(' ');
            }
        } else {
            normalized.push(character);
        }
        previous_space = is_space;
    }
    normalized
}

fn normalize_entity(value: &str) -> String {
    normalize_line(value)
}

fn parse_amount(value: &str) -> Option<u64> {
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn should_skip_line(value: &str) -> bool {
    let trimmed = value.trim_start();
    trimmed.starts_with("at ")
        || trimmed.starts_with("at\t")
        || trimmed.starts_with("java.")
        || trimmed.starts_with("sun.")
        || trimmed.starts_with("org.")
        || trimmed.starts_with("Caused by")
        || trimmed.starts_with("Exception")
}

#[derive(Debug)]
pub struct LogTailer {
    path: PathBuf,
    offset: u64,
    carry: Vec<u8>,
    discarding_oversized_line: bool,
    identity: Option<u128>,
}

impl LogTailer {
    pub fn from_start(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let metadata = fs::metadata(&path)?;
        Ok(Self {
            identity: Some(file_identity(&metadata)),
            path,
            offset: 0,
            carry: Vec::new(),
            discarding_oversized_line: false,
        })
    }

    pub fn tail_new(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let metadata = fs::metadata(&path)?;
        Ok(Self {
            identity: Some(file_identity(&metadata)),
            offset: metadata.len(),
            path,
            carry: Vec::new(),
            discarding_oversized_line: false,
        })
    }

    pub fn read_available(&mut self) -> std::io::Result<Vec<String>> {
        let metadata = fs::metadata(&self.path)?;
        let identity = file_identity(&metadata);
        if self.identity.is_some_and(|current| current != identity) || metadata.len() < self.offset
        {
            self.offset = 0;
            self.carry.clear();
            self.discarding_oversized_line = false;
        }
        self.identity = Some(identity);

        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        file.by_ref()
            .take(MAX_READ_BYTES as u64)
            .read_to_end(&mut bytes)?;
        self.offset += bytes.len() as u64;

        if bytes.is_empty() {
            return Ok(Vec::new());
        }

        let bytes = if self.discarding_oversized_line {
            let Some(line_end) = bytes.iter().position(|byte| *byte == b'\n') else {
                return Ok(Vec::new());
            };
            self.discarding_oversized_line = false;
            &bytes[line_end + 1..]
        } else {
            &bytes
        };

        self.carry.extend(bytes);
        let mut lines = Vec::new();
        let mut start = 0;
        for index in 0..self.carry.len() {
            if self.carry[index] != b'\n' {
                continue;
            }
            let mut end = index;
            if end > start && self.carry[end - 1] == b'\r' {
                end -= 1;
            }
            if end - start <= MAX_LINE_BYTES {
                lines.push(String::from_utf8_lossy(&self.carry[start..end]).into_owned());
            }
            start = index + 1;
        }
        if start > 0 {
            self.carry.drain(..start);
        }
        if self.carry.len() > MAX_LINE_BYTES {
            self.carry.clear();
            self.discarding_oversized_line = true;
        }
        Ok(lines)
    }
}

#[cfg(unix)]
fn file_identity(metadata: &Metadata) -> u128 {
    use std::os::unix::fs::MetadataExt;
    ((metadata.dev() as u128) << 64) | metadata.ino() as u128
}

#[cfg(windows)]
fn file_identity(metadata: &Metadata) -> u128 {
    use std::os::windows::fs::MetadataExt;
    metadata.creation_time() as u128
}

#[cfg(not(any(unix, windows)))]
fn file_identity(metadata: &Metadata) -> u128 {
    metadata.len() as u128
}

pub fn discover_log_file() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let app_data = std::env::var_os("APPDATA").map(PathBuf::from);
    candidate_log_paths(home.as_deref(), app_data.as_deref())
        .into_iter()
        .find(|path| path.is_file())
}

pub fn candidate_log_paths(home: Option<&Path>, app_data: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(home) = home {
        candidates.extend([
            home.join("Library/Logs/zaap/wakfu/logs/wakfu.log"),
            home.join("Library/Logs/zaap/wakfu-beta/logs/wakfu.log"),
            home.join("SteamLibrary/steamapps/common/Wakfu/preferences/logs/wakfu.log"),
            home.join("Library/Application Support/Steam/steamapps/common/Wakfu/preferences/logs/wakfu.log"),
            home.join("Library/Application Support/zaap/gamesLogs/wakfu/logs/wakfu.log"),
            home.join(".local/share/Steam/steamapps/common/Wakfu/preferences/logs/wakfu.log"),
        ]);
    }
    if let Some(app_data) = app_data {
        candidates.extend([
            app_data.join("zaap/gamesLogs/wakfu/logs/wakfu.log"),
            app_data.join("Wakfu/logs/wakfu.log"),
        ]);
    }

    candidates
}
