use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use tempfile::{NamedTempFile, TempDir};
use wakfocus_combat_meter::{
    candidate_log_paths, freshest_related_log_file, is_related_log_path, CombatMeter,
    EncounterStatus, LogTailer, MetricKind,
};

fn replay_fixture(name: &str) -> CombatMeter {
    let content = fs::read_to_string(format!("tests/fixtures/{name}")).unwrap();
    let mut meter = CombatMeter::default();
    for line in content.lines() {
        meter.process_line(line);
    }
    meter
}

#[test]
fn gobgob_mastery_pairs_renamed_creature() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] fightId=1 Alpha breed : 8 [101] isControlledByAI=false",
        "INFO 12:00:00,000 - [Information (combat)] Alpha: Invoque un(e) créature du Gobgob",
        "INFO 12:00:01,000 - [Information (combat)] Compagnon: 200 Maîtrise Élémentaire",
        "[Information (combat)] Compagnon lance le sort Impact",
        "[Information (combat)] Cible: -50 PV (Air)",
    ] {
        meter.process_line(line);
    }
    assert_eq!(meter.snapshot().players[0].damage_dealt, 50);
}

#[test]
fn delayed_summon_effect_credits_its_owner_instead_of_last_caster() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] fightId=1 Alpha breed : 8 [101] isControlledByAI=false",
        "[_FL_] fightId=1 Beta breed : 7 [102] isControlledByAI=false",
        "[Information (combat)] Alpha: Invoque un(e) Balise de Destruction",
        "[Information (combat)] Beta lance le sort Attaque",
        "[Information (combat)] Cible: -50 PV (Feu) (Balise de Destruction)",
    ] {
        meter.process_line(line);
    }
    let players = meter.snapshot().players;
    assert_eq!(players[0].damage_dealt, 50);
    assert_eq!(players[1].damage_dealt, 0);
}

fn player<'a>(
    snapshot: &'a wakfocus_combat_meter::EncounterSnapshot,
    name: &str,
) -> &'a wakfocus_combat_meter::PlayerStats {
    snapshot.players.iter().find(|p| p.name == name).unwrap()
}

#[test]
fn bleed_tick_after_turn_change_credits_the_sram_not_the_next_caster() {
    let snapshot = replay_fixture("delayed-effect-turn.log").snapshot();
    // 45 + 1 during the Sram's turn, then 34 after the turn change and 34 after the Cra's cast.
    assert_eq!(player(&snapshot, "Ombre").damage_dealt, 45 + 1 + 34 + 34);
    // The plain -20 right after the turn change has no known source: nobody gets it.
    assert_eq!(player(&snapshot, "Sentinelle").damage_dealt, 109);
}

#[test]
fn hit_on_an_ally_is_received_but_not_dealt() {
    let snapshot = replay_fixture("ally-hit.log").snapshot();
    let rogue = player(&snapshot, "Roublarde");
    let cra = player(&snapshot, "Sentinelle");
    assert_eq!(rogue.damage_dealt, 612);
    assert_eq!(cra.damage_received, 855);
    assert_eq!(cra.damage_dealt, 0);
    assert_eq!(rogue.damage_received, 301);
    assert_eq!(cra.eliminations, 0);
}

#[test]
fn class_effect_without_seen_cast_goes_to_the_only_player_of_that_class() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] fightId=1 Ombre breed : 4 [101] isControlledByAI=false",
        "[_FL_] fightId=1 Sentinelle breed : 9 [102] isControlledByAI=false",
        "[Information (combat)] Sentinelle lance le sort Flèche perçante",
        "[Information (combat)] Larve: -34 PV (Eau) (Hémorragie)",
    ] {
        meter.process_line(line);
    }
    let snapshot = meter.snapshot();
    assert_eq!(player(&snapshot, "Ombre").damage_dealt, 34);
    assert_eq!(player(&snapshot, "Sentinelle").damage_dealt, 0);
}

