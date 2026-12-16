use wakfocus_combat_meter::{CombatMeter, FaceReaction, FaceState};

const JOIN_A: &str = " INFO 01:31:00,000 [AWT-EventQueue-0] (fgq:1404) - [_FL_] fightId=7 Le-Caillot breed : 11 [101] isControlledByAI=false join the fight";
const JOIN_B: &str = " INFO 01:31:00,010 [AWT-EventQueue-0] (fgq:1404) - [_FL_] fightId=7 La-Mutuelle breed : 7 [102] isControlledByAI=false join the fight";
const JOIN_MOB: &str = " INFO 01:31:00,020 [AWT-EventQueue-0] (fgq:1404) - [_FL_] fightId=7 Shin Larve breed : 2734 [-5] isControlledByAI=true join the fight";

fn combat(at: &str, message: &str) -> String {
    format!(" INFO {at} [AWT-EventQueue-0] (aOr:174) - [Information (combat)] {message}")
}

fn meter(lines: &[String]) -> CombatMeter {
    let mut meter = CombatMeter::default();
    meter.process_line(" INFO 01:30:59,000 [AWT-EventQueue-0] (aVZ:47) - CREATION DU COMBAT");
    for line in [JOIN_A, JOIN_B, JOIN_MOB] {
        meter.process_line(line);
    }
    for line in lines {
        meter.process_line(line);
    }
    meter
}

fn face<'a>(meter: &'a CombatMeter, name: &str) -> &'a FaceState {
    meter
        .faces()
        .get(name)
        .unwrap_or_else(|| panic!("no face for {name}"))
}

#[test]
fn hit_taken_kill_and_ko_reach_the_right_faces() {
    let m = meter(&[
        combat("01:31:01,000", "Shin Larve lance le sort Morsure"),
        combat("01:31:01,200", "La-Mutuelle: -80 PV (Terre)"),
        combat("01:31:05,000", "Le-Caillot lance le sort Colère"),
        combat("01:31:05,200", "Shin Larve: -300 PV (Feu)"),
        combat("01:31:05,300", "Shin Larve est KO !"),
    ]);
    assert_eq!(face(&m, "La-Mutuelle").reaction, Some(FaceReaction::Hit));
    assert_eq!(face(&m, "Le-Caillot").reaction, Some(FaceReaction::Kill));
    assert!(
        !m.faces().contains_key("Shin Larve"),
        "monsters get no face"
    );

    let m = meter(&[
        combat("01:31:01,000", "Shin Larve lance le sort Morsure"),
        combat("01:31:01,200", "La-Mutuelle: -900 PV (Terre)"),
        combat("01:31:01,300", "La-Mutuelle est KO !"),
    ]);
    let mutuelle = face(&m, "La-Mutuelle");
    assert_eq!(mutuelle.reaction, Some(FaceReaction::Ko));
    assert!(mutuelle.knocked_out);
}

#[test]
fn a_weaker_reaction_waits_until_the_stronger_one_has_played() {
    let mut lines = vec![
        combat("01:31:01,000", "Shin Larve lance le sort Morsure"),
        combat("01:31:01,200", "La-Mutuelle: -900 PV (Terre)"),
        combat("01:31:01,300", "La-Mutuelle est KO !"),
        combat("01:31:02,000", "La-Mutuelle: -10 PV (Terre)"),
    ];
    let m = meter(&lines);
    assert_eq!(face(&m, "La-Mutuelle").reaction, Some(FaceReaction::Ko));
    let ko_seq = face(&m, "La-Mutuelle").reaction_seq;

    lines.push(combat("01:31:04,000", "La-Mutuelle: -10 PV (Terre)"));
    let m = meter(&lines);
    let mutuelle = face(&m, "La-Mutuelle");
    assert_eq!(mutuelle.reaction, Some(FaceReaction::Hit));
    assert!(mutuelle.reaction_seq > ko_seq);
    assert!(mutuelle.knocked_out, "KO stays until the player acts again");
}

#[test]
fn heals_and_berserk_set_and_clear_durable_states() {
    let m = meter(&[
        combat("01:31:01,000", "Shin Larve lance le sort Morsure"),
        combat("01:31:01,200", "Le-Caillot: -400 PV (Terre)"),
        combat("01:31:01,210", "Le-Caillot: Berserk (Niv. 1)"),
    ]);
    let caillot = face(&m, "Le-Caillot");
    assert_eq!(caillot.reaction, Some(FaceReaction::Berserk));
    assert!(caillot.berserk);

    let m = meter(&[
        combat("01:31:01,200", "Le-Caillot: Berserk (Niv. 1)"),
        combat("01:31:04,000", "La-Mutuelle lance le sort Mot réparateur"),
        combat("01:31:04,200", "Le-Caillot: +120 PV (Eau)"),
    ]);
    let caillot = face(&m, "Le-Caillot");
    assert_eq!(caillot.reaction, Some(FaceReaction::Healed));
    assert!(!caillot.berserk);
    assert_eq!(
        face(&m, "La-Mutuelle").reaction,
        Some(FaceReaction::HealGiven)
    );
}

#[test]
fn a_knocked_out_player_who_casts_again_is_back_up() {
    let m = meter(&[
        combat("01:31:01,300", "La-Mutuelle est KO !"),
        combat("01:31:09,000", "La-Mutuelle lance le sort Mot réparateur"),
    ]);
    assert!(!face(&m, "La-Mutuelle").knocked_out);
}

#[test]
fn faces_are_cleared_when_the_fight_ends() {
    let mut m = meter(&[combat("01:31:01,300", "La-Mutuelle est KO !")]);
    assert!(!m.faces().is_empty());
    m.process_line(&combat(
        "01:32:00,000",
        "Combat terminé, cliquez ici pour rouvrir l'écran de fin de combat.",
    ));
    assert!(m.faces().is_empty());
}

#[test]
fn a_replayed_real_fight_shows_kills_hits_ko_heals_and_berserk() {
    let log = include_str!("fixtures/replayed-fight.log");
    let mut meter = CombatMeter::default();
    let mut seen = std::collections::BTreeSet::new();
    let mut last_seq = std::collections::BTreeMap::new();
    for line in log.lines() {
        meter.process_line(line);
        for (name, face) in meter.faces() {
            if last_seq.insert(name.clone(), face.reaction_seq) != Some(face.reaction_seq) {
                seen.insert((face.reaction.unwrap(), name.clone()));
            }
        }
    }
    let has = |reaction, name: &str| seen.contains(&(reaction, name.to_string()));
    assert!(has(FaceReaction::Kill, "La-Sentinelle"));
    assert!(has(FaceReaction::Hit, "L'Aura"));
    assert!(has(FaceReaction::Ko, "L'Aura"));
    assert!(has(FaceReaction::Healed, "L'Ombre"));
    assert!(has(FaceReaction::Berserk, "L'Aura"));
    assert!(
        seen.iter().all(|(_, name)| !name.starts_with("Larve")),
        "monsters get no face"
    );
}
