use std::fs::{self, OpenOptions};
use std::io::Write;
use wakfocus_combat_meter::{turns::TurnTracker, LogFollower};

fn join(name: &str, id: i64) -> String {
    format!("INFO 01:31:17,287 fightId=9001 {name} breed : 7 [{id}] isControlledByAI=false")
}
fn turn(time: &str) -> String {
    format!("DEBUG {time} (io.netty.channel.DefaultChannelPipeline:1131) - Discarded inbound message Foo@abcdef{{a=-1001, b=5000, c=4, d=-1, e=9001, z=Bar@123abc}} that reached at the tail")
}

fn append(path: &std::path::Path, value: &str) {
    write!(
        OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .unwrap(),
        "{value}"
    )
    .unwrap();
}

#[test]
fn opens_at_end_and_follows_appends() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wakfu.log");
    fs::write(&path, "old\n").unwrap();
    let (mut follower, _) = LogFollower::open(&path).unwrap();
    assert!(follower.read().unwrap().lines.is_empty());
    append(&path, "new\n");
    assert_eq!(follower.read().unwrap().lines, ["new"]);
    assert!(follower.read().unwrap().lines.is_empty());
}

#[test]
fn rotations_keep_unread_and_continuing_writers_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("wakfu.log");
    let p1 = dir.path().join("wakfu.log.1");
    let p2 = dir.path().join("wakfu.log.2");
    fs::write(&p, "old\n").unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    append(&p, "INFO 12:00:01,000 old tail\n");
    fs::rename(&p, &p1).unwrap();
    append(&p1, "INFO 12:00:03,000 client B\ncontinuation\n");
    fs::write(&p, "INFO 12:00:02,000 client A\n").unwrap();
    assert_eq!(
        f.read().unwrap().lines,
        [
            "INFO 12:00:01,000 old tail",
            "INFO 12:00:02,000 client A",
            "INFO 12:00:03,000 client B",
            "continuation"
        ]
    );
    fs::rename(&p1, &p2).unwrap();
    fs::rename(&p, &p1).unwrap();
    append(&p2, "INFO 12:00:04,000 B again\n");
    append(&p1, "INFO 12:00:05,000 A again\n");
    fs::write(&p, "INFO 12:00:06,000 newest\n").unwrap();
    assert_eq!(
        f.read().unwrap().lines,
        [
            "INFO 12:00:04,000 B again",
            "INFO 12:00:05,000 A again",
            "INFO 12:00:06,000 newest"
        ]
    );
    assert!(f.read().unwrap().lines.is_empty());
}

#[cfg(windows)]
#[test]
fn distinct_rotated_files_with_equal_creation_times_keep_separate_offsets() {
    use std::fs::{File, FileTimes};
    use std::os::windows::fs::FileTimesExt;
    use std::time::{Duration, UNIX_EPOCH};

    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    let rotated = d.path().join("wakfu.log.1");
    let times = FileTimes::new().set_created(UNIX_EPOCH + Duration::from_secs(1_600_000_000));
    fs::write(&p, "old\n").unwrap();
    File::options()
        .write(true)
        .open(&p)
        .unwrap()
        .set_times(times)
        .unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    append(&p, "tail\n");
    fs::rename(&p, &rotated).unwrap();
    fs::write(&p, "fresh\n").unwrap();
    File::options()
        .write(true)
        .open(&p)
        .unwrap()
        .set_times(times)
        .unwrap();
    let mut lines = f.read().unwrap().lines;
    lines.sort();
    assert_eq!(lines, ["fresh", "tail"]);
    assert!(f.read().unwrap().lines.is_empty());
}

#[test]
fn partial_line_and_truncation() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    fs::write(&p, "existing partial").unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    append(&p, " more");
    assert!(f.read().unwrap().lines.is_empty());
    append(&p, " done\nnext");
    assert_eq!(f.read().unwrap().lines, ["existing partial more done"]);
    append(&p, " line\n");
    assert_eq!(f.read().unwrap().lines, ["next line"]);
    fs::write(&p, "short\n").unwrap();
    assert_eq!(f.read().unwrap().lines, ["short"]);
}

#[test]
fn midnight_merge_and_untimestamped_continuations() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    let p1 = d.path().join("wakfu.log.1");
    fs::write(&p, "").unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    append(&p, "INFO 00:00:00,100 after\n");
    fs::write(&p1, "INFO 23:59:59,900 before\nstacktrace\n").unwrap();
    assert_eq!(
        f.read().unwrap().lines,
        [
            "INFO 23:59:59,900 before",
            "stacktrace",
            "INFO 00:00:00,100 after"
        ]
    );
}