#[test]
fn effect_with_two_possible_casters_is_credited_to_nobody() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] fightId=1 Ombre breed : 4 [101] isControlledByAI=false",
        "[_FL_] fightId=1 Lame breed : 4 [102] isControlledByAI=false",
        "[Information (combat)] Ombre lance le sort Premier Sang",
        "[Information (combat)] Lame lance le sort Premier Sang (Critiques)",
        "[Information (combat)] Larve: -34 PV (Eau) (Hémorragie)",
    ] {
        meter.process_line(line);
    }
    let snapshot = meter.snapshot();
    assert_eq!(player(&snapshot, "Ombre").damage_dealt, 0);
    assert_eq!(player(&snapshot, "Lame").damage_dealt, 0);
}

#[test]
fn gobgob_is_paired_with_next_ai_fighter() {
    assert_eq!(
        replay_fixture("gobgob-combat.log").snapshot().players[0].damage_dealt,
        50
    );
}

#[test]
fn summon_damage_heal_and_armor_credit_the_owner() {
    let snapshot = replay_fixture("summon-combat.log").snapshot();
    let alpha = snapshot.players.iter().find(|p| p.name == "Alpha").unwrap();
    let beta = snapshot.players.iter().find(|p| p.name == "Beta").unwrap();
    assert_eq!(
        (alpha.damage_dealt, alpha.healing, alpha.shields),
        (120, 35, 40)
    );
    assert_eq!((beta.healing, beta.shields), (0, 0));
}

#[test]
fn regeneration_potion_is_not_healing() {
    let meter = replay_fixture("regeneration-potion.log");
    assert_eq!(meter.snapshot().players[0].healing, 20);
}

#[test]
fn negative_heal_is_life_lost() {
    let snapshot = replay_fixture("negative-heal.log").snapshot();
    let alpha = snapshot.players.iter().find(|p| p.name == "Alpha").unwrap();
    let beta = snapshot.players.iter().find(|p| p.name == "Beta").unwrap();
    assert_eq!(alpha.damage_dealt, 1234);
    assert_eq!(beta.damage_received, 0);
    assert_eq!(alpha.healing, 0);
}

#[test]
fn aggregates_direct_metrics_and_encounter_lifecycle() {
    let meter = replay_fixture("direct-combat.log");
    let snapshot = meter.snapshot();

    assert_eq!(snapshot.status, EncounterStatus::Ended);
    assert!(!snapshot.partial);
    assert_eq!(snapshot.players.len(), 2);

    let nim = snapshot
        .players
        .iter()
        .find(|player| player.name == "Nim-Aster")
        .unwrap();
    assert_eq!(nim.breed, Some(8));
    assert_eq!(nim.damage_dealt, 120);
    assert_eq!(nim.damage_received, 70);

    let fae = snapshot
        .players
        .iter()
        .find(|player| player.name == "Fae-Lin")
        .unwrap();
    assert_eq!(fae.damage_dealt, 70);
    assert_eq!(fae.damage_received, 120);
    assert_eq!(fae.healing, 35);
    assert_eq!(fae.shields, 40);
}

#[test]
fn self_inflicted_damage_is_excluded_from_combat_totals() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 11 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Démence",
        "[Information (combat)] Nim-Aster: -920 PV (Neutre) (Veines de Wakfu)",
    ] {
        meter.process_line(line);
    }

    let player = &meter.snapshot().players[0];
    assert_eq!(player.damage_dealt, 0);
    assert_eq!(player.damage_received, 0);
}

