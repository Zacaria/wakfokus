use std::collections::{BTreeMap, VecDeque};
use std::sync::LazyLock;

use regex::Regex;

use crate::{log_time_distance, LOG_TIMESTAMP, PLAYER_JOIN};

static FIGHT_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"fightId=(\d+)").unwrap());
static END_FIGHT_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[FIGHT\] End fight with id (-?\d+)").unwrap());
static TURN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Discarded inbound message \w+@[0-9a-fA-F]+\{\w+=(-?\d+),\s*\w+=(-?\d+),\s*\w+=-?\d+,\s*\w+=-?\d+,\s*\w+=(-?\d+),\s*\w+=\w+@[0-9a-fA-F]+\}").unwrap()
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnStart {
    pub fight_id: i64,
    pub fighter_id: i64,
    pub name: String,
    pub controlled_by_ai: bool,
}

#[derive(Default, Debug)]
struct Fight {
    fighters: BTreeMap<i64, (String, bool)>,
    recent: BTreeMap<i64, u32>,
}

#[derive(Default, Debug)]
pub struct TurnTracker {
    fights: BTreeMap<i64, Fight>,
    order: VecDeque<i64>,
    in_fight: bool,
    active_fight: Option<i64>,
}

pub fn is_network_line(line: &str) -> bool {
    line.contains("DefaultChannelPipeline")
}

impl TurnTracker {
    pub fn in_fight(&self) -> bool {
        self.in_fight
    }

    pub fn resume(&mut self, recovery: &[String]) {
        for line in recovery {
            if PLAYER_JOIN.is_match(line) {
                if let Some(id) = FIGHT_ID.captures(line).and_then(|c| c[1].parse().ok()) {
                    self.in_fight = true;
                    self.active_fight = Some(id);
                }
                self.learn(line);
            }
        }
    }

    pub fn learn(&mut self, line: &str) {
        let Some(join) = PLAYER_JOIN.captures(line) else {
            return;
        };
        let Some(fight_id) = FIGHT_ID
            .captures(line)
            .and_then(|c| c[1].parse::<i64>().ok())
        else {
            return;
        };
        let Ok(fighter_id) = join[3].parse::<i64>() else {
            return;
        };
        if !self.fights.contains_key(&fight_id) {
            if self.order.len() == 4 {
                if let Some(old) = self.order.pop_front() {
                    self.fights.remove(&old);
                }
            }
            self.order.push_back(fight_id);
        }
        self.fights
            .entry(fight_id)
            .or_default()
            .fighters
            .insert(fighter_id, (join[1].to_owned(), &join[4] == "true"));
    }

    pub fn observe(&mut self, line: &str) -> Option<TurnStart> {
        if line.contains("CREATION DU COMBAT") {
            self.in_fight = true;
            self.active_fight = None;
        } else if PLAYER_JOIN.is_match(line) {
            if let Some(id) = FIGHT_ID.captures(line).and_then(|c| c[1].parse().ok()) {
                self.active_fight = Some(id);
                self.in_fight = true;
            }
        } else if line.contains("[FIGHT] End fight")
            || line.contains("Combat terminé")
            || line.contains("NetInFight Removed")
            || line.contains("on quitte le monde")
        {
            let ended = END_FIGHT_ID.captures(line).and_then(|c| c[1].parse().ok());
            if ended.is_none() || self.active_fight.is_none() || ended == self.active_fight {
                self.in_fight = false;
                self.active_fight = None;
            }
        }
        self.learn(line);
        if !is_network_line(line) {
            return None;
        }
        let c = TURN.captures(line)?;
        let fighter_id = c[1].parse::<i64>().ok()?;
        if c[2].parse::<i64>().ok()? < 1000 {
            return None;
        }
        let fight_id = c[3].parse::<i64>().ok()?;
        let stamp = LOG_TIMESTAMP.captures(line)?;
        let h = stamp[1].parse::<u32>().ok()?;
        let m = stamp[2].parse::<u32>().ok()?;
        let s = stamp[3].parse::<u32>().ok()?;
        let ms = stamp[4].parse::<u32>().ok()?;
        if h >= 24 || m >= 60 || s >= 60 {
            return None;
        }
        let time = ((h * 60 + m) * 60 + s) * 1000 + ms;
        let fight = self.fights.get_mut(&fight_id)?;
        let (name, controlled_by_ai) = fight.fighters.get(&fighter_id)?.clone();
        self.in_fight = true;
        self.active_fight = Some(fight_id);
        if fight.recent.get(&fighter_id).is_some_and(|&prev| {
            log_time_distance(time, prev).is_some_and(|d| d < 3000)
                || log_time_distance(prev, time).is_some_and(|d| d < 3000)
        }) {
            return None;
        }
        fight.recent.insert(fighter_id, time);
        Some(TurnStart {
            fight_id,
            fighter_id,
            name,
            controlled_by_ai,
        })
    }
}
