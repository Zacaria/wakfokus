use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use parking_lot::RwLock;
use tokio::runtime::Runtime;
use tokio::sync::{broadcast, watch};

use crate::config::{ConfigStore, UserConfig};
use crate::events::{DetectionSnapshot, RuntimeSnapshot, TurnEvent, WindowSnapshot};
#[cfg(feature = "dump-captures")]
use crate::platform::WindowHandle;
use crate::platform::{CaptureRegion, FrameBuffer, PermissionState, Platform, Rect, WindowInfo};
use crate::rules;
use crate::state::{TurnStateMap, WindowTurnState};
use crate::telemetry;

pub struct FocusRuntimeHandle {
    event_tx: broadcast::Sender<TurnEvent>,
    snapshot: Arc<RwLock<RuntimeSnapshot>>,
    shutdown_tx: watch::Sender<bool>,
    thread_handle: Option<std::thread::JoinHandle<()>>,
}

impl FocusRuntimeHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<TurnEvent> {
        self.event_tx.subscribe()
    }

    pub fn snapshot(&self) -> RuntimeSnapshot {
        self.snapshot.read().clone()
    }
}

impl Drop for FocusRuntimeHandle {
    fn drop(&mut self) {
        let _ = self.shutdown_tx.send(true);
        if let Some(handle) = self.thread_handle.take() {
            if let Err(err) = handle.join() {
                tracing::error!(?err, "failed to join runtime thread");
            }
        }
    }
}

pub struct FocusRuntime;

impl FocusRuntime {
    pub fn spawn(
        platform: Arc<dyn Platform + 'static>,
        config: Arc<ConfigStore>,
    ) -> FocusRuntimeHandle {
        let (event_tx, _rx) = broadcast::channel(64);
        let snapshot = Arc::new(RwLock::new(RuntimeSnapshot::empty(
            PermissionState::Unknown,
        )));
        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        let thread_snapshot = Arc::clone(&snapshot);
        let event_tx_clone = event_tx.clone();
        let platform_clone = Arc::clone(&platform);
        let config_clone = Arc::clone(&config);

        let thread_handle = std::thread::Builder::new()
            .name("wakfocus-runtime".into())
            .spawn(move || {
                let runtime = Runtime::new().expect("failed to create tokio runtime");
                runtime.block_on(async move {
                    let mut state = TurnStateMap::default();
                    let mut permission_state = PermissionState::Unknown;
                    let mut interval = tokio::time::interval(Duration::from_millis(200));
                    let mut shutdown_rx = shutdown_rx;

                    loop {
                        tokio::select! {
                            _ = interval.tick() => {
                                if *shutdown_rx.borrow() {
                                    break;
                                }
                                if let Err(err) = run_cycle(
                                    &*platform_clone,
                                    &event_tx_clone,
                                    &thread_snapshot,
                                    &mut state,
                                    &mut permission_state,
                                    &config_clone,
                                ) {
                                    tracing::error!(%err, "focus runtime cycle failure");
                                }
                            }
                            changed = shutdown_rx.changed() => {
                                if changed.is_ok() && *shutdown_rx.borrow() {
                                    break;
                                }
                            }
                        }
                    }
                });
            })
            .expect("failed to spawn runtime thread");

        FocusRuntimeHandle {
            event_tx,
            snapshot,
            shutdown_tx,
            thread_handle: Some(thread_handle),
        }
    }
}