#[test]
fn mirrored_multi_client_log_lines_are_counted_once() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 01:04:52,680 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 01:04:52,719 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1648096503 Tank-Aster breed : 11 [4656955] isControlledByAI=false obstacleId : -1 join the fight at {Point3 : (-111, -58, -6)}",
        " INFO 01:04:52,917 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 01:04:52,939 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1648096503 Tank-Aster breed : 11 [4656955] isControlledByAI=false obstacleId : -1 join the fight at {Point3 : (-111, -58, -6)}",
        " INFO 01:04:52,993 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1648096503 Blast-Aster breed : 13 [11403382] isControlledByAI=false obstacleId : -1 join the fight at {Point3 : (-111, -62, -6)}",
        " INFO 01:06:10,281 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Blast-Aster lance le sort Tromblon",
        " INFO 01:06:10,314 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Blast-Aster lance le sort Tromblon",
        " INFO 01:06:11,418 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Stone-Dummy: -3 594 PV (Terre)",
        " INFO 01:06:11,567 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Stone-Dummy: -3 594 PV (Terre)",
    ] {
        meter.process_line(line);
    }

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.players.len(), 2);
    let attacker = snapshot
        .players
        .iter()
        .find(|player| player.name == "Blast-Aster")
        .unwrap();
    assert_eq!(attacker.damage_dealt, 3_594);
}

#[test]
fn distinct_repeated_damage_outside_the_mirror_window_is_preserved() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,010 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:01,000 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Double impact",
        " INFO 12:00:01,500 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,801 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 200);
}

#[test]
fn rapid_equal_hits_are_preserved_without_multi_client_evidence() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,010 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:01,000 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Double impact",
        " INFO 12:00:01,500 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,700 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 200);
}

#[test]
fn rapid_equal_hits_are_counted_once_per_mirrored_client_set() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,100 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,200 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:01,000 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Double impact",
        " INFO 12:00:01,030 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Double impact",
        " INFO 12:00:01,500 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,650 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,750 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,900 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 200);
}

#[test]
fn three_mirrored_clients_preserve_two_rapid_equal_hits() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,400 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,800 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,900 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:01,000 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Double impact",
        " INFO 12:00:01,010 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Double impact",
        " INFO 12:00:01,020 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Double impact",
        " INFO 12:00:01,500 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,510 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,520 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,700 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,710 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,720 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 200);
}

#[test]
fn repeated_roster_entries_also_establish_mirrored_client_count() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,100 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:00,400 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:01,000 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Impact",
        " INFO 12:00:01,030 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Impact",
        " INFO 12:00:01,500 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,550 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 100);
}

#[test]
fn observed_players_are_reported_only_when_join_records_are_processed() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    meter.process_line("[_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false");

    let observed = meter.take_observed_players();
    assert_eq!(observed.len(), 1);
    assert_eq!(observed[0].name, "Nim-Aster");
    assert!(meter.take_observed_players().is_empty());

    meter.process_line("[Information (combat)] Nim-Aster lance Test (1)");
    meter.process_line("[Information (combat)] Training-Poutch : -100 PdV (PV: 900(1000))");
    assert!(meter.take_observed_players().is_empty());
}

#[test]
fn mirrored_lines_with_slightly_out_of_order_timestamps_are_counted_once() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,005 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,010 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:01,000 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Impact",
        " INFO 12:00:01,500 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:01,450 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 100);
}

#[test]
fn deduplication_cache_does_not_leak_across_completed_encounters() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,010 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 First-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:01,000 [AWT-EventQueue-0] (aWF:91) - [FIGHT] End fight with id 1",
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,010 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=2 Second-Aster breed : 7 [102] isControlledByAI=false",
    ] {
        meter.process_line(line);
    }

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.status, EncounterStatus::Active);
    assert_eq!(snapshot.players.len(), 1);
    assert_eq!(snapshot.players[0].name, "Second-Aster");
}

#[test]
fn new_encounter_without_an_end_marker_resets_mirror_detection() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 12:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,100 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:00,200 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 First-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 12:00:05,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 12:00:05,100 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=2 Second-Aster breed : 7 [102] isControlledByAI=false",
        " INFO 12:00:06,000 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Second-Aster lance le sort Double impact",
        " INFO 12:00:06,500 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 12:00:06,700 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.players.len(), 1);
    assert_eq!(snapshot.players[0].name, "Second-Aster");
    assert_eq!(snapshot.players[0].damage_dealt, 200);
}

