use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, Metadata};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;
use serde::{Deserialize, Serialize};

mod effect_hints;
mod history;

pub use history::{
    CharacterHistory, CharacterHistorySnapshot, CharacterHistoryStore, EncounterHistory, Sex,
};

const MAX_PLAYERS: usize = 64;
const MAX_LINE_BYTES: usize = 64 * 1024;
const MAX_READ_BYTES: usize = 4 * 1024 * 1024;
const MAX_READ_BATCHES_PER_EVENT: usize = 4;
const MAX_RECENT_LOG_EVENTS: usize = 256;
const MIRRORED_EVENT_WINDOW_MS: u32 = 300;
const MIRRORED_CREATION_WINDOW_MS: u32 = 2_000;
const MAX_MIRRORED_ARRIVAL_DELAY: Duration = Duration::from_secs(5);
const MILLIS_PER_DAY: u32 = 24 * 60 * 60 * 1_000;

static PLAYER_JOIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"fightId=\d+\s+(.+?)\s+breed\s*:\s*(\d+)\s+\[(-?\d+)\]\s+isControlledByAI=(true|false)",
    )
    .expect("valid player join regex")
});
static SUMMON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\[Information \(combat\)\]\s+(.+?):\s+invoque\s+(?:un\(e\)|une?|des?)\s+(.+?)\s*$",
    )
    .expect("valid summon regex")
});
static ELEMENTAL_MASTERY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\[Information \(combat\)\]\s+(.+?):\s+[0-9][0-9 ]*\s+ma[iî]trise\s+[ée]l[ée]mentaire\s*$").expect("valid mastery regex")
});
static EFFECT_QUALIFIER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(([^()]*)\)").expect("valid effect qualifier regex"));
static SPELL_CAST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?)\s+lance\s+le\s+sort\s+(.+)")
        .expect("valid spell cast regex")
});
static PLAYER_KO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?)\s+est KO\s+!\s*$")
        .expect("valid player KO regex")
});
static OUT_OF_COMBAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?)\s+est hors-combat\s+!\s*$")
        .expect("valid out-of-combat regex")
});
static DAMAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?):\s+\+?-([0-9][0-9 ]*)\s+PV")
        .expect("valid damage regex")
});
static HEALING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?):\s+\+([0-9][0-9 ]*)\s+PV")
        .expect("valid healing regex")
});
static REGENERATION_POTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)potion de r[ée]g[ée]n[ée]ration").expect("valid potion regex")
});
static SHIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?):\s+([0-9][0-9 ]*)\s+Armure")
        .expect("valid shield regex")
});
static TURN_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+\d+\s+secondes?\s+report[ée]+es?\s+pour\s+le\s+tour\s+suivant")
        .expect("valid turn end regex")
});
static BERSERK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[Information \(combat\)\]\s+(.+?):\s+Berserk\s+\(Niv\.").unwrap()
});

/// How long a brief face reaction keeps priority over a weaker one, in log time.
const FACE_REACTION_MS: u32 = 2_000;

static LOG_TIMESTAMP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{2}):(\d{2}):(\d{2}),(\d{3})\b").expect("valid log timestamp regex")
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
    #[serde(default)]
    pub eliminations: u64,
    pub suffered_kos: u64,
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

/// Brief expression a player's head shows after a combat event, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceReaction {
    Hit,
    HealGiven,
    Healed,
    Berserk,
    Kill,
    Ko,
}

