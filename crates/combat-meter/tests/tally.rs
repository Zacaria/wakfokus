use std::collections::BTreeSet;
use wakfocus_combat_meter::tally::Tally;

#[test]
fn tracks_real_log_shapes_and_filters_quoted_chat() {
    let mut tally = Tally::default();
    assert!(!tally.observe(
        "01:44:15,000 - [Commerce] [Information (jeu)] Vous avez gagné 500 kamas.",
        100
    ));
    assert!(tally.observe("01:44:16,869 - [Information (combat)] Nim-Aster : +151\u{202f}828 points d'XP.  Prochain niveau dans : 153\u{202f}551\u{202f}871.", 101));
    assert!(tally.observe(
        "01:49:17,000 - [Information (jeu)] Vous avez gagné 5\u{202f}000 kamas.",
        402
    ));
    tally.observe(
        "01:49:17,100 - [Information (jeu)] Vous avez ramassé 6x Eclats .",
        402,
    );
    tally.observe("01:49:18,000 - [Information (combat)] Combat terminé, cliquez ici pour rouvrir l'écran de fin de combat. ", 403);
    tally.observe("01:49:19,000 - [Information (combat)] Combat terminé, cliquez ici pour rouvrir l'écran de fin de combat. ", 404);
    let characters: BTreeSet<_> = ["nim aster".into()].into_iter().collect();
    let view = tally.view(&characters, &["Éclats".into(), "Inconnu".into()], 404);
    assert_eq!(view.fights, 1);
    assert_eq!(view.kamas, 5000);
    assert_eq!(view.loot[0].amount, 6);
    assert_eq!(view.xp[0].amount, 151828);
    assert!(view.xp_per_hour.is_some());
    assert_eq!(view.hunts[0].ago, Some(0));
    assert_eq!(view.hunts[1].ago, None);
}

#[test]
fn midnight_and_out_of_order_lines_do_not_inflate_activity_or_duplicate_ends() {
    let mut tally = Tally::default();
    tally.observe(
        "23:59:59,000 - [Information (combat)] Combat terminé, cliquez ici.",
        100,
    );
    tally.observe(
        "00:00:00,000 - [Information (combat)] Combat terminé, cliquez ici.",
        101,
    );
    tally.observe(
        "23:59:59,500 - [Information (combat)] Combat terminé, cliquez ici.",
        102,
    );
    assert_eq!(tally.active_ms, 1000);
    assert_eq!(tally.fights, 1);
    assert_eq!(tally.log_ms, 0);
}

#[test]
fn stale_session_preserves_hunts_and_reset_and_storage() {
    let mut tally = Tally::default();
    tally.observe(
        "12:00:00,000 - [Information (jeu)] Vous avez ramassé 1x Éclat .",
        100,
    );
    tally.observe(
        "12:00:01,000 - [Information (combat)] Combat terminé, cliquez ici.",
        101,
    );
    let view = tally.view(&BTreeSet::new(), &["eclat".into()], 1902);
    assert_eq!(view.fights, 0);
    assert_eq!(view.hunts[0].ago, Some(0));
    tally.observe(
        "12:40:00,000 - [Information (jeu)] Vous avez gagné 1 kamas.",
        1902,
    );
    assert_eq!(tally.fights, 0);
    assert_eq!(tally.total_fights, 1);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    tally.save(&path).unwrap();
    assert_eq!(Tally::load(&path).unwrap().total_fights, 1);
    std::fs::write(&path, "{").unwrap();
    assert_eq!(Tally::load(&path).unwrap().total_fights, 0);
    assert_eq!(
        std::fs::read(path.with_extension("json.corrupt")).unwrap(),
        b"{"
    );
}
