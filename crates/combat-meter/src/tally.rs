use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{prompter::canonical_name, LOG_TIMESTAMP, MILLIS_PER_DAY};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tally {
    pub seen_at: u64,
    pub log_ms: u32,
    pub active_ms: u64,
    pub fights: u64,
    pub kamas: u64,
    pub loot: BTreeMap<String, u64>,
    pub xp: BTreeMap<String, u64>,
    pub total_fights: u64,
    pub last_drop: BTreeMap<String, u64>,
    pub last_end_ms: Option<u32>,
    #[serde(skip)]
    pending: Vec<(String, u32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TallyView {
    pub xp_per_hour: Option<u64>,
    pub fights: u64,
    pub kamas: u64,
    pub loot: Vec<TallyItem>,
    pub xp: Vec<TallyCharacter>,
    pub hunts: Vec<TallyHunt>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TallyItem {
    pub name: String,
    pub amount: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TallyCharacter {
    pub name: String,
    pub amount: u64,
    pub breed: Option<u8>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TallyHunt {
    pub name: String,
    pub ago: Option<u64>,
    pub tracked: u64,
}

fn number(text: &str) -> Option<u64> {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .parse()
        .ok()
}
fn forward(from: u32, to: u32) -> u32 {
    (to + MILLIS_PER_DAY - from) % MILLIS_PER_DAY
}

impl Tally {
    pub fn observe(&mut self, line: &str, now: u64) -> bool {
        let Some((_, payload)) = line.split_once(" - ") else {
            return false;
        };
        let Some(message) = payload
            .strip_prefix("[Information (combat)] ")
            .or_else(|| payload.strip_prefix("[Information (jeu)] "))
        else {
            return false;
        };
        let Some(c) = LOG_TIMESTAMP.captures(line) else {
            return false;
        };
        let parts: Option<Vec<u32>> = (1..=4).map(|i| c[i].parse().ok()).collect();
        let Some(p) = parts else { return false };
        if p[0] >= 24 || p[1] >= 60 || p[2] >= 60 {
            return false;
        }
        let time = ((p[0] * 60 + p[1]) * 60 + p[2]) * 1000 + p[3];
        let delta = forward(self.log_ms, time);
        if self.seen_at != 0
            && (now.saturating_sub(self.seen_at) > 1800
                || (delta > 1_800_000 && delta < 43_200_000))
        {
            self.active_ms = 0;
            self.fights = 0;
            self.kamas = 0;
            self.loot.clear();
            self.xp.clear();
            self.pending.clear();
            self.last_end_ms = None;
        } else if self.seen_at != 0 && delta < 43_200_000 {
            self.active_ms += u64::from(delta);
        }
        if self.seen_at == 0 || delta < 43_200_000 || now.saturating_sub(self.seen_at) > 1800 {
            self.log_ms = time;
        }
        self.seen_at = now;
        if message.starts_with("Combat terminé,") {
            if self.last_end_ms.is_none_or(|old| {
                let distance = forward(old, time);
                distance > 3000 && distance < MILLIS_PER_DAY - 3000
            }) {
                self.fights += 1;
                self.total_fights += 1;
                self.last_end_ms = Some(time);
                for (name, at) in self.pending.drain(..) {
                    if forward(at, time) < 3000 {
                        self.last_drop.insert(name, self.total_fights);
                    }
                }
            }
        } else if let Some(text) = message
            .strip_prefix("Vous avez gagné ")
            .and_then(|s| s.strip_suffix(" kamas."))
        {
            if let Some(amount) = number(text) {
                self.kamas += amount;
            }
        } else if let Some(text) = message
            .strip_prefix("Vous avez ramassé ")
            .and_then(|s| s.trim_end().strip_suffix('.'))
        {
            if let Some((amount, name)) = text.split_once('x') {
                if let Some(amount) = number(amount) {
                    let name = name.trim().to_string();
                    if !name.is_empty() {
                        *self.loot.entry(name.clone()).or_default() += amount;
                        self.last_drop.insert(name.clone(), self.total_fights);
                        self.pending.retain(|(_, at)| forward(*at, time) < 3000);
                        self.pending.push((name, time));
                    }
                }
            }
        } else if let Some((name, rest)) = message.split_once(':') {
            if let Some(amount) = rest
                .trim_start()
                .strip_prefix('+')
                .and_then(|s| s.split_once(" points d'XP").map(|(n, _)| n))
                .and_then(number)
            {
                *self.xp.entry(name.trim().to_string()).or_default() += amount;
            }
        }
        true
    }

    pub fn view(&self, characters: &BTreeSet<String>, hunted: &[String], now: u64) -> TallyView {
        let names: BTreeSet<_> = characters.iter().map(|n| canonical_name(n)).collect();
        let stale = self.seen_at == 0 || now.saturating_sub(self.seen_at) > 1800;
        let hunts = hunted
            .iter()
            .map(|name| TallyHunt {
                name: name.clone(),
                ago: self
                    .last_drop
                    .iter()
                    .filter(|(n, _)| canonical_name(n) == canonical_name(name))
                    .map(|(_, f)| self.total_fights.saturating_sub(*f))
                    .min(),
                tracked: self.total_fights,
            })
            .collect();
        let mut result = TallyView {
            hunts,
            ..TallyView::default()
        };
        if stale {
            return result;
        }
        result.fights = self.fights;
        result.kamas = self.kamas;
        result.loot = self
            .loot
            .iter()
            .map(|(name, amount)| TallyItem {
                name: name.clone(),
                amount: *amount,
            })
            .collect();
        result
            .loot
            .sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.name.cmp(&b.name)));
        result.xp = self
            .xp
            .iter()
            .filter(|(name, _)| names.contains(&canonical_name(name)))
            .map(|(name, amount)| TallyCharacter {
                name: name.clone(),
                amount: *amount,
                breed: None,
            })
            .collect();
        result
            .xp
            .sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.name.cmp(&b.name)));
        let xp: u64 = result.xp.iter().map(|c| c.amount).sum();
        if self.active_ms >= 300_000 && xp > 0 {
            result.xp_per_hour = Some(
                ((xp as u128 * 3_600_000) / u128::from(self.active_ms)).min(u128::from(u64::MAX))
                    as u64,
            );
        }
        result
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => {
                if let Ok(value) = serde_json::from_slice(&bytes) {
                    return Ok(value);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => {}
        }
        let mut aside = path.as_os_str().to_os_string();
        aside.push(".corrupt");
        let aside = Path::new(&aside);
        if aside.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "corrupt tally backup exists",
            ));
        }
        std::fs::rename(path, aside)?;
        Ok(Self::default())
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(&mut file, self)?;
        file.flush()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}
