use wakfocus_combat_meter::turns::{is_network_line, TurnTracker};

fn join(fight: i64, id: i64, name: &str, ai: bool) -> String {
    format!("INFO 01:31:17,287 [_FL_] fightId={fight} {name} breed : 7 [{id}] isControlledByAI={ai} obstacleId : 2")
}
fn turn(time: &str, fight: i64, id: i64, duration: i64) -> String {
    format!("DEBUG {time} (io.netty.channel.DefaultChannelPipeline:1131) - Discarded inbound message Foo@abcdef{{a={id}, b={duration}, c=4, d=-1, e={fight}, z=Bar@123abc}} that reached at the tail")
}

#[test]
fn fight_lifecycle_ignores_old_end_and_learning_history() {
    let mut t = TurnTracker::default();
    t.learn(&join(9000, -1002, "Fae-Lin", false));
    t.learn(&join(9001, -1001, "Nim-Aster", false));
    assert!(!t.in_fight());
    t.observe("CREATION DU COMBAT");
    assert!(t.in_fight());
    t.observe(&join(9001, -1001, "Nim-Aster", false));
    t.observe("[FIGHT] End fight with id 9000");
    assert!(t.in_fight());
    t.observe("[FIGHT] End fight with id 9001");
    assert!(!t.in_fight());
}

#[test]
fn recovery_and_turns_restore_fight_state_without_emitting_history() {
    let mut t = TurnTracker::default();
    assert!(!t.in_fight());
    t.resume(&["unrelated".to_string()]);
    assert!(!t.in_fight());
    t.resume(&[
        join(9001, -1001, "Nim-Aster", false),
        turn("01:31:21,000", 9001, -1001, 1000),
    ]);
    assert!(t.in_fight());
    t.observe("[FIGHT] End fight with id 9001");
    assert!(!t.in_fight());
    assert!(t
        .observe(&turn("01:31:21,000", 9001, -1001, 1000))
        .is_some());
    assert!(t.in_fight());
}

#[test]
fn tracks_player_ai_and_filters_unknown_and_deaths() {
    let mut t = TurnTracker::default();
    t.learn(&join(9001, -1001, "Nim-Aster", false));
    t.learn(&join(9001, 2001, "Fae-Lin", true));
    assert!(t.observe(&turn("01:31:20,000", 9001, -1001, 0)).is_none());
    assert!(t.observe(&turn("01:31:20,000", 9001, -1001, 2)).is_none());
    assert!(t
        .observe(&turn("01:31:20,000", 9002, -1001, 1000))
        .is_none());
    assert!(t.observe(&turn("01:31:20,000", 9001, -999, 1000)).is_none());
    let line = turn("01:31:21,000", 9001, -1001, 66500);
    assert!(is_network_line(&line));
    let start = t.observe(&line).unwrap();
    assert_eq!(
        (
            start.fight_id,
            start.fighter_id,
            start.name.as_str(),
            start.controlled_by_ai
        ),
        (9001, -1001, "Nim-Aster", false)
    );
    assert!(
        t.observe(&turn("01:31:22,000", 9001, 2001, 5000))
            .unwrap()
            .controlled_by_ai
    );
}

#[test]
fn dedupes_interleaved_twins_midnight_and_allows_next_round() {
    let mut t = TurnTracker::default();
    t.learn(&join(9001, -1001, "Nim-Aster", false));
    t.learn(&join(9001, -1002, "Fae-Lin", false));
    assert!(t
        .observe(&turn("23:59:59,800", 9001, -1001, 1000))
        .is_some());
    assert!(t
        .observe(&turn("23:59:59,900", 9001, -1002, 1000))
        .is_some());
    assert!(t
        .observe(&turn("00:00:00,100", 9001, -1001, 1000))
        .is_none());
    assert!(t
        .observe(&turn("00:00:00,200", 9001, -1002, 1000))
        .is_none());
    assert!(t
        .observe(&turn("00:00:00,250", 9001, -1001, 1000))
        .is_none());
    assert!(t
        .observe(&turn("00:00:00,300", 9001, -1001, 1000))
        .is_none());
    assert!(t
        .observe(&turn("00:00:05,000", 9001, -1001, 1000))
        .is_some());
}

#[test]
fn retains_four_fights_and_rejects_invalid_shapes() {
    let mut t = TurnTracker::default();
    for fight in 9001..=9005 {
        t.learn(&join(fight, -1001, "Nim-Aster", false));
    }
    assert!(t
        .observe(&turn("01:31:21,000", 9001, -1001, 1000))
        .is_none());
    assert!(t
        .observe(&turn("01:31:21,000", 9002, -1001, 1000))
        .is_some());
    let invalid = turn("01:31:22,000", 9003, -1001, 1000).replace(", z=Bar", ", extra=9, z=Bar");
    assert!(t.observe(&invalid).is_none());
    let other_names = turn("01:31:22,000", 9003, -1001, 1000)
        .replace("Foo@", "OtherClass@")
        .replace("a=", "different=");
    assert!(t.observe(&other_names).is_some());
}