#[test]
fn timestamps_near_opposite_day_boundaries_are_not_treated_as_neighbours() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 00:00:00,000 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 00:00:00,010 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 00:00:00,020 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Long combat",
        " INFO 00:00:00,100 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 23:59:59,900 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 200);
}

#[test]
fn mirrored_lines_across_midnight_are_counted_once() {
    let mut meter = CombatMeter::default();
    for line in [
        " INFO 23:59:59,700 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 23:59:59,705 [AWT-EventQueue-0] (aXI:47) - CREATION DU COMBAT",
        " INFO 23:59:59,710 [AWT-EventQueue-0] (faw:1405) - [_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        " INFO 23:59:59,720 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Nim-Aster lance le sort Minuit",
        " INFO 23:59:59,900 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
        " INFO 00:00:00,100 [AWT-EventQueue-0] (aPV:174) - [Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 100);
}

#[test]
fn timestamp_free_fixture_lines_are_not_heuristically_deduplicated() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Double impact",
        "[Information (combat)] Cible: -100 PV (Air)",
        "[Information (combat)] Cible: -100 PV (Air)",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].damage_dealt, 200);
}

#[test]
fn complete_encounter_is_finalized_once_with_explicit_player_ko() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster est KO !",
        "[FIGHT] End fight with id 1",
    ] {
        meter.process_line(line);
    }

    let completed = meter.take_completed_encounter().unwrap();
    assert_eq!(completed.players.len(), 1);
    assert_eq!(completed.players[0].suffered_kos, 1);
    assert!(meter.take_completed_encounter().is_none());

    for repeated_end in ["Combat terminé", "NetInFight Removed"] {
        meter.process_line(repeated_end);
        assert!(meter.take_completed_encounter().is_none());
    }
}

#[test]
fn explicitly_ended_partial_encounter_is_finalized_for_detail_history() {
    let mut meter = CombatMeter::default();
    for line in [
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Impact",
        "[Information (combat)] Bouftou: -120 PV (Air)",
        "[FIGHT] End fight with id 1",
    ] {
        meter.process_line(line);
    }

    let completed = meter.take_completed_encounter().unwrap();
    assert_eq!(completed.status, EncounterStatus::Ended);
    assert!(completed.partial);
    assert_eq!(completed.players[0].damage_dealt, 120);
    assert!(meter.take_completed_encounter().is_none());
}

#[test]
fn encounter_generation_increments_for_back_to_back_creation_markers() {
    let mut meter = CombatMeter::default();

    meter.process_line("[FIGHT] CREATION DU COMBAT");
    let first_generation = meter.encounter_generation();
    meter.process_line("[FIGHT] CREATION DU COMBAT");

    assert!(first_generation > 0);
    assert_eq!(meter.encounter_generation(), first_generation + 1);
}

#[test]
fn encounter_generation_increments_when_a_partial_fight_is_recovered() {
    let mut meter = CombatMeter::default();

    meter.process_line(
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
    );

    assert_eq!(meter.encounter_generation(), 1);
    assert_eq!(meter.snapshot().status, EncounterStatus::Partial);
}

#[test]
fn pausing_a_recovered_partial_encounter_prevents_durable_finalization() {
    let mut meter = CombatMeter::default();
    meter.process_line(
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
    );

    meter.set_paused(true);
    meter.process_line("[FIGHT] End fight with id 1");
    meter.set_paused(false);

    assert_eq!(meter.snapshot().status, EncounterStatus::Ended);
    assert!(meter.take_completed_encounter().is_none());
}

#[test]
fn attributes_an_elimination_to_the_known_source_of_the_finishing_damage() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Uppercut",
        "[Information (combat)] Bouftou: -120 PV (Air)",
        "[Information (combat)] Bouftou est KO !",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].eliminations, 1);
}

