use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use directories::BaseDirs;
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use parking_lot::RwLock;
use rten::Model;
use tokio::runtime::Runtime;
use tokio::sync::{broadcast, watch};

use crate::config::{ConfigStore, UserConfig};
use crate::events::{DetectionSnapshot, RuntimeSnapshot, TurnEvent, WindowSnapshot};
use crate::platform::{
    CaptureRegion, FrameBuffer, PermissionState, Platform, Rect, WindowHandle, WindowInfo,
};
use crate::rules;
use crate::state::{TurnStateMap, WindowTurnState};
use crate::telemetry;

const PREVIEW_SIZE: u32 = 48;
const MIN_SCAN_INTERVAL_MS: u64 = 200;
const MAX_SCAN_INTERVAL_MS: u64 = 2_000;
const OCR_WORKER_THREADS: usize = 1;

struct OcrRuntime {
    engine: OcrEngine,
    worker_pool: rayon::ThreadPool,
}

#[derive(Clone)]
struct RuntimeSharedState {
    snapshot: Arc<RwLock<RuntimeSnapshot>>,
    wakfu_foreground: Arc<AtomicBool>,
}

pub struct FocusRuntimeHandle {
    event_tx: broadcast::Sender<TurnEvent>,
    shared: RuntimeSharedState,
    shutdown_tx: watch::Sender<bool>,
    thread_handle: Option<std::thread::JoinHandle<()>>,
}

impl FocusRuntimeHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<TurnEvent> {
        self.event_tx.subscribe()
    }

    pub fn snapshot(&self) -> RuntimeSnapshot {
        self.shared.snapshot.read().clone()
    }

    pub fn is_wakfu_foreground(&self) -> bool {
        self.shared.wakfu_foreground.load(Ordering::Acquire)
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
        // Preserve the previous always-active behavior only when the native
        // foreground query itself fails. A reliable non-Wakfu identity starts
        // suspended so the overlay cannot flash during application startup.
        let initially_foreground = platform
            .foreground_identity()
            .map(|identity| is_wakfu_foreground_name(identity.as_deref()))
            .unwrap_or(true);
        let shared = RuntimeSharedState {
            snapshot,
            wakfu_foreground: Arc::new(AtomicBool::new(initially_foreground)),
        };

        let thread_shared = shared.clone();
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
                    let mut last_foreground_turn = None;
                    let mut shutdown_rx = shutdown_rx;
                    let ocr_runtime = load_ocr_runtime();

                    loop {
                        let delay = tokio::time::sleep(scan_interval(&config_clone.snapshot()));
                        tokio::pin!(delay);
                        tokio::select! {
                            _ = &mut delay => {
                                if *shutdown_rx.borrow() {
                                    break;
                                }
                                if let Err(err) = run_cycle(
                                    &*platform_clone,
                                    &event_tx_clone,
                                    &thread_shared,
                                    &mut state,
                                    &mut permission_state,
                                    &mut last_foreground_turn,
                                    &config_clone,
                                    ocr_runtime.as_ref(),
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
            shared,
            shutdown_tx,
            thread_handle: Some(thread_handle),
        }
    }
}

fn build_ocr_thread_pool() -> Result<rayon::ThreadPool, rayon::ThreadPoolBuildError> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(OCR_WORKER_THREADS)
        .thread_name(|index| format!("wakfocus-ocr-{index}"))
        .build()
}

fn scan_interval(config: &UserConfig) -> Duration {
    Duration::from_millis(
        config
            .detection
            .scan_interval_ms
            .clamp(MIN_SCAN_INTERVAL_MS, MAX_SCAN_INTERVAL_MS),
    )
}

fn load_ocr_runtime() -> Option<OcrRuntime> {
    let worker_pool = match build_ocr_thread_pool() {
        Ok(pool) => pool,
        Err(error) => {
            tracing::warn!(%error, "failed to create bounded OCR worker pool");
            return None;
        }
    };
    let engine = worker_pool.install(load_ocr_engine)?;
    Some(OcrRuntime {
        engine,
        worker_pool,
    })
}

fn load_ocr_engine() -> Option<OcrEngine> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(custom) = std::env::var("OCRS_MODELS_DIR") {
        candidates.push(PathBuf::from(custom));
    }
    if let Some(base) = BaseDirs::new() {
        // Common macOS/Linux cache paths.
        candidates.push(base.home_dir().join(".cache").join("ocrs"));
        candidates.push(base.cache_dir().join("ocrs"));
    }
    if candidates.is_empty() {
        tracing::debug!("cannot resolve cache dir for ocr models");
        return None;
    }

    let mut detection_model = None;
    let mut recognition_model = None;

    for base_dir in candidates {
        let detection_path = base_dir.join("text-detection.rten");
        let recognition_path = base_dir.join("text-recognition.rten");
        if !detection_path.exists() || !recognition_path.exists() {
            tracing::debug!(
                detection_exists = detection_path.exists(),
                recognition_exists = recognition_path.exists(),
                base = %base_dir.display(),
                "OCR model files not found in candidate directory"
            );
            continue;
        }

        detection_model = match Model::load_file(&detection_path) {
            Ok(model) => Some(model),
            Err(err) => {
                tracing::debug!(
                    %err,
                    path = %detection_path.display(),
                    "failed to load OCR detection model"
                );
                None
            }
        };

        recognition_model = match Model::load_file(&recognition_path) {
            Ok(model) => Some(model),
            Err(err) => {
                tracing::debug!(
                    %err,
                    path = %recognition_path.display(),
                    "failed to load OCR recognition model"
                );
                None
            }
        };

        if detection_model.is_some() && recognition_model.is_some() {
            break;
        }
    }

    if detection_model.is_none() || recognition_model.is_none() {
        tracing::debug!(
            detection_exists = detection_model.is_some(),
            recognition_exists = recognition_model.is_some(),
            "missing OCR models; skipping OCR engine init"
        );
        return None;
    }

    let params = OcrEngineParams {
        detection_model,
        recognition_model,
        ..Default::default()
    };

    match OcrEngine::new(params) {
        Ok(engine) => Some(engine),
        Err(err) => {
            tracing::debug!(%err, "failed to construct OCR engine");
            None
        }
    }
}