/// Live face of one player: the latest brief reaction plus durable states.
/// `reaction_seq` grows on every new reaction so a viewer can replay it once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceState {
    pub reaction: Option<FaceReaction>,
    pub reaction_seq: u64,
    pub knocked_out: bool,
    pub berserk: bool,
    #[serde(skip)]
    reaction_at_ms: Option<u32>,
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
    discard_finalization: bool,
    encounter_generation: u64,
    players: BTreeMap<String, PlayerStats>,
    current_caster: Option<String>,
    /// Owners seen casting each spell this encounter, keyed by accent-folded spell name.
    spell_casters: BTreeMap<String, Vec<String>>,
    summon_owners: BTreeMap<String, String>,
    pending_summoner: Option<(String, u32)>,
    recent_damage_sources: BTreeMap<String, String>,
    ignored_lines: u64,
    completed: VecDeque<EncounterSnapshot>,
    observed_players: VecDeque<PlayerStats>,
    recent_log_events: VecDeque<RecentLogEvent>,
    mirrored_client_copies: usize,
    faces: BTreeMap<String, FaceState>,
    face_seq: u64,
    line_ms: Option<u32>,
}

#[derive(Debug)]
struct RecentLogEvent {
    timestamp_ms: u32,
    fingerprint: String,
    copies_seen: usize,
    observed_at: Instant,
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
        if self.is_mirrored_duplicate(&line) {
            return;
        }
        self.line_ms = timestamped_combat_event(&line).map(|(ms, _)| ms);

        if line.contains("CREATION DU COMBAT") {
            self.reset_mirror_detection_for_new_encounter(&line);
            self.clear_current();
            self.encounter_generation = self.encounter_generation.saturating_add(1);
            self.status = EncounterStatus::Active;
            self.partial = self.paused;
            self.discard_finalization = self.paused;
            return;
        }

        if line.contains("on quitte le monde") {
            if self.status != EncounterStatus::Waiting {
                self.status = EncounterStatus::Ended;
            }
            self.recent_log_events.clear();
            self.mirrored_client_copies = 0;
            self.current_caster = None;
            self.recent_damage_sources.clear();
            self.faces.clear();
            return;
        }