#[test]
fn attributes_an_elimination_from_the_live_out_of_combat_marker() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Uppercut",
        "[Information (combat)] Bouftou: -120 PV (Air)",
        "[Information (combat)] Bouftou est hors-combat !",
    ] {
        meter.process_line(line);
    }

    let player = &meter.snapshot().players[0];
    assert_eq!(player.eliminations, 1);
    assert_eq!(player.suffered_kos, 0);
}

#[test]
fn leaves_an_elimination_unattributed_without_matching_recent_damage() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Uppercut",
        "[Information (combat)] Bouftou: -120 PV (Air)",
        "[Information (combat)] Tofu est KO !",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].eliminations, 0);
}

#[test]
fn attributes_multiple_targets_finished_by_the_same_spell() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Tempête",
        "[Information (combat)] Bouftou: -120 PV (Air)",
        "[Information (combat)] Tofu: -80 PV (Air)",
        "[Information (combat)] Bouftou est KO !",
        "[Information (combat)] Tofu est KO !",
    ] {
        meter.process_line(line);
    }

    assert_eq!(meter.snapshot().players[0].eliminations, 2);
}

#[test]
fn ko_like_text_without_the_explicit_marker_is_ignored() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster est KO temporairement",
        "[FIGHT] End fight with id 1",
    ] {
        meter.process_line(line);
    }

    let completed = meter.take_completed_encounter().unwrap();
    assert_eq!(completed.players[0].suffered_kos, 0);
}

#[test]
fn manual_reset_discards_an_in_progress_encounter_without_finalizing_history() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    meter.process_line(
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
    );
    meter.process_line("[Information (combat)] Nim-Aster est KO !");

    meter.reset();

    assert_eq!(meter.snapshot().status, EncounterStatus::Waiting);
    assert!(meter.snapshot().players.is_empty());
    assert!(meter.take_completed_encounter().is_none());
}

#[test]
fn preserves_partial_encounter_data_and_ignores_malformed_lines() {
    let mut meter = replay_fixture("partial-combat.log");
    meter.process_line("[Information (combat)] Rook: -not-a-number PV");
    meter.process_line("java.lang.IllegalStateException: ignored stack trace");

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.status, EncounterStatus::Partial);
    assert!(snapshot.partial);
    assert_eq!(snapshot.players.len(), 1);
    assert_eq!(snapshot.players[0].damage_dealt, 25);
}

#[test]
fn ended_encounter_does_not_leak_into_late_partial_data() {
    let mut meter = replay_fixture("direct-combat.log");
    assert_eq!(meter.snapshot().players.len(), 2);

    meter.process_line("[Information (combat)] Unknown lance le sort Reprise");

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.status, EncounterStatus::Partial);
    assert!(snapshot.players.is_empty());
}

#[test]
fn pause_blocks_mutation_until_resumed() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    meter.set_paused(true);
    meter.process_line(
        "[_FL_] join the fight at fightId=1 Fae-Lin breed : 7 [102] isControlledByAI=false",
    );
    assert_eq!(meter.snapshot().status, EncounterStatus::Paused);
    assert!(meter.snapshot().players.is_empty());

    meter.set_paused(false);
    meter.process_line(
        "[_FL_] join the fight at fightId=1 Fae-Lin breed : 7 [102] isControlledByAI=false",
    );
    assert_eq!(meter.snapshot().status, EncounterStatus::Active);
    assert_eq!(meter.snapshot().players.len(), 1);
}

