//! Replays a Wakfu combat log into a timeline of Kikimeter live payloads.
//!
//! `cargo run -p wakfocus-combat-meter --example face_replay -- <log> <out.json> [max_gap_ms]`
//!
//! Each frame carries `at_ms` (log time, with quiet gaps shortened to `max_gap_ms`)
//! and the `snapshot` + `faces` the overlay would receive. Open the overlay with
//! `?demo&replay=<url of out.json>` to watch the heads react (used for review clips).

use std::{env, fs};

use serde_json::json;
use wakfocus_combat_meter::CombatMeter;

fn log_ms(line: &str) -> Option<u32> {
    let time = line.split_whitespace().nth(1)?;
    let (hms, millis) = time.split_once(',')?;
    let mut parts = hms.split(':').map(|part| part.parse::<u32>().ok());
    let (h, m, s) = (parts.next()??, parts.next()??, parts.next()??);
    Some(((h * 60 + m) * 60 + s) * 1000 + millis.parse::<u32>().ok()?)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let (input, output) = (&args[1], &args[2]);
    let max_gap: u32 = args.get(3).and_then(|gap| gap.parse().ok()).unwrap_or(700);
    let text = fs::read_to_string(input).expect("read log");

    let mut meter = CombatMeter::default();
    let mut frames = Vec::new();
    let (mut clock, mut last_log, mut last_payload) = (0u32, None::<u32>, String::new());
    for line in text.lines() {
        meter.process_line(line);
        if let (Some(now), Some(previous)) = (log_ms(line), last_log) {
            clock += now.saturating_sub(previous).min(max_gap);
        }
        last_log = log_ms(line).or(last_log);
        let payload = json!({
            "snapshot": meter.snapshot(),
            "faces": meter.faces(),
            "encounter_generation": meter.encounter_generation(),
        });
        let serialized = payload.to_string();
        if serialized != last_payload {
            frames.push(json!({ "at_ms": clock, "payload": payload }));
            last_payload = serialized;
        }
    }
    fs::write(output, serde_json::to_string(&frames).unwrap()).expect("write timeline");
    eprintln!(
        "{} frames, {:.1} s",
        frames.len(),
        f64::from(clock) / 1000.0
    );
}