#[test]
fn opening_collects_rotated_joins_and_unfinished_encounter_and_network() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    let p1 = d.path().join("wakfu.log.1");
    let j1 = join("Nim-Aster", -1001);
    let j2 = join("Fae-Lin", -1002);
    fs::write(
        &p1,
        format!(
            "INFO 01:31:16,000 CREATION DU COMBAT\n{j1}\n{}\n",
            turn("01:31:18,000")
        ),
    )
    .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(&p, format!("{j2}\nINFO 01:31:20,000 [FIGHT] End fight\n")).unwrap();
    let (mut f, opening) = LogFollower::open(&p).unwrap();
    assert_eq!(opening.joins, [j1.clone(), j2]);
    assert_eq!(
        opening.recovery,
        [
            "INFO 01:31:16,000 CREATION DU COMBAT".to_owned(),
            j1,
            turn("01:31:18,000")
        ]
    );
    assert!(opening.network_seen_recently);
    assert!(f.read().unwrap().lines.is_empty());
}

#[test]
fn missing_family_then_retry() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    fs::write(&p, "old\n").unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    fs::rename(&p, d.path().join("elsewhere")).unwrap();
    assert!(f.read().is_err());
    fs::rename(d.path().join("elsewhere"), &p).unwrap();
    append(&p, "new\n");
    assert_eq!(f.read().unwrap().lines, ["new"]);
}

#[test]
fn continuation_is_attached_even_when_other_file_has_same_timestamp() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    let p1 = d.path().join("wakfu.log.1");
    fs::write(&p, "").unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    fs::write(&p1, "INFO 12:00:00,000 first\ncontinuation\n").unwrap();
    append(&p, "INFO 12:00:00,000 second\n");
    let lines = f.read().unwrap().lines;
    let at = lines.iter().position(|s| s.ends_with("first")).unwrap();
    assert_eq!(lines[at + 1], "continuation");
}

#[test]
fn newest_fight_not_most_recent_file_write_is_recovered() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    let p1 = d.path().join("wakfu.log.1");
    fs::write(&p1, "INFO 12:00:10,000 CREATION DU COMBAT\n").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(
        &p,
        "INFO 12:00:01,000 CREATION DU COMBAT\nINFO 12:00:11,000 later noise\n",
    )
    .unwrap();
    let (_, opening) = LogFollower::open(&p).unwrap();
    assert_eq!(opening.recovery, ["INFO 12:00:10,000 CREATION DU COMBAT"]);
}

#[test]
fn bounded_reads_signal_drops_without_losing_next_complete_line() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    fs::write(&p, "").unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    let data = format!("{}\n", "x".repeat(1023)).repeat(16 * 1024 + 8);
    append(&p, &data);
    let batch = f.read().unwrap();
    assert!(batch.dropped_data);
    append(&p, "next\n");
    assert_eq!(f.read().unwrap().lines, ["next"]);
}

#[test]
fn network_detection_excludes_old_portions_of_large_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    fs::write(
        &p,
        format!("{}\n{}", turn("01:31:20,000"), "x\n".repeat(140_000)),
    )
    .unwrap();
    let (_, opening) = LogFollower::open(&p).unwrap();
    assert!(!opening.network_seen_recently);
}

#[test]
fn inaccessible_directory_is_retryable() {
    let d = tempfile::tempdir().unwrap();
    let logs = d.path().join("logs");
    let moved = d.path().join("moved");
    fs::create_dir(&logs).unwrap();
    let p = logs.join("wakfu.log");
    fs::write(&p, "before\n").unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    fs::rename(&logs, &moved).unwrap();
    assert!(f.read().is_err());
    fs::rename(&moved, &logs).unwrap();
    append(&p, "after\n");
    assert_eq!(f.read().unwrap().lines, ["after"]);
    fs::write(logs.join("wakfu.log.1"), "rotated\n").unwrap();
    assert_eq!(f.read().unwrap().lines, ["rotated"]);
    fs::rename(&logs, &moved).unwrap();
    assert!(f.read().is_err());
    fs::rename(&moved, &logs).unwrap();
    append(&p, "again\n");
    assert_eq!(f.read().unwrap().lines, ["again"]);
}

#[cfg(unix)]
#[test]
fn broken_family_entry_does_not_block_others() {
    use std::os::unix::fs::symlink;
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    let p1 = d.path().join("wakfu.log.1");
    fs::write(&p, "before\n").unwrap();
    let (mut f, _) = LogFollower::open(&p).unwrap();
    symlink(d.path().join("missing"), &p1).unwrap();
    append(&p, "after\n");
    assert_eq!(f.read().unwrap().lines, ["after"]);
    fs::write(d.path().join("missing"), "new identity\n").unwrap();
    assert_eq!(f.read().unwrap().lines, ["new identity"]);
}

#[test]
fn mirrored_turns_across_rotation_emit_once() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("wakfu.log");
    let p1 = d.path().join("wakfu.log.1");
    fs::write(&p, format!("{}\n", join("Nim-Aster", -1001))).unwrap();
    let (mut f, opening) = LogFollower::open(&p).unwrap();
    let mut tracker = TurnTracker::default();
    for line in opening.joins {
        tracker.learn(&line);
    }
    append(&p, &format!("{}\n", turn("01:31:20,000")));
    fs::rename(&p, &p1).unwrap();
    fs::write(&p, format!("{}\n", turn("01:31:20,100"))).unwrap();
    let events: Vec<_> = f
        .read()
        .unwrap()
        .lines
        .iter()
        .filter_map(|line| tracker.observe(line))
        .collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "Nim-Aster");
}