fn run_cycle(
    platform: &(dyn Platform + 'static),
    events: &broadcast::Sender<TurnEvent>,
    snapshot: &Arc<RwLock<RuntimeSnapshot>>,
    state: &mut TurnStateMap,
    permission_state: &mut PermissionState,
    config: &ConfigStore,
) -> Result<()> {
    let current_permission = platform.permission_state();
    if current_permission != *permission_state {
        if current_permission != PermissionState::Granted {
            let event = TurnEvent::PermissionRequired(current_permission);
            telemetry::log_event(&event);
            let _ = events.send(event);
        } else if *permission_state != PermissionState::Granted {
            let event = TurnEvent::PermissionRestored;
            telemetry::log_event(&event);
            let _ = events.send(event);
        }
        *permission_state = current_permission;
    }

    if current_permission == PermissionState::ScreenRecordingRequired {
        let mut guard = snapshot.write();
        guard.permission = current_permission;
        guard.windows.clear();
        return Ok(());
    }

    let all_windows = platform.enumerate_windows()?;
    let wakfu_windows: Vec<WindowInfo> = all_windows
        .into_iter()
        .filter(|win| win.title.contains("- WAKFU"))
        .collect();

    let config_snapshot = config.snapshot();
    let mut active_handles = HashSet::new();
    for info in wakfu_windows.iter() {
        active_handles.insert(info.handle);
        let another_turn_active = state.any_player_turn();
        let entry = state.upsert(info);
        entry.set_character_name(info.character_name());

        process_window(
            platform,
            events,
            another_turn_active,
            info,
            entry,
            &config_snapshot,
        )?;
    }

    state.mark_missing(&active_handles);
    update_snapshot(snapshot, state, wakfu_windows, *permission_state);

    Ok(())
}

fn process_window(
    platform: &(dyn Platform + 'static),
    events: &broadcast::Sender<TurnEvent>,
    another_turn_active: bool,
    info: &WindowInfo,
    entry: &mut WindowTurnState,
    config: &UserConfig,
) -> Result<()> {
    let bounds = &info.bounds;

    // let previous_pass = entry.detection.timeline_pass;
    let boutique_region = rules::boutique_region(bounds).clamp(bounds);
    let boutique_frame = platform.capture_region(info.handle, boutique_region);
    let pa_pm_region = rules::pa_pm_region(bounds).clamp(bounds);
    let pa_pm_frame = platform.capture_region(info.handle, pa_pm_region);

    let mut detection = DetectionSnapshot::default();

    let (boutique_ok, boutique_match) = match boutique_frame {
        Ok(frame) => {
            #[cfg(feature = "dump-captures")]
            dump_capture("boutique", info.handle, bounds, boutique_region, &frame);
            let matched = rules::matches_boutique(&frame);
            (true, matched)
        }
        Err(_) => (false, false),
    };
    detection.boutique_match = boutique_match;

    let (pa_pm_ok, pa_pm_match) = match pa_pm_frame {
        Ok(frame) => {
            #[cfg(feature = "dump-captures")]
            dump_capture("pa_pm", info.handle, bounds, pa_pm_region, &frame);
            let matched = rules::matches_pa_pm(&frame);
            (true, matched)
        }
        Err(_) => (false, false),
    };
    detection.pa_pm_match = pa_pm_match;

    let in_fight = boutique_ok && pa_pm_ok && !boutique_match && pa_pm_match;
    detection.in_fight = in_fight;

    let pass_region = resolve_pass_region(bounds, config);
    let timeline_frame = match platform.capture_region(info.handle, pass_region) {
        Ok(frame) => {
            #[cfg(feature = "dump-captures")]
            dump_capture("timeline", info.handle, bounds, pass_region, &frame);
            frame
        }
        Err(_) => {
            entry.set_detection(detection);
            entry.set_player_turn(false);
            return Ok(());
        }
    };

    let template_match = config
        .detection
        .pass_template
        .as_ref()
        .map(|tpl| rules::matches_pass_template(&timeline_frame, tpl))
        .unwrap_or(false);

    let pass_colors: Option<Vec<[u8; 3]>> = config
        .detection
        .pass_colors
        .as_ref()
        .map(|colors| colors.iter().map(|c| [c.r, c.g, c.b]).collect());
    let color_match =
        rules::matches_timeline_pass_with_colors(&timeline_frame, pass_colors.as_deref());
    let is_pass = template_match || color_match;

    detection.timeline_pass = is_pass;
    detection.timeline_allies = false;
    detection.timeline_opponents = false;
    entry.set_detection(detection.clone());
    // if config.detection.pass_region.is_some() {
    //     let (r, g, b) = average_rgb(&timeline_frame);
    //     let pass_hits_1 = count_matches(&timeline_frame, [219, 177, 115], 35);
    //     let pass_hits_2 = count_matches(&timeline_frame, [59, 60, 48], 12);
    //     // tracing::debug!(
    //     //     handle = info.handle.0,
    //     //     title = %info.title,
    //     //     pass_region = ?pass_region,
    //     //     pass_prev = previous_pass,
    //     //     pass_now = is_pass,
    //     //     in_fight,
    //     //     avg_r = r,
    //     //     avg_g = g,
    //     //     avg_b = b,
    //     //     pass_hits_1 = pass_hits_1,
    //     //     pass_hits_2 = pass_hits_2,
    //     //     "pass detection sample"
    //     // );
    // }

    let allow_turn_detection = in_fight || config.detection.pass_region.is_some();

    if allow_turn_detection && is_pass && !entry.is_player_turn && !another_turn_active {
        entry.set_player_turn(true);
        let event = TurnEvent::PlayerTurn {
            window: info.clone(),
            character_name: entry.character_name.clone(),
            timestamp: entry.last_update,
        };
        telemetry::log_event(&event);
        let _ = events.send(event);
        return Ok(());
    }

    if allow_turn_detection && entry.is_player_turn && !is_pass {
        if entry.mark_end_turn() {
            let event = TurnEvent::EndTurn {
                window: info.clone(),
                character_name: entry.character_name.clone(),
                timestamp: entry.last_update,
            };
            telemetry::log_event(&event);
            let _ = events.send(event);
        }
    }

    Ok(())
}

fn resolve_pass_region(bounds: &Rect, config: &UserConfig) -> CaptureRegion {
    if let Some(region) = config.detection.pass_region {
        region.clamp(bounds)
    } else {
        rules::pass_region(bounds).clamp(bounds)
    }
}

fn average_rgb(frame: &FrameBuffer) -> (u8, u8, u8) {
    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut count = 0u64;
    for chunk in frame.pixels.chunks_exact(4) {
        sum_b += chunk[0] as u64;
        sum_g += chunk[1] as u64;
        sum_r += chunk[2] as u64;
        count += 1;
    }
    if count == 0 {
        return (0, 0, 0);
    }
    (
        (sum_r / count) as u8,
        (sum_g / count) as u8,
        (sum_b / count) as u8,
    )
}

fn count_matches(frame: &FrameBuffer, color: [u8; 3], tolerance: u8) -> usize {
    let t = tolerance as i16;
    let mut count = 0usize;
    for chunk in frame.pixels.chunks_exact(4) {
        let b = chunk[0] as i16;
        let g = chunk[1] as i16;
        let r = chunk[2] as i16;
        if (r - color[0] as i16).abs() <= t
            && (g - color[1] as i16).abs() <= t
            && (b - color[2] as i16).abs() <= t
        {
            count += 1;
        }
    }
    count
}

fn update_snapshot(
    snapshot: &Arc<RwLock<RuntimeSnapshot>>,
    state: &TurnStateMap,
    windows: Vec<WindowInfo>,
    permission: PermissionState,
) {
    let mut new_snapshot = RuntimeSnapshot::empty(permission);
    for info in windows {
        if let Some(entry) = state.get(&info.handle) {
            new_snapshot.windows.push(WindowSnapshot {
                handle: info.handle,
                title: info.title.clone(),
                character_name: entry.character_name.clone(),
                is_player_turn: entry.is_player_turn,
                last_update: entry.last_update,
                detection: entry.detection.clone(),
            });
        }
    }

    *snapshot.write() = new_snapshot;
}

#[cfg(feature = "dump-captures")]
fn dump_capture(
    label: &str,
    handle: WindowHandle,
    window_bounds: &Rect,
    region: CaptureRegion,
    frame: &crate::platform::FrameBuffer,
) {
    use image::{ImageBuffer, Rgba};
    use std::fs;
    use std::path::PathBuf;

    let base = directories::BaseDirs::new()
        .map(|b| b.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let dump_dir = base.join(".wakfocus").join("captures");
    if fs::create_dir_all(&dump_dir).is_err() {
        return;
    }

    let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S%3f");
    let filename = format!(
        "{label}_{handle}_{timestamp}_x{mx}_y{my}_w{w}_h{h}.png",
        handle = handle.0,
        mx = window_bounds.x,
        my = window_bounds.y,
        w = region.width,
        h = region.height
    );

    let path = dump_dir.join(filename);
    let mut buffer = ImageBuffer::<Rgba<u8>, _>::new(frame.width, frame.height);
    let pixels = frame.as_slice();
    for y in 0..frame.height as usize {
        for x in 0..frame.width as usize {
            let idx = (y * frame.width as usize + x) * 4;
            let pixel = image::Rgba([
                pixels[idx + 2],
                pixels[idx + 1],
                pixels[idx],
                pixels[idx + 3],
            ]);
            buffer.put_pixel(x as u32, y as u32, pixel);
        }
    }
    let _ = buffer.save(path);
}