fn run_cycle(
    platform: &(dyn Platform + 'static),
    events: &broadcast::Sender<TurnEvent>,
    shared: &RuntimeSharedState,
    state: &mut TurnStateMap,
    permission_state: &mut PermissionState,
    last_foreground_turn: &mut Option<(WindowHandle, String)>,
    config: &ConfigStore,
    ocr_runtime: Option<&OcrRuntime>,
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
        let mut guard = shared.snapshot.write();
        guard.permission = current_permission;
        guard.windows.clear();
    }

    let mut foreground_identity = None;
    match platform.foreground_identity() {
        Ok(identity) => {
            let previous = shared.wakfu_foreground.load(Ordering::Acquire);
            let is_foreground = match classify_foreground_identity(identity.as_deref()) {
                ForegroundIdentity::Wakfu => true,
                ForegroundIdentity::CompanionOverlay => previous,
                ForegroundIdentity::Other => false,
            };
            let was_foreground = shared
                .wakfu_foreground
                .swap(is_foreground, Ordering::AcqRel);
            if was_foreground != is_foreground {
                tracing::info!(
                    wakfu_foreground = is_foreground,
                    foreground_identity = ?identity,
                    "foreground detection state changed"
                );
            }
            if !is_foreground {
                return Ok(());
            }
            foreground_identity = identity;
        }
        Err(error) => {
            tracing::warn!(%error, "unable to query foreground application; preserving prior detection state");
            if !shared.wakfu_foreground.load(Ordering::Acquire) {
                return Ok(());
            }
        }
    }

    if current_permission == PermissionState::ScreenRecordingRequired {
        return Ok(());
    }

    let all_windows = platform.enumerate_windows()?;
    let wakfu_windows: Vec<WindowInfo> = all_windows
        .into_iter()
        .filter(|win| win.title.to_lowercase().contains("wakfu"))
        .collect();

    let config_snapshot = config.snapshot();
    let mut active_handles = HashSet::new();
    let mut ocr_available = true;
    for info in &wakfu_windows {
        let entry = state.upsert(info);
        observe_window_character_name(entry, info.character_name());
    }
    let stable_character_names: HashMap<_, _> = wakfu_windows
        .iter()
        .filter_map(|window| {
            state
                .get(&window.handle)
                .map(|entry| (window.handle, entry.character_name.clone()))
        })
        .collect();
    let had_active_fight = state.any_in_fight();
    let now = Instant::now();
    for info in wakfu_windows.iter() {
        active_handles.insert(info.handle);
        let another_turn_active = state.any_player_turn();
        let entry = state.upsert(info);

        process_window(
            platform,
            events,
            another_turn_active,
            info,
            entry,
            &config_snapshot,
            ocr_runtime,
            &mut ocr_available,
            now,
            &wakfu_windows,
            &stable_character_names,
        )?;
    }

    state.mark_missing(&active_handles);
    state.propagate_fight_detection();
    if state.any_in_fight() {
        if let Some((window, character_name)) =
            resolve_foreground_turn_target(foreground_identity.as_deref(), &wakfu_windows, state)
        {
            let turn_key = (window.handle, canonicalize_character_name(&character_name));
            if last_foreground_turn.as_ref() != Some(&turn_key) {
                let event = TurnEvent::ActiveCharacterObserved {
                    window,
                    character_name,
                    timestamp: chrono::Utc::now(),
                };
                telemetry::log_event(&event);
                let _ = events.send(event);
                *last_foreground_turn = Some(turn_key);
            }
        }
    } else {
        clear_active_character_observation(events, last_foreground_turn, had_active_fight);
    }
    update_snapshot(&shared.snapshot, state, wakfu_windows, *permission_state);

    Ok(())
}

