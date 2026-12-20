//! Automatic Stratfu checks run at most once per 24 h, so stratfu.fr is not
//! hit at every launch. The « Actualiser » button (`manual`) always checks.
use chrono::{DateTime, Duration, Utc};
use std::{fs, path::Path};

const FILE: &str = "last-check.txt";

fn last_check(dir: &Path) -> Option<DateTime<Utc>> {
    let raw = fs::read_to_string(dir.join(FILE)).ok()?;
    DateTime::parse_from_rfc3339(raw.trim())
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

/// Returns whether a check should run now and, if so, records `now` as the
/// last check. A stored time in the future (clock moved back) counts as due.
pub fn begin_check(dir: &Path, now: DateTime<Utc>, manual: bool) -> bool {
    let due = manual
        || last_check(dir).map_or(true, |last| last > now || now - last >= Duration::hours(24));
    if due {
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(dir.join(FILE), now.to_rfc3339());
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_checks_wait_a_day_manual_ones_do_not() {
        let dir = std::env::temp_dir().join(format!("wakfocus-daily-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let t0: DateTime<Utc> = "2026-12-20T10:00:00Z".parse().unwrap();

        assert!(begin_check(&dir, t0, false), "first launch checks");
        assert!(
            !begin_check(&dir, t0 + Duration::minutes(1), false),
            "relaunch does not"
        );
        assert!(!begin_check(&dir, t0 + Duration::hours(23), false));
        assert!(
            begin_check(&dir, t0 + Duration::hours(1), true),
            "manual ignores the delay"
        );
        assert!(
            !begin_check(&dir, t0 + Duration::hours(24), false),
            "the manual check restarts the 24 h"
        );
        assert!(
            begin_check(&dir, t0 + Duration::hours(25), false),
            "a day later it checks"
        );
        assert!(
            begin_check(&dir, t0, false),
            "clock moved back: check again"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