        if line.contains("[FIGHT] End fight")
            || line.contains("Combat terminé")
            || line.contains("NetInFight Removed")
        {
            if matches!(
                self.status,
                EncounterStatus::Active | EncounterStatus::Partial
            ) && !self.discard_finalization
            {
                self.status = EncounterStatus::Ended;
                self.completed.push_back(self.snapshot());
            } else if self.status != EncounterStatus::Waiting {
                self.status = EncounterStatus::Ended;
            }
            self.recent_log_events.clear();
            self.mirrored_client_copies = 0;
            self.recent_damage_sources.clear();
            self.faces.clear();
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
                let name = normalize_entity(&captures[1]);
                self.pair_pending_summon(&name);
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
                    name: name.clone(),
                    breed,
                    player_id,
                    ..PlayerStats::default()
                });
            if let Some(player) = self.players.get(&name) {
                self.observed_players.push_back(player.clone());
            }
            return;
        }

        if let Some(captures) = SUMMON.captures(&line) {
            self.ensure_encounter();
            let owner = self.summon_owner(&normalize_entity(&captures[1]));
            let summon = normalize_entity(&captures[2]);
            if summon.eq_ignore_ascii_case("créature du Gobgob") {
                self.pending_summoner = self.line_ms.map(|stamp| (owner, stamp));
            } else if owner != summon && self.summon_owners.len() < 512 {
                self.summon_owners.insert(summon, owner);
            }
            return;
        }

        if let Some(captures) = ELEMENTAL_MASTERY.captures(&line) {
            self.pair_pending_summon(&normalize_entity(&captures[1]));
            return;
        }

        if TURN_END.is_match(&line) {
            self.current_caster = None;
            return;
        }

        if let Some(captures) = SPELL_CAST.captures(&line) {
            self.ensure_encounter();
            self.recent_damage_sources.clear();
            let caster = normalize_entity(&captures[1]);
            if let Some(face) = self.faces.get_mut(&caster) {
                face.knocked_out = false;
            }
            let spell = fold(&captures[2]);
            let spell = spell
                .strip_suffix("(critiques)")
                .unwrap_or(&spell)
                .trim_end();
            let owner = self.summon_owner(&caster);
            if self.spell_casters.len() < 512 || self.spell_casters.contains_key(spell) {
                let owners = self.spell_casters.entry(spell.to_string()).or_default();
                if !owners.contains(&owner) && owners.len() < 8 {
                    owners.push(owner);
                }
            }
            self.current_caster = Some(caster);
            return;
        }

        if let Some(captures) = BERSERK.captures(&line) {
            self.ensure_encounter();
            let name = normalize_entity(&captures[1]);
            if self.react(&name, FaceReaction::Berserk) {
                self.faces.entry(name).or_default().berserk = true;
            }
            return;
        }

        if let Some(captures) = PLAYER_KO.captures(&line) {
            self.ensure_encounter();
            let name = normalize_entity(&captures[1]);
            if let Some(player) = self.players.get_mut(&name) {
                player.suffered_kos = player.suffered_kos.saturating_add(1);
            }
            self.knock_out(&name);
            self.attribute_elimination(&name);
            return;
        }

        if let Some(captures) = OUT_OF_COMBAT.captures(&line) {
            self.ensure_encounter();
            let name = normalize_entity(&captures[1]);
            self.knock_out(&name);
            self.attribute_elimination(&name);
            return;
        }

        if let Some(captures) = DAMAGE.captures(&line) {
            self.ensure_encounter();
            let target = normalize_entity(&captures[1]);
            let Some(amount) = parse_amount(&captures[2]) else {
                self.ignored_lines += 1;
                return;
            };
            let caster =
                self.effect_source(&line[captures.get(0).unwrap().end()..], EffectKind::Damage);
            if caster.as_ref() == Some(&target) {
                self.recent_damage_sources.remove(&target);
                return;
            }
            if let Some(player) = self.players.get_mut(&target) {
                player.damage_received = player.damage_received.saturating_add(amount);
            }
            self.react(&target, FaceReaction::Hit);
            // Friendly fire (a player or a player's summon hitting another one) is not damage dealt.
            let on_ally = self.players.contains_key(&self.summon_owner(&target));
            if let Some(caster) =
                caster.filter(|caster| !(on_ally && self.players.contains_key(caster)))
            {
                self.recent_damage_sources
                    .insert(target.clone(), caster.clone());
                if let Some(player) = self.players.get_mut(&caster) {
                    player.damage_dealt = player.damage_dealt.saturating_add(amount);
                }
            } else {
                self.recent_damage_sources.remove(&target);
            }
            return;
        }

        if let Some(captures) = HEALING.captures(&line) {
            if REGENERATION_POTION.is_match(&line[captures.get(0).unwrap().end()..]) {
                return;
            }
            self.ensure_encounter();
            let target = normalize_entity(&captures[1]);
            let Some(amount) = parse_amount(&captures[2]) else {
                self.ignored_lines += 1;
                return;
            };
            let owner = self
                .effect_source(&line[captures.get(0).unwrap().end()..], EffectKind::Heal)
                .unwrap_or(target.clone());
            if let Some(player) = self.players.get_mut(&owner) {
                player.healing = player.healing.saturating_add(amount);
            }
            if self.react(&target, FaceReaction::Healed) {
                let face = self.faces.entry(target.clone()).or_default();
                face.knocked_out = false;
                face.berserk = false;
            }
            if owner != target {
                self.react(&owner, FaceReaction::HealGiven);
            }
            return;
        }

        if let Some(captures) = SHIELD.captures(&line) {
            self.ensure_encounter();
            let Some(amount) = parse_amount(&captures[2]) else {
                self.ignored_lines += 1;
                return;
            };
            if let Some(caster) =
                self.effect_source(&line[captures.get(0).unwrap().end()..], EffectKind::Armor)
            {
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

    /// Live faces of the current encounter's players, keyed by name.
    pub fn faces(&self) -> &BTreeMap<String, FaceState> {
        &self.faces
    }

    pub fn reset(&mut self) {
        self.clear_current();
        self.completed.clear();
        self.observed_players.clear();
        self.recent_log_events.clear();
        self.mirrored_client_copies = 0;
    }

    pub fn encounter_generation(&self) -> u64 {
        self.encounter_generation
    }

    pub fn take_completed_encounter(&mut self) -> Option<EncounterSnapshot> {
        self.completed.pop_front()
    }

    pub fn take_observed_players(&mut self) -> Vec<PlayerStats> {
        self.observed_players.drain(..).collect()
    }

    pub fn discard_completed_encounters(&mut self) {
        self.completed.clear();
    }

    fn effect_summon(&self, detail: &str) -> Option<String> {
        EFFECT_QUALIFIER.captures_iter(detail).find_map(|capture| {
            let name = normalize_entity(&capture[1]);
            self.summon_owners.contains_key(&name).then_some(name)
        })
    }

    /// Who placed the effect behind a damage, heal or armor line, resolved to its owner.
    /// A summon named in the qualifiers wins; then a known delayed effect (Stratf'Overlay's
    /// table) goes to the only fighter seen casting one of its spells, else to the only player
    /// of its class, else to nobody; any other line goes to the current caster.
    fn effect_source(&self, detail: &str, kind: EffectKind) -> Option<String> {
        if let Some(summon) = self.effect_summon(detail) {
            return Some(self.summon_owner(&summon));
        }
        for capture in EFFECT_QUALIFIER.captures_iter(detail) {
            let qualifier = fold(&capture[1]);
            let mut hints = effect_hints::EFFECT_HINTS
                .iter()
                .filter(|(name, hint_kind, _, _)| *name == qualifier && *hint_kind == kind)
                .peekable();
            if hints.peek().is_none() {
                continue;
            }
            let mut casters: Vec<&String> = Vec::new();
            let mut breeds = Vec::new();
            for (_, _, breed, spells) in hints {
                breeds.push(*breed);
                for owner in spells
                    .split('|')
                    .filter_map(|spell| self.spell_casters.get(spell))
                    .flatten()
                {
                    if !casters.contains(&owner) {
                        casters.push(owner);
                    }
                }
            }
            if let [only] = casters.as_slice() {
                return Some((*only).clone());
            }
            if !casters.is_empty() {
                return None;
            }
            let mut class = self
                .players
                .values()
                .filter(|player| player.breed.is_some_and(|breed| breeds.contains(&breed)));
            return match (class.next(), class.next()) {
                (Some(only), None) => Some(only.name.clone()),
                _ => None,
            };
        }
        self.current_caster
            .as_ref()
            .map(|caster| self.summon_owner(caster))
    }

    fn pair_pending_summon(&mut self, summon: &str) {
        let Some((owner, stamp)) = self.pending_summoner.clone() else {
            return;
        };
        let Some(now) = self.line_ms else { return };
        let elapsed = (now + MILLIS_PER_DAY - stamp) % MILLIS_PER_DAY;
        if elapsed >= 3000 {
            self.pending_summoner = None;
        } else if owner != summon && self.summon_owners.len() < 512 {
            self.summon_owners.insert(summon.to_string(), owner);
            self.pending_summoner = None;
        }
    }

    fn summon_owner(&self, name: &str) -> String {
        let mut owner = name;
        for _ in 0..5 {
            match self.summon_owners.get(owner) {
                Some(next) => owner = next,
                None => break,
            }
        }
        owner.to_string()
    }

    fn clear_current(&mut self) {
        self.summon_owners.clear();
        self.spell_casters.clear();
        self.pending_summoner = None;
        self.status = EncounterStatus::Waiting;
        self.partial = false;
        self.discard_finalization = false;
        self.players.clear();
        self.current_caster = None;
        self.recent_damage_sources.clear();
        self.ignored_lines = 0;
        self.faces.clear();
    }

    fn attribute_elimination(&mut self, target: &str) {
        let finishing_source = self.recent_damage_sources.remove(target);
        if let Some(caster) = finishing_source.filter(|caster| caster != target) {
            if let Some(player) = self.players.get_mut(&caster) {
                player.eliminations = player.eliminations.saturating_add(1);
            }
            self.react(&caster, FaceReaction::Kill);
        }
    }

    fn knock_out(&mut self, name: &str) {
        let already_out = self.faces.get(name).is_some_and(|face| face.knocked_out);
        if !already_out && self.react(name, FaceReaction::Ko) {
            let face = self.faces.entry(name.to_string()).or_default();
            face.knocked_out = true;
            face.berserk = false;
        }
    }

    /// Records a brief reaction for a player character. A weaker reaction does not
    /// replace a stronger one still playing. Returns false for non-players.
    fn react(&mut self, name: &str, reaction: FaceReaction) -> bool {
        if !self.players.contains_key(name) {
            return false;
        }
        let now = self.line_ms;
        let face = self.faces.entry(name.to_string()).or_default();
        let still_playing = match (face.reaction_at_ms, now) {
            (Some(at), Some(now)) => {
                log_time_distance(now, at).is_some_and(|elapsed| elapsed < FACE_REACTION_MS)
            }
            _ => false,
        };
        if still_playing && face.reaction.is_some_and(|current| current > reaction) {
            return true;
        }
        self.face_seq = self.face_seq.saturating_add(1);
        face.reaction = Some(reaction);
        face.reaction_seq = self.face_seq;
        face.reaction_at_ms = now;
        true
    }

    pub fn set_paused(&mut self, paused: bool) {
        if paused
            && matches!(
                self.status,
                EncounterStatus::Active | EncounterStatus::Partial
            )
        {
            self.partial = true;
            self.discard_finalization = true;
        }
        self.paused = paused;
    }

    pub fn mark_partial(&mut self) {
        if self.status != EncounterStatus::Waiting {
            self.partial = true;
            self.discard_finalization = true;
        }
    }

    pub fn mark_recovered_partial(&mut self) {
        if self.status != EncounterStatus::Waiting {
            self.partial = true;
        }
    }

    fn ensure_encounter(&mut self) {
        if self.status == EncounterStatus::Ended {
            self.summon_owners.clear();
            self.spell_casters.clear();
            self.pending_summoner = None;
            self.players.clear();
            self.faces.clear();
            self.current_caster = None;
            self.recent_damage_sources.clear();
            self.ignored_lines = 0;
            self.discard_finalization = false;
        }
        if self.status == EncounterStatus::Waiting || self.status == EncounterStatus::Ended {
            self.encounter_generation = self.encounter_generation.saturating_add(1);
            self.status = EncounterStatus::Partial;
            self.partial = true;
        }
    }

    fn is_mirrored_duplicate(&mut self, line: &str) -> bool {
        let Some((timestamp_ms, fingerprint)) = timestamped_combat_event(line) else {
            return false;
        };
        let observed_at = Instant::now();
        let is_creation = fingerprint.contains("CREATION DU COMBAT");
        let is_player_join = PLAYER_JOIN.is_match(fingerprint);
        let is_mirror_probe = is_creation || is_player_join;
        let mirror_window_ms = if is_mirror_probe {
            MIRRORED_CREATION_WINDOW_MS
        } else {
            MIRRORED_EVENT_WINDOW_MS
        };
        let matching_index = self.recent_log_events.iter().rposition(|event| {
            event.fingerprint == fingerprint
                && observed_at.saturating_duration_since(event.observed_at)
                    <= MAX_MIRRORED_ARRIVAL_DELAY
                && log_time_distance(timestamp_ms, event.timestamp_ms)
                    .is_some_and(|distance| distance <= mirror_window_ms)
        });
        if let Some(index) = matching_index {
            let event = &mut self.recent_log_events[index];
            event.copies_seen = event.copies_seen.saturating_add(1);
            if is_mirror_probe {
                // Every local client logs the same encounter start and roster entries,
                // which gives us the copy count needed to preserve equal-valued hits.
                self.mirrored_client_copies = self.mirrored_client_copies.max(event.copies_seen);
                return true;
            }

            let expected_copies = self.mirrored_client_copies.max(1);
            // Apply the first copy in each complete mirrored-client set.
            let should_suppress =
                expected_copies > 1 && !(event.copies_seen - 1).is_multiple_of(expected_copies);
            if !should_suppress {
                event.timestamp_ms = timestamp_ms;
                event.copies_seen = 1;
                event.observed_at = observed_at;
            }
            return should_suppress;
        }

        if self.recent_log_events.len() >= MAX_RECENT_LOG_EVENTS {
            self.recent_log_events.pop_front();
        }
        self.recent_log_events.push_back(RecentLogEvent {
            timestamp_ms,
            fingerprint: fingerprint.to_string(),
            copies_seen: 1,
            observed_at,
        });
        false
    }

    fn reset_mirror_detection_for_new_encounter(&mut self, line: &str) {
        self.recent_log_events.clear();
        self.mirrored_client_copies = 0;
        if let Some((timestamp_ms, fingerprint)) = timestamped_combat_event(line) {
            self.recent_log_events.push_back(RecentLogEvent {
                timestamp_ms,
                fingerprint: fingerprint.to_string(),
                copies_seen: 1,
                observed_at: Instant::now(),
            });
        }
    }
}

fn timestamped_combat_event(line: &str) -> Option<(u32, &str)> {
    let captures = LOG_TIMESTAMP.captures(line)?;
    let hours = captures[1].parse::<u32>().ok()?;
    let minutes = captures[2].parse::<u32>().ok()?;
    let seconds = captures[3].parse::<u32>().ok()?;
    let millis = captures[4].parse::<u32>().ok()?;
    if hours >= 24 || minutes >= 60 || seconds >= 60 {
        return None;
    }

    let fingerprint = line
        .split_once(" - ")
        .map(|(_, payload)| payload)
        .unwrap_or(line);
    let is_combat_event = fingerprint.contains("[Information (combat)]")
        || fingerprint.contains("CREATION DU COMBAT")
        || PLAYER_JOIN.is_match(fingerprint)
        || fingerprint.contains("[FIGHT] End fight")
        || fingerprint.contains("NetInFight Removed");
    is_combat_event.then_some((
        (((hours * 60) + minutes) * 60 + seconds) * 1_000 + millis,
        fingerprint,
    ))
}

fn log_time_distance(current_ms: u32, previous_ms: u32) -> Option<u32> {
    if current_ms >= previous_ms {
        return Some(current_ms - previous_ms);
    }

    let backwards = previous_ms - current_ms;
    if backwards <= MIRRORED_EVENT_WINDOW_MS {
        return Some(backwards);
    }
    (backwards > MILLIS_PER_DAY / 2).then_some(MILLIS_PER_DAY - previous_ms + current_ms)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectKind {
    Damage,
    Heal,
    Armor,
}

/// Lowercase without French accents, trimmed, to match spell and effect names.
fn fold(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ÿ' => 'y',
            'ç' => 'c',
            '’' => '\'',
            other => other,
        })
        .collect()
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

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LogReadBatch {
    pub lines: Vec<String>,
    pub dropped_data: bool,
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

    pub fn tail_current_encounter(path: impl AsRef<Path>) -> std::io::Result<(Self, Vec<String>)> {
        let path = path.as_ref().to_path_buf();
        let metadata = fs::metadata(&path)?;
        let end = metadata.len();
        let start = end.saturating_sub(MAX_READ_BYTES as u64);
        let mut file = File::open(&path)?;
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::with_capacity((end - start) as usize);
        file.take(end - start).read_to_end(&mut bytes)?;

        let data_start = if start == 0 {
            0
        } else {
            bytes
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(bytes.len(), |index| index + 1)
        };
        let complete_end = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(data_start, |index| index + 1)
            .max(data_start);
        let lines: Vec<String> = String::from_utf8_lossy(&bytes[data_start..complete_end])
            .lines()
            .map(|line| line.trim_end_matches('\r').to_string())
            .collect();
        let last_end = lines.iter().rposition(|line| {
            line.contains("[FIGHT] End fight")
                || line.contains("Combat terminé")
                || line.contains("NetInFight Removed")
                || line.contains("on quitte le monde")
        });
        let recovery_start = lines
            .iter()
            .enumerate()
            .skip(last_end.map_or(0, |index| index + 1))
            .find_map(|(index, line)| {
                (line.contains("CREATION DU COMBAT") || PLAYER_JOIN.is_match(line)).then_some(index)
            });
        let recovered = recovery_start
            .map(|index| lines[index..].to_vec())
            .unwrap_or_default();

        let mut carry = bytes[complete_end..].to_vec();
        let discarding_oversized_line =
            start > 0 && data_start == bytes.len() || carry.len() > MAX_LINE_BYTES;
        if discarding_oversized_line {
            carry.clear();
        }
        Ok((
            Self {
                identity: Some(file_identity(&metadata)),
                path,
                offset: end,
                carry,
                discarding_oversized_line,
            },
            recovered,
        ))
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

    pub fn read_bounded_available(&mut self) -> std::io::Result<LogReadBatch> {
        let mut lines = Vec::new();
        for _ in 0..MAX_READ_BATCHES_PER_EVENT {
            lines.extend(self.read_available()?);
            if !self.has_unread_data()? {
                return Ok(LogReadBatch {
                    lines,
                    dropped_data: false,
                });
            }
        }

        self.skip_to_end()?;
        Ok(LogReadBatch {
            lines,
            dropped_data: true,
        })
    }

    fn has_unread_data(&self) -> std::io::Result<bool> {
        let metadata = fs::metadata(&self.path)?;
        let identity = file_identity(&metadata);
        Ok(
            self.identity.is_some_and(|current| current != identity)
                || metadata.len() > self.offset,
        )
    }

    fn skip_to_end(&mut self) -> std::io::Result<()> {
        let metadata = fs::metadata(&self.path)?;
        self.identity = Some(file_identity(&metadata));
        self.offset = metadata.len();
        self.carry.clear();
        self.discarding_oversized_line = false;
        Ok(())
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

fn log_family_root(path: &Path) -> PathBuf {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return path.to_path_buf();
    };
    let root_name = file_name
        .rsplit_once('.')
        .filter(|(root, suffix)| {
            root.ends_with(".log")
                && !suffix.is_empty()
                && suffix.chars().all(|value| value.is_ascii_digit())
        })
        .map_or(file_name, |(root, _)| root);
    path.with_file_name(root_name)
}

pub fn is_related_log_path(configured_path: &Path, candidate_path: &Path) -> bool {
    let root = log_family_root(configured_path);
    if candidate_path.parent() != root.parent() {
        return false;
    }
    let Some(root_name) = root.file_name().and_then(|name| name.to_str()) else {
        return candidate_path == root;
    };
    let Some(candidate_name) = candidate_path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    candidate_name == root_name
        || candidate_name
            .strip_prefix(root_name)
            .and_then(|suffix| suffix.strip_prefix('.'))
            .is_some_and(|suffix| {
                !suffix.is_empty() && suffix.chars().all(|value| value.is_ascii_digit())
            })
}

pub fn freshest_related_log_file(configured_path: &Path) -> Option<PathBuf> {
    let root = log_family_root(configured_path);
    let parent = root.parent()?;
    fs::read_dir(parent)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_related_log_path(&root, path))
        .filter_map(|path| {
            let modified = fs::metadata(&path).ok()?.modified().ok()?;
            Some((modified, path))
        })
        .max_by(|(left_modified, left_path), (right_modified, right_path)| {
            left_modified
                .cmp(right_modified)
                .then_with(|| left_path.cmp(right_path))
        })
        .map(|(_, path)| path)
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