#[test]
fn pausing_an_active_encounter_prevents_durable_finalization() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    meter.process_line(
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
    );
    meter.set_paused(true);
    meter.process_line("[Information (combat)] Nim-Aster lance le sort Bond");
    meter.set_paused(false);
    meter.process_line("[FIGHT] End fight");

    assert!(meter.take_completed_encounter().is_none());

    let mut paused_before_start = CombatMeter::default();
    paused_before_start.set_paused(true);
    paused_before_start.process_line("CREATION DU COMBAT");
    paused_before_start.process_line("[FIGHT] End fight");
    paused_before_start.set_paused(false);
    assert!(paused_before_start.take_completed_encounter().is_none());
}

#[test]
fn invalidating_an_ended_encounter_marks_it_partial_and_discards_finalization() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    meter.process_line("[FIGHT] End fight");
    meter.discard_completed_encounters();
    meter.mark_partial();

    assert_eq!(meter.snapshot().status, EncounterStatus::Ended);
    assert!(meter.snapshot().partial);
    assert!(meter.take_completed_encounter().is_none());
}

#[test]
fn completed_encounter_remains_finalizable_when_a_later_stream_gap_is_marked_partial() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    meter.process_line("[FIGHT] End fight");

    meter.mark_partial();

    let completed = meter.take_completed_encounter().unwrap();
    assert_eq!(completed.status, EncounterStatus::Ended);
    assert!(!completed.partial);
    assert!(meter.snapshot().partial);
}

#[test]
fn pause_still_tracks_encounter_boundaries() {
    let mut meter = replay_fixture("direct-combat.log");
    assert_eq!(meter.snapshot().players.len(), 2);

    meter.set_paused(true);
    meter.process_line("CREATION DU COMBAT");
    meter.set_paused(false);

    let snapshot = meter.snapshot();
    assert_eq!(snapshot.status, EncounterStatus::Active);
    assert!(snapshot.players.is_empty());
}

#[test]
fn player_metric_values_are_explicit() {
    let meter = replay_fixture("direct-combat.log");
    let fae = meter
        .snapshot()
        .players
        .into_iter()
        .find(|player| player.name == "Fae-Lin")
        .unwrap();
    assert_eq!(fae.metric(MetricKind::Dealt), 70);
    assert_eq!(fae.metric(MetricKind::Received), 120);
    assert_eq!(fae.metric(MetricKind::Healing), 35);
    assert_eq!(fae.metric(MetricKind::Shields), 40);
}

#[test]
fn parses_grouped_combat_amounts() {
    let mut meter = CombatMeter::default();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[_FL_] join the fight at fightId=1 Fae-Lin breed : 7 [102] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Colère",
        "[Information (combat)] Bouftou: -1 069 PV (Feu)",
        "[Information (combat)] Fae-Lin: +2\u{202f}345 PV",
        "[Information (combat)] Fae-Lin: 3 210 Armure",
    ] {
        meter.process_line(line);
    }

    let snapshot = meter.snapshot();
    let nim = snapshot
        .players
        .iter()
        .find(|player| player.name == "Nim-Aster")
        .unwrap();
    let fae = snapshot
        .players
        .iter()
        .find(|player| player.name == "Fae-Lin")
        .unwrap();
    assert_eq!(nim.damage_dealt, 1_069);
    assert_eq!(nim.healing, 2_345);
    assert_eq!(nim.shields, 3_210);
    assert_eq!(fae.damage_received, 0);
}

#[test]
fn caps_player_rosters_from_untrusted_log_input() {
    let mut meter = CombatMeter::default();
    meter.process_line("CREATION DU COMBAT");
    for player_id in 0..100 {
        meter.process_line(&format!(
            "[_FL_] join the fight at fightId=1 Player-{player_id} breed : 8 [{player_id}] isControlledByAI=false"
        ));
    }

    assert_eq!(meter.snapshot().players.len(), 64);
}

#[test]
fn tailer_reads_appends_once_and_recovers_from_truncation() {
    let mut file = NamedTempFile::new().unwrap();
    writeln!(file, "first").unwrap();
    file.flush().unwrap();

    let mut tailer = LogTailer::from_start(file.path()).unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["first"]);
    assert!(tailer.read_available().unwrap().is_empty());

    writeln!(file, "second").unwrap();
    file.flush().unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["second"]);

    fs::write(file.path(), "replacement\n").unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["replacement"]);
}

