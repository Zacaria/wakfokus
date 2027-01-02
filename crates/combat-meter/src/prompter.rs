use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::{timestamped_combat_event, MILLIS_PER_DAY};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    PointeAffutee,
    ResistanceChampetre,
    BaliseAffutee,
    PuissanceDraconique,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alert {
    pub id: u64,
    pub kind: AlertKind,
    pub actor: String,
}

#[derive(Debug, Default)]
pub struct Prompter {
    alerts: Vec<Alert>,
    recent: VecDeque<(AlertKind, String, u32)>,
    next_id: u64,
}

impl Prompter {
    pub fn alerts(&self) -> &[Alert] {
        &self.alerts
    }

    pub fn visible(&self, characters: &BTreeSet<String>) -> Vec<Alert> {
        let names: BTreeSet<_> = characters.iter().map(|name| canonical_name(name)).collect();
        self.alerts
            .iter()
            .filter(|alert| names.contains(&canonical_name(&alert.actor)))
            .take(5)
            .cloned()
            .collect()
    }

    pub fn retain(&mut self, watched: &BTreeSet<AlertKind>) {
        self.alerts.retain(|alert| watched.contains(&alert.kind));
        self.recent.retain(|(kind, _, _)| watched.contains(kind));
    }

    pub fn observe(&mut self, line: &str, watched: &BTreeSet<AlertKind>) -> bool {
        if line.contains("CREATION DU COMBAT") {
            let changed = !self.alerts.is_empty();
            self.alerts.clear();
            self.recent.clear();
            return changed;
        }
        let Some((time, payload)) = timestamped_combat_event(line) else {
            return false;
        };
        let Some(message) = payload.trim().strip_prefix("[Information (combat)] ") else {
            return false;
        };
        let Some((actor, text)) = message.split_once(": ") else {
            return false;
        };
        if actor.trim().is_empty() {
            return false;
        }
        let kind = match text.trim() {
            "La Pointe affûtée est prête !" => AlertKind::PointeAffutee,
            "n'est plus sous l'emprise de 'Résistance Champêtre'" => {
                AlertKind::ResistanceChampetre
            }
            "n'est plus sous l'emprise de 'Balise affûtée'" => AlertKind::BaliseAffutee,
            "n'est plus sous l'emprise de 'Puissance draconique'" => AlertKind::PuissanceDraconique,
            _ => return false,
        };
        if !watched.contains(&kind) {
            return false;
        }
        if self.recent.iter().any(|(old_kind, old_actor, old_time)| {
            let distance = time.abs_diff(*old_time);
            *old_kind == kind
                && old_actor == actor
                && distance.min(MILLIS_PER_DAY - distance) <= 1000
        }) {
            return false;
        }
        self.recent.push_back((kind, actor.to_string(), time));
        if self.recent.len() > 256 {
            self.recent.pop_front();
        }
        self.next_id += 1;
        self.alerts.insert(
            0,
            Alert {
                id: self.next_id,
                kind,
                actor: actor.to_string(),
            },
        );
        self.alerts.truncate(50);
        true
    }
}

pub fn canonical_name(value: &str) -> String {
    value
        .chars()
        .filter_map(|character| {
            let lower = character.to_lowercase().next()?;
            let normalized = match lower {
                'à' | 'â' | 'ä' => 'a',
                'ç' => 'c',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'î' | 'ï' => 'i',
                'ô' | 'ö' => 'o',
                'ù' | 'û' | 'ü' => 'u',
                'ÿ' => 'y',
                other => other,
            };
            normalized.is_alphanumeric().then_some(normalized)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_alerts_follow_learned_characters_and_keep_newest_five() {
        let watched = [AlertKind::PointeAffutee].into_iter().collect();
        let mut p = Prompter::default();
        for second in 0..12 {
            let actor = if second % 2 == 0 {
                "Nim-Aster"
            } else {
                "Fae-Lin"
            };
            assert!(p.observe(&format!("12:00:{second:02},000 - [Information (combat)] {actor}: La Pointe affûtée est prête !"), &watched));
        }
        assert!(p.visible(&BTreeSet::new()).is_empty());
        let characters = ["NIM aster".to_string()].into_iter().collect();
        assert_eq!(
            p.visible(&characters)
                .iter()
                .map(|a| a.id)
                .collect::<Vec<_>>(),
            vec![11, 9, 7, 5, 3]
        );
    }

    #[test]
    fn caps_newest_filters_and_deduplicates_across_midnight() {
        let watched = [AlertKind::PointeAffutee].into_iter().collect();
        let mut p = Prompter::default();
        for second in (0..12).step_by(2) {
            assert!(p.observe(&format!("12:00:{second:02},000 - [Information (combat)] Test-Hero: La Pointe affûtée est prête !"), &watched));
        }
        assert_eq!(
            p.alerts().iter().map(|a| a.id).collect::<Vec<_>>(),
            vec![6, 5, 4, 3, 2, 1]
        );
        p.retain(&BTreeSet::new());
        assert!(p.alerts().is_empty());
        assert!(p.observe(
            "23:59:59,800 - [Information (combat)] Test-Hero: La Pointe affûtée est prête !",
            &watched
        ));
        assert!(!p.observe(
            "00:00:00,200 - [Information (combat)] Test-Hero: La Pointe affûtée est prête !",
            &watched
        ));
        assert!(!p.observe("00:00:01,000 - [Information (combat)] Test-Hero: n'est plus sous l'emprise de 'Balise affûtée'", &watched));
    }

    #[test]
    fn matches_only_combat_alerts_deduplicates_and_clears() {
        let watched = [
            AlertKind::PointeAffutee,
            AlertKind::ResistanceChampetre,
            AlertKind::BaliseAffutee,
            AlertKind::PuissanceDraconique,
        ]
        .into_iter()
        .collect();
        let mut p = Prompter::default();
        let first = " INFO 15:56:34,924 [AWT-EventQueue-0] (aOr:174) - [Information (combat)] Test-Hero: La Pointe affûtée est prête !";
        assert!(p.observe(first, &watched));
        assert!(!p.observe(
            "15:56:35,924 - [Information (combat)] Test-Hero: La Pointe affûtée est prête !",
            &watched
        ));
        assert!(p.observe(
            "15:56:35,925 - [Information (combat)] Test-Hero: La Pointe affûtée est prête !",
            &watched
        ));
        for effect in [
            "Résistance Champêtre",
            "Balise affûtée",
            "Puissance draconique",
        ] {
            assert!(p.observe(&format!("19:02:36,768 - [Information (combat)] Test-Hero: n'est plus sous l'emprise de '{effect}'"), &watched));
        }
        assert_eq!(p.alerts().len(), 5);
        for message in [
            "[Information (combat)] Test-Hero: Consomme Pointe affûtée",
            "[Information (combat)] Test-Hero: Résistance Champêtre (+10 Niv.)",
            "[Général] Test-Hero: [Information (combat)] Test-Hero: La Pointe affûtée est prête !",
        ] {
            assert!(!p.observe(&format!("19:02:37,000 - {message}"), &watched));
        }
        assert!(p.observe("CREATION DU COMBAT", &watched));
        assert!(p.alerts().is_empty());
        assert!(!p.observe("CREATION DU COMBAT", &watched));
    }
}