fn clear_active_character_observation(
    events: &broadcast::Sender<TurnEvent>,
    last_foreground_turn: &mut Option<(WindowHandle, String)>,
    fight_ended: bool,
) {
    if last_foreground_turn.take().is_none() && !fight_ended {
        return;
    }

    let event = TurnEvent::ActiveCharacterCleared {
        timestamp: chrono::Utc::now(),
    };
    telemetry::log_event(&event);
    let _ = events.send(event);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ForegroundIdentity {
    Wakfu,
    CompanionOverlay,
    Other,
}

fn classify_foreground_identity(identity: Option<&str>) -> ForegroundIdentity {
    let Some(identity) = identity.map(str::trim).filter(|value| !value.is_empty()) else {
        return ForegroundIdentity::Other;
    };
    let identity = identity.to_ascii_uppercase();
    if matches!(
        identity.as_str(),
        "WAKFOCUS OVERLAY"
            | "WAKFOCUS KIKIMETER"
            | "WAKFOCUS KIKIMETER HANDLE"
            | "WAKFOCUS MONSTRES"
            | "WAKFOCUS DONJON"
    ) {
        ForegroundIdentity::CompanionOverlay
    } else if matches!(identity.as_str(), "WAKFU" | "WAKFUCLIENT") || identity.ends_with(" - WAKFU")
    {
        ForegroundIdentity::Wakfu
    } else {
        ForegroundIdentity::Other
    }
}

fn is_wakfu_foreground_name(identity: Option<&str>) -> bool {
    classify_foreground_identity(identity) == ForegroundIdentity::Wakfu
}

fn resolve_foreground_turn_target(
    identity: Option<&str>,
    windows: &[WindowInfo],
    state: &TurnStateMap,
) -> Option<(WindowInfo, String)> {
    if !state.any_in_fight() {
        return None;
    }
    let identity = identity?.trim();
    if classify_foreground_identity(Some(identity)) != ForegroundIdentity::Wakfu {
        return None;
    }

    let window = windows.iter().find(|window| {
        window.title == identity || character_names_match(identity, &window.character_name())
    })?;
    let character_name = state
        .get(&window.handle)
        .map(|entry| entry.character_name.clone())
        .unwrap_or_else(|| window.character_name());
    Some((window.clone(), character_name))
}

fn is_confirmed_fight(
    boutique_ok: bool,
    boutique_match: bool,
    pa_pm_ok: bool,
    pa_pm_match: bool,
    timeline_allies: bool,
    timeline_opponents: bool,
) -> bool {
    boutique_ok
        && pa_pm_ok
        && !boutique_match
        && pa_pm_match
        && (timeline_allies || timeline_opponents)
}

fn claim_ocr_budget(available: &mut bool) -> bool {
    std::mem::take(available)
}

fn character_names_match(ocr_text: &str, window_name: &str) -> bool {
    let ocr_name = canonicalize_character_name(ocr_text);
    let candidate_name = canonicalize_character_name(window_name);

    ocr_name.len() >= 4
        && candidate_name.len() >= 4
        && (candidate_name.contains(&ocr_name) || ocr_name.contains(&candidate_name))
}

fn canonicalize_character_name(value: &str) -> String {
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

fn observe_window_character_name(entry: &mut WindowTurnState, observed_name: String) {
    let preserve_owner = entry.detection.in_fight && is_owner_bound_phorreur_name(&observed_name);
    entry.observe_character_name(observed_name, preserve_owner);
}

fn is_owner_bound_phorreur_name(value: &str) -> bool {
    let words: Vec<String> = value
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(canonicalize_character_name)
        .collect();

    words.len() <= 3 && words.iter().any(|word| word == "phorreur")
}

fn resolve_ocr_turn_target(
    ocr_name: &str,
    current_window: &WindowInfo,
    windows: &[WindowInfo],
    stable_character_names: &HashMap<WindowHandle, String>,
) -> Option<(WindowInfo, String)> {
    for candidate in windows {
        if candidate.handle == current_window.handle {
            continue;
        }
        if character_names_match(ocr_name, &candidate.character_name()) {
            let character_name = stable_character_names
                .get(&candidate.handle)
                .cloned()
                .unwrap_or_else(|| candidate.character_name());
            return Some((candidate.clone(), character_name));
        }
    }

    (canonicalize_character_name(ocr_name).len() >= 4)
        .then(|| (current_window.clone(), ocr_name.to_string()))
}

fn process_window(
    platform: &(dyn Platform + 'static),
    events: &broadcast::Sender<TurnEvent>,
    another_turn_active: bool,
    info: &WindowInfo,
    entry: &mut WindowTurnState,
    config: &UserConfig,
    ocr_runtime: Option<&OcrRuntime>,
    ocr_available: &mut bool,
    now: Instant,
    windows: &[WindowInfo],
    stable_character_names: &HashMap<WindowHandle, String>,
) -> Result<()> {
    let bounds = &info.bounds;

    // let previous_pass = entry.detection.timeline_pass;
    let boutique_region = rules::boutique_region(bounds).clamp(bounds);
    let boutique_frame = platform.capture_region(info.handle, boutique_region);
    let pa_pm_region = resolve_pa_pm_region(bounds, config);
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

    let fight_candidate = boutique_ok && pa_pm_ok && !boutique_match && pa_pm_match;
    if !fight_candidate {
        detection.overlay_show_pass_preview = config.overlay.show_pass_preview;
        detection.overlay_show_pass_similarity = config.overlay.show_pass_similarity;
        detection.overlay_show_check_flash = config.overlay.show_check_flash;
        detection.overlay_show_fight_flag = config.overlay.show_fight_flag;
        detection.overlay_show_pass_flag = config.overlay.show_pass_flag;
        entry.set_detection(detection);
        entry.set_player_turn(false);
        return Ok(());
    }

    let timeline_region = resolve_timeline_region(bounds, config);
    let timeline_frame = match platform.capture_region(info.handle, timeline_region) {
        Ok(frame) => {
            #[cfg(feature = "dump-captures")]
            dump_capture("timeline", info.handle, bounds, timeline_region, &frame);
            frame
        }
        Err(_) => {
            entry.set_detection(detection);
            entry.set_player_turn(false);
            return Ok(());
        }
    };
    let timeline_allies = rules::matches_allies(&timeline_frame);
    let timeline_opponents = rules::matches_opponents(&timeline_frame);
    detection.timeline_allies = timeline_allies;
    detection.timeline_opponents = timeline_opponents;

    let in_fight = is_confirmed_fight(
        boutique_ok,
        boutique_match,
        pa_pm_ok,
        pa_pm_match,
        timeline_allies,
        timeline_opponents,
    );
    detection.in_fight = in_fight;
    if !in_fight {
        detection.overlay_show_pass_preview = config.overlay.show_pass_preview;
        detection.overlay_show_pass_similarity = config.overlay.show_pass_similarity;
        detection.overlay_show_check_flash = config.overlay.show_check_flash;
        detection.overlay_show_fight_flag = config.overlay.show_fight_flag;
        detection.overlay_show_pass_flag = config.overlay.show_pass_flag;
        entry.set_detection(detection);
        entry.set_player_turn(false);
        return Ok(());
    }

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

    let template_similarity = config
        .detection
        .pass_template
        .as_ref()
        .map(|tpl| rules::pass_template_similarity(&timeline_frame, tpl))
        .unwrap_or(None);
    let is_pass = template_similarity
        .map(|score| score <= config.detection.match_threshold)
        .unwrap_or(false);

    detection.timeline_pass = is_pass;
    detection.pass_similarity = template_similarity;
    if let Some((w, h, rgba)) = build_preview(&timeline_frame, PREVIEW_SIZE) {
        detection.pass_preview_width = Some(w);
        detection.pass_preview_height = Some(h);
        detection.pass_preview_rgba = Some(rgba);
    }

    if in_fight && config.detection.ocr_enabled {
        let interval_ms = config.detection.ocr_sample_interval_ms.max(10).min(10_000);
        let ocr_start = Instant::now();
        let due = entry
            .last_name_scan
            .map(|t| now.duration_since(t) >= Duration::from_millis(interval_ms))
            .unwrap_or(true);
        if due && claim_ocr_budget(ocr_available) {
            tracing::debug!(window = %info.title, interval_ms, "starting ocr scan");
            entry.last_name_scan = Some(now);
            let name_region = resolve_player_name_region(bounds, config);
            let capture_start = Instant::now();
            if let Ok(name_frame) = platform.capture_region(info.handle, name_region) {
                let capture_ms = capture_start.elapsed().as_millis();
                let rgba = frame_to_rgba(&name_frame);
                let prep_start = Instant::now();
                if let Ok(source) =
                    ImageSource::from_bytes(&rgba, (name_frame.width, name_frame.height))
                {
                    if let Some(ocr_runtime) = ocr_runtime {
                        match ocr_runtime
                            .worker_pool
                            .install(|| ocr_runtime.engine.prepare_input(source))
                        {
                            Ok(input) => {
                                let prep_ms = prep_start.elapsed().as_millis();
                                let infer_start = Instant::now();
                                match ocr_runtime
                                    .worker_pool
                                    .install(|| ocr_runtime.engine.get_text(&input))
                                {
                                    Ok(text) => {
                                        let infer_ms = infer_start.elapsed().as_millis();
                                        let normalized = text.trim().to_string();

                                        // Track the latest raw OCR value.
                                        entry.ocr_raw_text = if normalized.is_empty() {
                                            None
                                        } else {
                                            Some(normalized.clone())
                                        };

                                        // Debounce updates to the accepted OCR name.
                                        let confirmations =
                                            config.detection.ocr_confirmations.max(1);
                                        if normalized.is_empty() {
                                            entry.ocr_pending_text = None;
                                            entry.ocr_pending_count = 0;
                                        } else {
                                            if entry.ocr_pending_text.as_deref()
                                                == Some(normalized.as_str())
                                            {
                                                entry.ocr_pending_count =
                                                    entry.ocr_pending_count.saturating_add(1);
                                            } else {
                                                entry.ocr_pending_text = Some(normalized.clone());
                                                entry.ocr_pending_count = 1;
                                            }

                                            if entry.ocr_pending_count >= confirmations
                                                && entry.last_name_text.as_deref()
                                                    != Some(normalized.as_str())
                                            {
                                                entry.last_name_text = Some(normalized.clone());
                                                entry.last_name_confidence = None;

                                                if !normalized.is_empty() {
                                                    if let Some((window, character_name)) =
                                                        resolve_ocr_turn_target(
                                                            &normalized,
                                                            info,
                                                            windows,
                                                            stable_character_names,
                                                        )
                                                    {
                                                        let event = TurnEvent::PlayerTurn {
                                                            window,
                                                            character_name,
                                                            timestamp: entry.last_update,
                                                        };
                                                        telemetry::log_event(&event);
                                                        let _ = events.send(event);
                                                    }
                                                }
                                            }
                                        }

                                        let total_ms = ocr_start.elapsed().as_millis();
                                        if total_ms > 1500 {
                                            tracing::warn!(
                                                window = %info.title,
                                                capture_ms,
                                                prep_ms,
                                                infer_ms,
                                                total_ms,
                                                "ocr pipeline slow"
                                            );
                                        } else {
                                            tracing::debug!(
                                                window = %info.title,
                                                capture_ms,
                                                prep_ms,
                                                infer_ms,
                                                total_ms,
                                                ocr_text = %normalized,
                                                pending = entry.ocr_pending_count,
                                                confirmations,
                                                "ocr player name region"
                                            );
                                        }
                                    }
                                    Err(err) => tracing::debug!(
                                        %err,
                                        window = %info.title,
                                        "ocr get_text failed"
                                    ),
                                }
                            }
                            Err(err) => {
                                tracing::debug!(
                                    %err,
                                    window = %info.title,
                                    "ocr prepare_input failed"
                                )
                            }
                        }
                    } else {
                        tracing::debug!(window = %info.title, "ocr engine unavailable");
                    }
                }
            } else {
                tracing::debug!(window = %info.title, "capture for ocr failed");
            }
        }

        // Surface the debounced and raw OCR values into the detection snapshot.
        detection.name_ocr_text = entry.last_name_text.clone();
        detection.name_ocr_confidence = entry.last_name_confidence;
        detection.raw_name_ocr_text = entry.ocr_raw_text.clone();
        detection.raw_name_ocr_confirmed = match (&entry.ocr_raw_text, &entry.last_name_text) {
            (Some(raw), Some(accepted)) => !raw.is_empty() && raw == accepted,
            _ => false,
        };
        detection.raw_name_ocr_count = entry.ocr_pending_count;
    } else if !in_fight {
        tracing::debug!(window = %info.title, "ocr skipped (not in fight)");
    } else {
        tracing::debug!(window = %info.title, "ocr disabled in config");
    }

    let allow_turn_detection = in_fight && config.detection.pass_detection_enabled;

    detection.overlay_show_pass_preview = config.overlay.show_pass_preview;
    detection.overlay_show_pass_similarity = config.overlay.show_pass_similarity;
    detection.overlay_show_check_flash = config.overlay.show_check_flash;
    detection.overlay_show_fight_flag = config.overlay.show_fight_flag;
    detection.overlay_show_pass_flag = config.overlay.show_pass_flag;
    entry.set_detection(detection.clone());

    if !allow_turn_detection {
        entry.set_player_turn(false);
        return Ok(());
    }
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

fn resolve_player_name_region(bounds: &Rect, config: &UserConfig) -> CaptureRegion {
    if let Some(region) = config.detection.player_name_region {
        region.clamp(bounds)
    } else {
        rules::player_name_region(bounds).clamp(bounds)
    }
}

fn resolve_timeline_region(bounds: &Rect, config: &UserConfig) -> CaptureRegion {
    config
        .detection
        .timeline_region
        .unwrap_or_else(|| rules::timeline_region(bounds))
        .clamp(bounds)
}

fn resolve_pa_pm_region(bounds: &Rect, config: &UserConfig) -> CaptureRegion {
    config
        .detection
        .pa_pm_region
        .unwrap_or_else(|| rules::pa_pm_region(bounds))
        .clamp(bounds)
}

fn build_preview(frame: &FrameBuffer, target: u32) -> Option<(u32, u32, Vec<u8>)> {
    if target == 0 || frame.width == 0 || frame.height == 0 {
        return None;
    }
    let src_w = frame.width as usize;
    let src_h = frame.height as usize;
    let stride = frame.row_stride();
    let target_w = target.min(frame.width).max(1);
    let target_h = target.min(frame.height).max(1);
    let mut out = vec![0u8; (target_w * target_h * 4) as usize];

    for ty in 0..target_h as usize {
        let y0 = ty * src_h / target_h as usize;
        let y1 = ((ty + 1) * src_h / target_h as usize).max(y0 + 1);
        for tx in 0..target_w as usize {
            let x0 = tx * src_w / target_w as usize;
            let x1 = ((tx + 1) * src_w / target_w as usize).max(x0 + 1);

            let mut sum_r = 0u64;
            let mut sum_g = 0u64;
            let mut sum_b = 0u64;
            let mut count = 0u64;
            for y in y0..y1.min(src_h) {
                let base_y = y * stride;
                for x in x0..x1.min(src_w) {
                    let idx = base_y + x * 4;
                    if idx + 2 >= frame.pixels.len() {
                        continue;
                    }
                    let b = frame.pixels[idx] as u64;
                    let g = frame.pixels[idx + 1] as u64;
                    let r = frame.pixels[idx + 2] as u64;
                    sum_r += r;
                    sum_g += g;
                    sum_b += b;
                    count += 1;
                }
            }
            let (r, g, b) = if count == 0 {
                (0u8, 0u8, 0u8)
            } else {
                (
                    (sum_r / count) as u8,
                    (sum_g / count) as u8,
                    (sum_b / count) as u8,
                )
            };
            let out_idx = (ty * target_w as usize + tx) * 4;
            out[out_idx] = r;
            out[out_idx + 1] = g;
            out[out_idx + 2] = b;
            out[out_idx + 3] = 255;
        }
    }

    Some((target_w, target_h, out))
}

fn frame_to_rgba(frame: &FrameBuffer) -> Vec<u8> {
    let width = frame.width as usize;
    let height = frame.height as usize;
    let stride = frame.row_stride();
    let mut out = vec![0u8; width * height * 4];
    for y in 0..height {
        let base = y * stride;
        for x in 0..width {
            let idx = base + x * 4;
            let out_idx = (y * width + x) * 4;
            if idx + 3 >= frame.pixels.len() || out_idx + 3 >= out.len() {
                continue;
            }
            let b = frame.pixels[idx];
            let g = frame.pixels[idx + 1];
            let r = frame.pixels[idx + 2];
            let a = frame.pixels[idx + 3];
            out[out_idx] = r;
            out[out_idx + 1] = g;
            out[out_idx + 2] = b;
            out[out_idx + 3] = a;
        }
    }
    out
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

#[cfg(test)]
mod performance_tests {
    use super::*;

    #[test]
    fn foreground_detection_only_accepts_wakfu() {
        assert!(is_wakfu_foreground_name(Some("WAKFU")));
        assert!(is_wakfu_foreground_name(Some("WakfuClient")));
        assert!(is_wakfu_foreground_name(Some("Nim-Aster - WAKFU")));
        assert!(!is_wakfu_foreground_name(Some("WakFocus")));
        assert!(!is_wakfu_foreground_name(Some("Finder")));
        assert!(!is_wakfu_foreground_name(None));
    }

    #[test]
    fn companion_overlay_identity_preserves_the_previous_foreground_state() {
        for name in ["WakFocus Monstres", "WakFocus Donjon"] {
            assert_eq!(
                classify_foreground_identity(Some(name)),
                ForegroundIdentity::CompanionOverlay
            );
        }
        assert_eq!(
            classify_foreground_identity(Some("WakFocus Kikimeter")),
            ForegroundIdentity::CompanionOverlay
        );
        assert_eq!(
            classify_foreground_identity(Some("WakFocus Kikimeter Handle")),
            ForegroundIdentity::CompanionOverlay
        );
        assert_eq!(
            classify_foreground_identity(Some("WakFocus")),
            ForegroundIdentity::Other
        );
    }

    #[test]
    fn scan_cadence_limits_capture_pressure() {
        let mut config = UserConfig::default();
        config.detection.scan_interval_ms = 50;
        assert_eq!(scan_interval(&config), Duration::from_millis(200));

        config.detection.scan_interval_ms = 350;
        assert_eq!(scan_interval(&config), Duration::from_millis(350));
    }

    #[test]
    fn calibrated_combat_regions_override_built_in_fallbacks() {
        let bounds = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let timeline = CaptureRegion {
            x: 1400,
            y: 200,
            width: 100,
            height: 500,
        };
        let pa_pm = CaptureRegion {
            x: 700,
            y: 900,
            width: 200,
            height: 80,
        };
        let mut config = UserConfig::default();
        config.detection.timeline_region = Some(timeline);
        config.detection.pa_pm_region = Some(pa_pm);

        assert_eq!(resolve_timeline_region(&bounds, &config), timeline);
        assert_eq!(resolve_pa_pm_region(&bounds, &config), pa_pm);
    }

    #[test]
    fn ocr_worker_pool_is_single_threaded() {
        let pool = build_ocr_thread_pool().expect("OCR worker pool should initialize");

        assert_eq!(pool.current_num_threads(), 1);
    }

    #[test]
    fn fight_accepts_a_timeline_showing_only_one_team() {
        assert!(is_confirmed_fight(true, false, true, true, true, false));
        assert!(is_confirmed_fight(true, false, true, true, false, true));
        assert!(!is_confirmed_fight(true, false, true, true, false, false));
        assert!(is_confirmed_fight(true, false, true, true, true, true));
    }

    #[test]
    fn ocr_budget_allows_only_one_scan_per_cycle() {
        let mut available = true;

        assert!(claim_ocr_budget(&mut available));
        assert!(!claim_ocr_budget(&mut available));
    }

    #[test]
    fn summon_ocr_matches_an_accented_window_title() {
        assert!(character_names_match("Bebe Phorreur", "Bébé Phorreur"));
        assert!(character_names_match(
            "Le Caillot De Tooitsu",
            "Le-Caillot-De-Tooitsu"
        ));
        assert!(!character_names_match(
            "Bebe Phorreur",
            "Le-Caillot-De-Tooitsu"
        ));
    }

    #[test]
    fn phorreur_titles_keep_the_enutrof_owner_after_direct_client_switches() {
        let mut state = WindowTurnState::new(&WindowInfo {
            handle: WindowHandle(7),
            title: "La-Paix-Selon-Tooitsu - WAKFU".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        });

        state.detection.in_fight = true;
        observe_window_character_name(&mut state, "Les-Bourses-De-Tooitsu".to_string());
        assert_eq!(state.character_name, "Les-Bourses-De-Tooitsu");

        for summon in ["Phorreur", "Phorreur Mature", "Bébé phorreur"] {
            observe_window_character_name(&mut state, summon.to_string());
            assert_eq!(state.character_name, "Les-Bourses-De-Tooitsu");
        }
    }

    #[test]
    fn previously_unknown_direct_character_title_replaces_the_owner_during_combat() {
        let mut state = WindowTurnState::new(&WindowInfo {
            handle: WindowHandle(7),
            title: "Le-Caillot-De-Tooitsu - WAKFU".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        });
        state.detection.in_fight = true;
        observe_window_character_name(&mut state, "Brand-New-Character".to_string());

        assert_eq!(state.character_name, "Brand-New-Character");
    }

    #[test]
    fn unmatched_phorreur_ocr_still_reports_the_active_entity() {
        let window = WindowInfo {
            handle: WindowHandle(7),
            title: "Phorreur - WAKFU".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        };

        let (resolved_window, resolved_name) =
            resolve_ocr_turn_target("Phorreur", &window, &[], &HashMap::new())
                .expect("Phorreur should remain a supported OCR entity");

        assert_eq!(resolved_window.handle, window.handle);
        assert_eq!(resolved_name, "Phorreur");
    }

    #[test]
    fn short_ocr_noise_is_ignored_instead_of_clearing_the_active_player() {
        let window = WindowInfo {
            handle: WindowHandle(7),
            title: "La-Sentinelle-De-Tooitsu - WAKFU".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        };

        assert!(resolve_ocr_turn_target("A", &window, &[], &HashMap::new()).is_none());
    }

    #[test]
    fn foreground_phorreur_adulte_title_reports_the_active_entity_without_ocr() {
        let window = WindowInfo {
            handle: WindowHandle(7),
            title: "Phorreur Adulte - WAKFU".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        };
        let mut state = TurnStateMap::default();
        state.upsert(&window).detection.in_fight = true;

        let (resolved_window, resolved_name) = resolve_foreground_turn_target(
            Some("Phorreur Adulte - WAKFU"),
            &[window.clone()],
            &state,
        )
        .expect("foreground Wakfu title should resolve without OCR during combat");

        assert_eq!(resolved_window.handle, window.handle);
        assert_eq!(resolved_name, "Phorreur Adulte");
    }

    #[test]
    fn foreground_phorreur_title_reports_the_preserved_enutrof_owner() {
        let window = WindowInfo {
            handle: WindowHandle(7),
            title: "Phorreur Adulte - WAKFU".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        };
        let mut state = TurnStateMap::default();
        let entry = state.upsert(&window);
        entry.character_name = "Les-Bourses-De-Tooitsu".to_string();
        entry.detection.in_fight = true;

        let (_, resolved_name) =
            resolve_foreground_turn_target(Some("Phorreur Adulte - WAKFU"), &[window], &state)
                .expect("foreground summon should resolve to its preserved owner");

        assert_eq!(resolved_name, "Les-Bourses-De-Tooitsu");
    }

    #[test]
    fn foreground_identity_does_not_report_an_actor_outside_combat() {
        let window = WindowInfo {
            handle: WindowHandle(7),
            title: "Les-Bourses-De-Tooitsu - WAKFU".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        };
        let mut state = TurnStateMap::default();
        state.upsert(&window);

        assert!(resolve_foreground_turn_target(
            Some("Les-Bourses-De-Tooitsu - WAKFU"),
            &[window],
            &state,
        )
        .is_none());
    }

    #[test]
    fn clearing_active_observation_emits_once() {
        let (events, mut receiver) = broadcast::channel(4);
        let mut last_foreground_turn =
            Some((WindowHandle(7), canonicalize_character_name("Nim-Aster")));

        clear_active_character_observation(&events, &mut last_foreground_turn, false);

        assert!(last_foreground_turn.is_none());
        assert!(matches!(
            receiver.try_recv(),
            Ok(TurnEvent::ActiveCharacterCleared { .. })
        ));

        clear_active_character_observation(&events, &mut last_foreground_turn, false);
        assert!(matches!(
            receiver.try_recv(),
            Err(broadcast::error::TryRecvError::Empty)
        ));
    }

    #[test]
    fn combat_end_clears_active_observation_without_a_foreground_dedupe_key() {
        let (events, mut receiver) = broadcast::channel(4);
        let mut last_foreground_turn = None;

        clear_active_character_observation(&events, &mut last_foreground_turn, true);

        assert!(matches!(
            receiver.try_recv(),
            Ok(TurnEvent::ActiveCharacterCleared { .. })
        ));
    }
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