#[test]
fn tailer_discards_an_unbounded_partial_line() {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(&vec![b'x'; 70 * 1024]).unwrap();
    file.flush().unwrap();

    let mut tailer = LogTailer::from_start(file.path()).unwrap();
    assert!(tailer.read_available().unwrap().is_empty());

    writeln!(file, "suffix that must also be discarded").unwrap();
    writeln!(file, "valid line").unwrap();
    file.flush().unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["valid line"]);
}

#[test]
fn bounded_read_drains_a_coalesced_append_larger_than_one_chunk() {
    let mut file = NamedTempFile::new().unwrap();
    file.flush().unwrap();
    let mut tailer = LogTailer::tail_new(file.path()).unwrap();

    file.write_all(&vec![b'x'; 4 * 1024 * 1024 + 32]).unwrap();
    writeln!(file).unwrap();
    writeln!(file, "final complete line").unwrap();
    file.flush().unwrap();

    let batch = tailer.read_bounded_available().unwrap();
    assert!(!batch.dropped_data);
    assert_eq!(batch.lines, vec!["final complete line"]);
}

#[test]
fn tailer_detects_file_replacement_rotation() {
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("wakfu.log");
    fs::write(&path, "first\n").unwrap();
    let mut tailer = LogTailer::from_start(&path).unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["first"]);

    fs::rename(&path, directory.path().join("wakfu.log.1")).unwrap();
    fs::write(&path, "replacement\n").unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["replacement"]);
}

#[test]
fn tail_new_ignores_existing_history() {
    let mut file = NamedTempFile::new().unwrap();
    writeln!(file, "history").unwrap();
    file.flush().unwrap();

    let mut tailer = LogTailer::tail_new(file.path()).unwrap();
    assert!(tailer.read_available().unwrap().is_empty());

    writeln!(file, "new line").unwrap();
    file.flush().unwrap();
    assert_eq!(tailer.read_available().unwrap(), vec!["new line"]);
}

#[test]
fn tail_current_encounter_recovers_only_the_unfinished_fight() {
    let mut file = NamedTempFile::new().unwrap();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] fightId=1 Old-Aster breed : 8 [100] isControlledByAI=false",
        "[FIGHT] End fight with id 1",
        "unrelated line",
        "CREATION DU COMBAT",
        "[_FL_] fightId=2 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Impact",
        "[Information (combat)] Ennemi: -70 PV (Air)",
    ] {
        writeln!(file, "{line}").unwrap();
    }
    file.flush().unwrap();

    let (mut tailer, recovered) = LogTailer::tail_current_encounter(file.path()).unwrap();
    assert_eq!(
        recovered,
        vec![
            "CREATION DU COMBAT",
            "[_FL_] fightId=2 Nim-Aster breed : 8 [101] isControlledByAI=false",
            "[Information (combat)] Nim-Aster lance le sort Impact",
            "[Information (combat)] Ennemi: -70 PV (Air)",
        ]
    );
    assert!(tailer.read_available().unwrap().is_empty());

    writeln!(file, "[Information (combat)] Ennemi: -30 PV (Air)").unwrap();
    file.flush().unwrap();
    assert_eq!(
        tailer.read_available().unwrap(),
        vec!["[Information (combat)] Ennemi: -30 PV (Air)"]
    );
}

#[test]
fn tail_current_encounter_does_not_replay_a_completed_fight() {
    let mut file = NamedTempFile::new().unwrap();
    writeln!(file, "CREATION DU COMBAT").unwrap();
    writeln!(file, "[FIGHT] End fight with id 1").unwrap();
    file.flush().unwrap();

    let (_tailer, recovered) = LogTailer::tail_current_encounter(file.path()).unwrap();
    assert!(recovered.is_empty());
}

#[test]
fn tail_current_encounter_recovers_a_partial_fight_without_a_creation_marker() {
    let mut file = NamedTempFile::new().unwrap();
    for line in [
        "CREATION DU COMBAT",
        "[_FL_] fightId=1 Old-Aster breed : 8 [100] isControlledByAI=false",
        "[FIGHT] End fight with id 1",
        "[_FL_] fightId=2 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Impact",
        "[Information (combat)] Ennemi: -70 PV (Air)",
    ] {
        writeln!(file, "{line}").unwrap();
    }
    file.flush().unwrap();

    let (_tailer, recovered) = LogTailer::tail_current_encounter(file.path()).unwrap();
    assert_eq!(
        recovered,
        vec![
            "[_FL_] fightId=2 Nim-Aster breed : 8 [101] isControlledByAI=false",
            "[Information (combat)] Nim-Aster lance le sort Impact",
            "[Information (combat)] Ennemi: -70 PV (Air)",
        ]
    );

    let mut meter = CombatMeter::default();
    for line in recovered {
        meter.process_line(&line);
    }
    assert_eq!(meter.snapshot().status, EncounterStatus::Partial);
    assert_eq!(meter.snapshot().players[0].damage_dealt, 70);
}

#[test]
fn leaving_the_world_discards_an_unfinished_partial_fight() {
    let mut file = NamedTempFile::new().unwrap();
    for line in [
        "[_FL_] fightId=2 Nim-Aster breed : 8 [101] isControlledByAI=false",
        "[Information (combat)] Nim-Aster lance le sort Impact",
        "[Information (combat)] Ennemi: -70 PV (Air)",
        "INFO 14:53:52,888 [AWT-EventQueue-0] (chP:397) - on quitte le monde 527",
    ] {
        writeln!(file, "{line}").unwrap();
    }
    file.flush().unwrap();

    let (_tailer, recovered) = LogTailer::tail_current_encounter(file.path()).unwrap();
    assert!(recovered.is_empty());

    let mut meter = CombatMeter::default();
    meter.process_line("[_FL_] fightId=2 Nim-Aster breed : 8 [101] isControlledByAI=false");
    meter.process_line("[Information (combat)] Nim-Aster lance le sort Impact");
    meter.process_line("[Information (combat)] Ennemi: -70 PV (Air)");
    meter.process_line("INFO 14:53:52,888 [AWT-EventQueue-0] (chP:397) - on quitte le monde 527");
    assert_eq!(meter.snapshot().status, EncounterStatus::Ended);
    assert!(meter.take_completed_encounter().is_none());
}

#[test]
fn numbered_wakfu_logs_are_related_and_the_freshest_is_selected() {
    let directory = TempDir::new().unwrap();
    let primary = directory.path().join("wakfu.log");
    let numbered = directory.path().join("wakfu.log.1");
    let unrelated = directory.path().join("wakfu_chat.log");
    fs::write(&primary, "old\n").unwrap();
    std::thread::sleep(Duration::from_millis(20));
    fs::write(&numbered, "current\n").unwrap();
    fs::write(&unrelated, "chat\n").unwrap();

    assert!(is_related_log_path(&primary, &numbered));
    assert!(is_related_log_path(&numbered, &primary));
    assert!(!is_related_log_path(&primary, &unrelated));
    assert!(!is_related_log_path(
        &directory.path().join("wakfu.log."),
        &primary,
    ));
    assert_eq!(freshest_related_log_file(&primary), Some(numbered));
}

#[test]
fn macos_log_candidates_include_the_live_zaap_location() {
    let candidates = candidate_log_paths(Some(Path::new("/Users/example")), None);
    assert!(candidates.contains(
        &Path::new("/Users/example/Library/Logs/zaap/wakfu/logs/wakfu.log").to_path_buf()
    ));
}
