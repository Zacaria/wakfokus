#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::Context;
use chrono::Utc;
use notify::{
    Config as NotifyConfig, Event as NotifyEvent, EventKind as NotifyEventKind, RecommendedWatcher,
    RecursiveMode, Watcher,
};
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent};
use tokio::sync::broadcast;

use wakfocus_audio::AudioEngine;
use wakfocus_combat_meter::{
    discover_log_file, CharacterHistorySnapshot, CharacterHistoryStore, CombatMeter,
    EncounterSnapshot, LogTailer, MetricKind, PlayerStats,
};
use wakfocus_core::config::{
    ConfigPaths, ConfigStore, KikimeterConfig, NotificationPosition, Theme, UserConfig,
    WindowPosition,
};
use wakfocus_core::events::{DetectionSnapshot, RuntimeSnapshot, TurnEvent, WindowSnapshot};
use wakfocus_core::platform::{
    CaptureRegion, FrameBuffer, PermissionState, Platform, Rect, WindowHandle, WindowInfo,
};
use wakfocus_core::rules;
use wakfocus_core::runtime::{FocusRuntime, FocusRuntimeHandle};
use wakfocus_core::telemetry;

#[cfg(windows)]
type PlatformImpl = wakfocus_platform_win::WindowsPlatform;
#[cfg(target_os = "macos")]
type PlatformImpl = wakfocus_platform_mac::MacPlatform;
#[cfg(target_os = "macos")]
use wakfocus_platform_mac::{ensure_accessibility_permission, ensure_screen_capture_permission};

type SharedPlatform = Arc<dyn Platform + 'static>;

struct AppState {
    config: Arc<ConfigStore>,
    runtime: Arc<FocusRuntimeHandle>,
    platform: SharedPlatform,
    audio: AudioController,
    aux_visible: Arc<AtomicBool>,
    last_focused: Arc<RwLock<Option<WindowHandle>>>,
    combat: Arc<RwLock<CombatRuntime>>,
    combat_watcher: Arc<Mutex<Option<RecommendedWatcher>>>,
}

struct CombatRuntime {
    meter: CombatMeter,
    tailer: Option<LogTailer>,
    log_path: Option<PathBuf>,
    error: Option<String>,
    history: Option<CharacterHistoryStore>,
    history_error: Option<String>,
    pending_history: VecDeque<EncounterSnapshot>,
    pending_detected_players: BTreeMap<String, PlayerStats>,
    active_character: Option<String>,
}

impl CombatRuntime {
    fn new(history_path: PathBuf) -> Self {
        let (history, history_error) = match CharacterHistoryStore::open(history_path) {
            Ok(history) => (Some(history), None),
            Err(error) => (
                None,
                Some(format!("Unable to load Kikimeter history: {error}")),
            ),
        };
        Self {
            meter: CombatMeter::default(),
            tailer: None,
            log_path: None,
            error: None,
            history,
            history_error,
            pending_history: VecDeque::new(),
            pending_detected_players: BTreeMap::new(),
            active_character: None,
        }
    }
}

#[derive(Clone)]
struct AudioController {
    tx: Sender<AudioCommand>,
}

enum AudioCommand {
    Play,
}

impl AudioController {
    fn spawn(paths: ConfigPaths) -> Self {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let engine = match AudioEngine::new() {
                Ok(engine) => Some(engine),
                Err(err) => {
                    tracing::warn!(%err, "Audio engine disabled");
                    None
                }
            };

            while let Ok(cmd) = rx.recv() {
                match cmd {
                    AudioCommand::Play => {
                        if let Some(engine) = engine.as_ref() {
                            if let Err(err) = engine.play_notification(&paths) {
                                tracing::warn!(%err, "audio playback failed");
                            }
                        }
                    }
                }
            }
        });

        Self { tx }
    }

    fn play(&self) {
        let _ = self.tx.send(AudioCommand::Play);
    }
}

#[derive(Serialize)]
struct InitialState {
    config: UserConfig,
    runtime: FrontendRuntimeSnapshot,
    logs: Vec<String>,
    aux_visible: bool,
}

#[derive(Serialize)]
struct RuntimeBroadcast {
    runtime: FrontendRuntimeSnapshot,
    logs: Vec<String>,
}

#[derive(Serialize, Clone)]
struct FrontendRuntimeSnapshot {
    permission: PermissionState,
    windows: Vec<FrontendWindowSnapshot>,
}

#[derive(Serialize, Clone)]
struct FrontendWindowSnapshot {
    handle: u64,
    title: String,
    character_name: String,
    is_player_turn: bool,
    last_update: String,
    detection: DetectionSnapshot,
}

#[derive(Serialize)]
struct TurnEventPayload {
    kind: &'static str,
    character_name: Option<String>,
    timestamp: String,
    window_handle: Option<u64>,
    window_title: Option<String>,
    permission: Option<PermissionState>,
}

#[derive(Serialize)]
struct NotificationPayload {
    message: String,
    event_type: &'static str,
    character_name: Option<String>,
    window_handle: Option<u64>,
    position: NotificationPosition,
    duration_ms: u64,
}

#[derive(Serialize)]
struct StatusPayload {
    message: String,
    severity: &'static str,
}

#[derive(Serialize, Clone)]
struct KikimeterStatePayload {
    config: KikimeterConfig,
    snapshot: EncounterSnapshot,
    history: CharacterHistorySnapshot,
    active_character: Option<String>,
    log_path: Option<String>,
    log_healthy: bool,
    error: Option<String>,
    history_error: Option<String>,
}

#[derive(Serialize, Clone)]
struct KikimeterLivePayload {
    snapshot: EncounterSnapshot,
    active_character: Option<String>,
    log_healthy: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct CalibrationWindow {
    handle: u64,
    title: String,
    bounds: Rect,
}

#[derive(Serialize)]
struct CalibrationContext {
    window: CalibrationWindow,
    pass_region: CaptureRegion,
    pass_custom_region: Option<CaptureRegion>,
    name_region: CaptureRegion,
    name_custom_region: Option<CaptureRegion>,
    timeline_region: CaptureRegion,
    timeline_custom_region: Option<CaptureRegion>,
    pa_pm_region: CaptureRegion,
    pa_pm_custom_region: Option<CaptureRegion>,
}

#[derive(Serialize)]
struct RegionCapture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--check-permission") {
        let platform: SharedPlatform = Arc::new(PlatformImpl::new());
        println!("Permission state: {:?}", platform.permission_state());
        return;
    }

    // Guard against devserver URLs leaking into release runs (blank window if localhost:1420 is down).
    std::env::remove_var("TAURI_DEV_SERVER_URL");
    std::env::remove_var("TAURI_DEVSERVER_URL");

    let platform: SharedPlatform = Arc::new(PlatformImpl::new());
    let config = Arc::new(ConfigStore::load().expect("Failed to load config"));
    let kikimeter_config = config.snapshot().kikimeter;
    if kikimeter_config.enabled && kikimeter_config.log_path.is_none() {
        if let Some(log_path) = discover_log_file() {
            tracing::info!(path = %log_path.display(), "discovered Wakfu combat log");
            config.set_kikimeter_log_path(Some(log_path));
        }
    }
    let initial_aux_visible = config.snapshot().aux_window.visible;
    let runtime = Arc::new(FocusRuntime::spawn(
        Arc::clone(&platform),
        Arc::clone(&config),
    ));
    let audio = AudioController::spawn(config.paths().clone());

    let aux_visible = Arc::new(AtomicBool::new(initial_aux_visible));
    let last_focused = Arc::new(RwLock::new(None));
    let history_path = config.paths().base_dir.join("kikimeter-history.json");
    let combat = Arc::new(RwLock::new(CombatRuntime::new(history_path)));
    let combat_watcher = Arc::new(Mutex::new(None));
    let config_for_window_events = Arc::clone(&config);
    let windows_initialized = Arc::new(AtomicBool::new(false));
    let windows_initialized_for_events = Arc::clone(&windows_initialized);
    let windows_initialized_for_setup = Arc::clone(&windows_initialized);

    tauri::Builder::default()
        .manage(AppState {
            config: Arc::clone(&config),
            runtime: Arc::clone(&runtime),
            platform: Arc::clone(&platform),
            audio: audio.clone(),
            aux_visible: Arc::clone(&aux_visible),
            last_focused: Arc::clone(&last_focused),
            combat: Arc::clone(&combat),
            combat_watcher: Arc::clone(&combat_watcher),
        })
        .on_window_event(move |event| {
            if !windows_initialized_for_events.load(Ordering::Acquire) {
                return;
            }
            if event.window().label() == "notify" {
                if let WindowEvent::Moved(position) = event.event() {
                    config_for_window_events.set_aux_window_position(Some(WindowPosition {
                        x: position.x,
                        y: position.y,
                    }));
                }
            } else if event.window().label() == "kikimeter" {
                match event.event() {
                    WindowEvent::Moved(position) => {
                        config_for_window_events.set_kikimeter_position(Some(WindowPosition {
                            x: position.x,
                            y: position.y,
                        }));
                        if config_for_window_events.snapshot().kikimeter.click_through {
                            position_kikimeter_handle(&event.window().app_handle());
                        }
                    }
                    WindowEvent::Resized(_)
                        if config_for_window_events.snapshot().kikimeter.click_through =>
                    {
                        position_kikimeter_handle(&event.window().app_handle());
                    }
                    _ => {}
                }
            } else if event.window().label() == "kikimeter-handle" {
                if let WindowEvent::Moved(position) = event.event() {
                    move_kikimeter_from_handle(&event.window().app_handle(), *position);
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle();
            start_runtime_tasks(handle.clone());
            let state = handle.state::<AppState>();
            let snapshot = state.config.snapshot();
            for label in ["kikimeter", "kikimeter-handle"] {
                if let Some(window) = handle.get_window(label) {
                    if let Err(error) = configure_overlay_space_behavior(&window) {
                        tracing::warn!(%error, %label, "failed to configure overlay workspace behavior");
                    }
                }
            }
            apply_overlay_position(&handle, &snapshot);
            sync_aux_window_visibility(&handle, snapshot.aux_window.visible, &state.aux_visible);
            sync_kikimeter_window(&handle, &snapshot.kikimeter);
            configure_kikimeter_watcher(&handle);
            windows_initialized_for_setup.store(true, Ordering::Release);

            // Trace loaded URLs for debugging blank windows / devserver leaks.
            if let Some(window) = handle.get_window("main") {
                let url = window.url();
                tracing::info!(%url, "main window url");
            } else {
                tracing::warn!("main window missing during setup");
            }
            if let Some(window) = handle.get_window("notify") {
                let url = window.url();
                tracing::info!(%url, "notify window url");
            } else {
                tracing::warn!("notify window missing during setup");
            }

            // Trace the resolved page URL inside the webview; helps diagnose blank windows.
            if let Some(window) = handle.get_window("main") {
                let _ = window.eval(
                    "console.log('[Tauri bootstrap][main]', { href: window.location.href, origin: window.location.origin });",
                );
            }
            if let Some(window) = handle.get_window("notify") {
                let _ = window.eval(
                    "console.log('[Tauri bootstrap][notify]', { href: window.location.href, origin: window.location.origin });",
                );
            }

            if std::env::var("TAURI_DEVTOOLS").is_ok() {
                if let Some(window) = handle.get_window("main") {
                    let _ = window.open_devtools();
                }
                if let Some(window) = handle.get_window("notify") {
                    let _ = window.open_devtools();
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            get_calibration_context,
            capture_calibration_region,
            save_pass_region,
            save_player_name_region,
            save_timeline_region,
            save_pa_pm_region,
            set_match_threshold,
            set_pass_detection_enabled,
            set_scan_interval,
            set_ocr_sample_interval,
            set_ocr_confirmations,
            set_template_size,
            set_ocr_enabled,
            set_show_pass_preview,
            set_show_pass_similarity,
            set_show_check_flash,
            set_show_fight_flag,
            set_show_pass_flag,
            set_show_name_ocr,
            set_show_ocr_debug,
            save_profile,
            load_profile,
            delete_profile,
            focus_next_window,
            toggle_focus,
            toggle_notify,
            toggle_notify_end,
            toggle_sound,
            set_notification_position,
            set_theme,
            focus_window,
            copy_sound_file,
            open_permission_settings,
            set_aux_window_visible,
            get_kikimeter_state,
            set_kikimeter_visible,
            set_kikimeter_log_path,
            set_kikimeter_opacity,
            set_kikimeter_scale,
            set_kikimeter_click_through,
            set_kikimeter_always_on_top,
            set_kikimeter_metric,
            pause_kikimeter,
            reset_kikimeter,
            set_kikimeter_character_class,
            reset_kikimeter_character,
            delete_kikimeter_character,
            nudge_kikimeter,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WakFocus");
}

fn start_runtime_tasks(handle: AppHandle) {
    let state = handle.state::<AppState>();
    let runtime_events = Arc::clone(&state.runtime);
    let runtime_snapshots = Arc::clone(&state.runtime);
    let runtime_foreground = Arc::clone(&state.runtime);
    let config = Arc::clone(&state.config);
    let platform = Arc::clone(&state.platform);
    let last_focused = Arc::clone(&state.last_focused);
    let audio = state.audio.clone();

    let turn_handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let mut rx = runtime_events.subscribe();
        loop {
            match rx.recv().await {
                Ok(event) => {
                    let payload = serialize_turn_event(&event);
                    let _ = turn_handle.emit_to("main", "turn_event", &payload);
                    let _ = turn_handle.emit_to("notify", "turn_event", &payload);
                    let current_active_character = turn_handle
                        .state::<AppState>()
                        .combat
                        .read()
                        .active_character
                        .clone();
                    let active_character = next_active_character(current_active_character, &event);
                    turn_handle
                        .state::<AppState>()
                        .combat
                        .write()
                        .active_character = active_character.clone();
                    let _ = turn_handle.emit_to(
                        "kikimeter",
                        "kikimeter_active_character",
                        &active_character,
                    );
                    process_turn_event(
                        &turn_handle,
                        &config,
                        &platform,
                        &last_focused,
                        &audio,
                        &event,
                    );
                }
                Err(broadcast::error::RecvError::Closed) => break,
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "turn events lagged");
                }
            }
        }
    });

    let snapshot_handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(750));
        loop {
            interval.tick().await;
            let payload = RuntimeBroadcast {
                runtime: serialize_runtime(runtime_snapshots.snapshot()),
                logs: telemetry::read_recent(200),
            };
            let main_result = snapshot_handle.emit_to("main", "runtime_snapshot", &payload);
            let notify_result = snapshot_handle.emit_to("notify", "runtime_snapshot", &payload);
            if main_result.is_err() && notify_result.is_err() {
                break;
            }
        }
    });

    let foreground_handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let mut was_foreground = runtime_foreground.is_wakfu_foreground();
        let mut interval = tokio::time::interval(Duration::from_millis(200));
        loop {
            interval.tick().await;
            let is_foreground = runtime_foreground.is_wakfu_foreground();
            if is_foreground == was_foreground {
                continue;
            }
            was_foreground = is_foreground;

            let state = foreground_handle.state::<AppState>();
            let config = state.config.snapshot().kikimeter;
            sync_kikimeter_window(&foreground_handle, &config);
        }
    });
}

fn process_turn_event(
    handle: &AppHandle,
    config: &Arc<ConfigStore>,
    platform: &SharedPlatform,
    last_focused: &Arc<RwLock<Option<WindowHandle>>>,
    audio: &AudioController,
    event: &TurnEvent,
) {
    let snapshot = config.snapshot();
    match event {
        TurnEvent::PlayerTurn {
            window,
            character_name,
            timestamp: _,
        } => {
            if snapshot.enable_song {
                audio.play();
            }

            if snapshot.focus_application {
                let previous = {
                    let guard = last_focused.read();
                    *guard
                };
                let needs_switch = previous.is_none() || previous != Some(window.handle);

                if needs_switch {
                    tracing::debug!(
                        handle = window.handle.0,
                        title = %window.title,
                        character = %character_name,
                        previous_focus = ?previous.as_ref().map(|h| h.0),
                        "auto focus attempt for player turn (focus main then target window)"
                    );
                    focus_main_window(handle);
                    match platform.focus_window(window.handle) {
                        Ok(_) => {
                            let mut guard = last_focused.write();
                            *guard = Some(window.handle);
                        }
                        Err(err) => {
                            tracing::warn!(%err, "auto focus failed");
                            emit_status(
                                handle,
                                &format!("Impossible de focus la fenêtre: {err}"),
                                "error",
                            );
                        }
                    }
                } else {
                    tracing::debug!(
                        handle = window.handle.0,
                        title = %window.title,
                        "auto focus skipped (already focused)"
                    );
                }
            }
        }
        TurnEvent::EndTurn {
            character_name,
            window,
            timestamp: _,
        } => {
            if snapshot.notify_user_end_turn {
                emit_overlay_notification(
                    handle,
                    NotificationPayload {
                        message: format!("C'est la fin du tour de {character_name}"),
                        event_type: "end_turn",
                        character_name: Some(character_name.clone()),
                        window_handle: Some(window.handle.0),
                        position: snapshot.notification_position,
                        duration_ms: 5_000,
                    },
                    &snapshot,
                );
            }
        }
        TurnEvent::PermissionRequired(state) => {
            let message = match state {
                PermissionState::ScreenRecordingRequired => {
                    "Autorisez WakFocus dans Confidentialité > Enregistrement de l'écran."
                        .to_string()
                }
                PermissionState::AccessibilityRequired => {
                    "Autorisez WakFocus dans Confidentialité > Accessibilité.".to_string()
                }
                PermissionState::Unknown | PermissionState::Granted => {
                    "Autorisez WakFocus dans Confidentialité > Enregistrement de l'écran et Accessibilité."
                        .to_string()
                }
            };

            emit_status(handle, &message, "warning");
        }
        TurnEvent::PermissionRestored => {
            emit_status(handle, "Permissions restaurées.", "success");
        }
    }
}

fn next_active_character(current: Option<String>, event: &TurnEvent) -> Option<String> {
    match event {
        TurnEvent::PlayerTurn { character_name, .. } => Some(character_name.clone()),
        TurnEvent::EndTurn { character_name, .. }
            if current.as_deref() == Some(character_name.as_str()) =>
        {
            None
        }
        TurnEvent::EndTurn { .. }
        | TurnEvent::PermissionRequired(_)
        | TurnEvent::PermissionRestored => current,
    }
}

fn serialize_turn_event(event: &TurnEvent) -> TurnEventPayload {
    match event {
        TurnEvent::PlayerTurn {
            window,
            character_name,
            timestamp,
        } => TurnEventPayload {
            kind: "player_turn",
            character_name: Some(character_name.clone()),
            timestamp: timestamp.to_rfc3339(),
            window_handle: Some(window.handle.0),
            window_title: Some(window.title.clone()),
            permission: None,
        },
        TurnEvent::EndTurn {
            window,
            character_name,
            timestamp,
        } => TurnEventPayload {
            kind: "end_turn",
            character_name: Some(character_name.clone()),
            timestamp: timestamp.to_rfc3339(),
            window_handle: Some(window.handle.0),
            window_title: Some(window.title.clone()),
            permission: None,
        },
        TurnEvent::PermissionRequired(state) => TurnEventPayload {
            kind: "permission_required",
            character_name: None,
            timestamp: Utc::now().to_rfc3339(),
            window_handle: None,
            window_title: None,
            permission: Some(*state),
        },
        TurnEvent::PermissionRestored => TurnEventPayload {
            kind: "permission_restored",
            character_name: None,
            timestamp: Utc::now().to_rfc3339(),
            window_handle: None,
            window_title: None,
            permission: Some(PermissionState::Granted),
        },
    }
}

fn emit_overlay_notification(
    handle: &AppHandle,
    payload: NotificationPayload,
    config: &UserConfig,
) {
    apply_overlay_position(handle, config);
    let _ = handle.emit_to("notify", "overlay_show", &payload);
}

fn emit_status(handle: &AppHandle, message: &str, severity: &'static str) {
    let _ = handle.emit_all(
        "status_message",
        &StatusPayload {
            message: message.to_string(),
            severity,
        },
    );
}

fn apply_overlay_position(app: &AppHandle, config: &UserConfig) {
    if let Some(window) = app.get_window("notify") {
        if let Some(position) = config.aux_window.position {
            let _ = window.set_position(tauri::Position::Physical(PhysicalPosition {
                x: position.x,
                y: position.y,
            }));
            return;
        }

        if let (Ok(size), Ok(Some(monitor))) = (window.outer_size(), window.current_monitor()) {
            let monitor_size = monitor.size();
            let (x, y) = compute_overlay_position(
                config.notification_position,
                monitor_size.width as i32,
                monitor_size.height as i32,
                size.width as i32,
                size.height as i32,
            );
            let _ = window.set_position(tauri::Position::Physical(PhysicalPosition { x, y }));
        }
    }
}

fn kikimeter_payload(config: &KikimeterConfig, runtime: &CombatRuntime) -> KikimeterStatePayload {
    let log_healthy =
        runtime.log_path.as_ref().is_some_and(|path| path.is_file()) && runtime.error.is_none();
    KikimeterStatePayload {
        config: config.clone(),
        snapshot: runtime.meter.snapshot(),
        history: runtime
            .history
            .as_ref()
            .map(CharacterHistoryStore::snapshot)
            .unwrap_or_default(),
        active_character: runtime.active_character.clone(),
        log_path: runtime
            .log_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        log_healthy,
        error: runtime.error.clone(),
        history_error: runtime.history_error.clone(),
    }
}

fn kikimeter_live_payload(runtime: &CombatRuntime) -> KikimeterLivePayload {
    KikimeterLivePayload {
        snapshot: runtime.meter.snapshot(),
        active_character: runtime.active_character.clone(),
        log_healthy: runtime.log_path.as_ref().is_some_and(|path| path.is_file())
            && runtime.error.is_none(),
        error: runtime.error.clone(),
    }
}

fn persist_completed_encounters(runtime: &mut CombatRuntime) -> Result<(), String> {
    while let Some(encounter) = runtime.meter.take_completed_encounter() {
        runtime.pending_history.push_back(encounter);
    }

    if runtime.pending_history.is_empty() {
        return Ok(());
    }
    let Some(history) = runtime.history.as_mut() else {
        return Err("Kikimeter history is unavailable".to_string());
    };
    while let Some(encounter) = runtime.pending_history.front() {
        history
            .record_completed_encounter(encounter)
            .map_err(|error| format!("Unable to save Kikimeter history: {error}"))?;
        runtime.pending_history.pop_front();
    }
    Ok(())
}

fn persist_detected_characters(runtime: &mut CombatRuntime) -> Result<(), String> {
    if runtime.pending_detected_players.is_empty() {
        return Ok(());
    }
    let Some(history) = runtime.history.as_mut() else {
        return Err("Kikimeter history is unavailable".to_string());
    };
    let players = runtime
        .pending_detected_players
        .values()
        .cloned()
        .collect::<Vec<_>>();
    history
        .observe_players(&players)
        .map_err(|error| format!("Impossible d'enregistrer les personnages détectés : {error}"))?;
    runtime.pending_detected_players.clear();
    Ok(())
}

fn queue_detected_characters(runtime: &mut CombatRuntime) {
    for player in runtime.meter.take_observed_players() {
        runtime
            .pending_detected_players
            .insert(player.name.trim().to_lowercase(), player);
    }
}

fn forget_pending_detected_character(runtime: &mut CombatRuntime, name: &str) {
    runtime
        .pending_detected_players
        .remove(&name.trim().to_lowercase());
}

fn reset_character_history(runtime: &mut CombatRuntime, name: &str) -> Result<bool, String> {
    persist_completed_encounters(runtime)?;
    runtime
        .history
        .as_mut()
        .ok_or_else(|| "Kikimeter history is unavailable".to_string())?
        .reset_character(name)
        .map_err(|error| error.to_string())
}

fn delete_character_history(runtime: &mut CombatRuntime, name: &str) -> Result<bool, String> {
    persist_completed_encounters(runtime)?;
    let deleted = runtime
        .history
        .as_mut()
        .ok_or_else(|| "Kikimeter history is unavailable".to_string())?
        .delete_character(name)
        .map_err(|error| error.to_string())?;
    if deleted {
        forget_pending_detected_character(runtime, name);
    }
    Ok(deleted)
}

fn persist_kikimeter_history(runtime: &mut CombatRuntime) {
    let open_error = runtime
        .history
        .is_none()
        .then(|| runtime.history_error.clone())
        .flatten();
    let completion_error = persist_completed_encounters(runtime).err();
    let detection_error = persist_detected_characters(runtime).err();
    runtime.history_error = open_error.or(completion_error).or(detection_error);
}

fn kikimeter_event_matches(event: &NotifyEvent, log_path: &Path) -> bool {
    !matches!(event.kind, NotifyEventKind::Access(_))
        && event
            .paths
            .iter()
            .any(|path| path == log_path || log_path.parent().is_some_and(|parent| path == parent))
}

fn should_process_kikimeter_log(enabled: bool) -> bool {
    enabled
}

fn handle_kikimeter_log_event(
    app: &AppHandle,
    config: &Arc<ConfigStore>,
    combat: &Arc<RwLock<CombatRuntime>>,
    watched_path: &Path,
    event: notify::Result<NotifyEvent>,
) {
    let meter_config = config.snapshot().kikimeter;
    if !should_process_kikimeter_log(meter_config.enabled)
        || meter_config.log_path.as_deref() != Some(watched_path)
    {
        return;
    }

    let (live_payload, main_payload) = match event {
        Ok(event) if kikimeter_event_matches(&event, watched_path) => {
            let mut runtime = combat.write();
            let previous_error = runtime.error.clone();
            let previous_history_error = runtime.history_error.clone();
            let previous_history_revision = runtime
                .history
                .as_ref()
                .map(CharacterHistoryStore::revision);
            let Some(tailer) = runtime.tailer.as_mut() else {
                return;
            };
            match tailer.read_bounded_available() {
                Ok(batch) => {
                    runtime.error = None;
                    if batch.lines.is_empty()
                        && !batch.dropped_data
                        && previous_error.is_none()
                        && runtime.pending_history.is_empty()
                        && runtime.pending_detected_players.is_empty()
                        && runtime.history_error.is_none()
                    {
                        return;
                    }
                    for line in batch.lines {
                        runtime.meter.process_line(&line);
                    }
                    queue_detected_characters(&mut runtime);
                    if batch.dropped_data {
                        runtime.meter.mark_partial();
                        runtime.error = Some(
                            "Le journal Wakfu a dépassé la limite de lecture sûre ; tout combat interrompu par les données ignorées ne sera pas archivé"
                                .to_string(),
                        );
                    }
                    persist_kikimeter_history(&mut runtime);
                }
                Err(error) => {
                    runtime.error = Some(format!("Unable to follow Wakfu log: {error}"));
                }
            }
            let history_changed = previous_history_revision
                != runtime
                    .history
                    .as_ref()
                    .map(CharacterHistoryStore::revision);
            let health_changed =
                previous_error != runtime.error || previous_history_error != runtime.history_error;
            let notify_main = history_changed || health_changed;
            (
                kikimeter_live_payload(&runtime),
                notify_main.then(|| kikimeter_payload(&meter_config, &runtime)),
            )
        }
        Ok(_) => return,
        Err(error) => {
            let mut runtime = combat.write();
            runtime.error = Some(format!("Unable to watch Wakfu log: {error}"));
            (
                kikimeter_live_payload(&runtime),
                Some(kikimeter_payload(&meter_config, &runtime)),
            )
        }
    };

    if meter_config.visible {
        let _ = app.emit_to("kikimeter", "kikimeter_snapshot", &live_payload);
    }
    if let Some(payload) = main_payload {
        let _ = app.emit_to("main", "kikimeter_snapshot", &payload);
    }
}

fn open_kikimeter_tailer(
    runtime: &mut CombatRuntime,
    log_path: &Path,
) -> Result<LogTailer, String> {
    let (tailer, recovered_lines) =
        LogTailer::tail_current_encounter(log_path).map_err(|error| error.to_string())?;
    if !recovered_lines.is_empty() {
        for line in recovered_lines {
            runtime.meter.process_line(&line);
        }
        runtime.meter.mark_partial();
        queue_detected_characters(runtime);
        persist_kikimeter_history(runtime);
    }
    Ok(tailer)
}

fn configure_kikimeter_watcher(app: &AppHandle) {
    let state = app.state::<AppState>();
    let meter_config = state.config.snapshot().kikimeter;

    if !meter_config.enabled {
        state.combat_watcher.lock().take();
        state.combat.write().tailer = None;
        return;
    }

    let Some(log_path) = meter_config.log_path.clone().or_else(discover_log_file) else {
        state.combat_watcher.lock().take();
        let mut runtime = state.combat.write();
        runtime.log_path = None;
        runtime.tailer = None;
        runtime.error = Some("Unable to locate the Wakfu combat log".to_string());
        return;
    };
    if meter_config.log_path.is_none() {
        state.config.set_kikimeter_log_path(Some(log_path.clone()));
    }
    let Some(parent) = log_path.parent().map(PathBuf::from) else {
        state.combat_watcher.lock().take();
        let mut runtime = state.combat.write();
        runtime.log_path = Some(log_path);
        runtime.tailer = None;
        runtime.error = Some("Wakfu combat log has no parent directory".to_string());
        return;
    };

    {
        let mut runtime = state.combat.write();
        let path_changed = runtime.log_path.as_ref() != Some(&log_path);
        runtime.log_path = Some(log_path.clone());
        runtime.error = None;
        if path_changed {
            runtime.meter.reset();
        }
        runtime.tailer = match open_kikimeter_tailer(&mut runtime, &log_path) {
            Ok(tailer) => Some(tailer),
            Err(error) => {
                runtime.error = Some(format!("Unable to read Wakfu log: {error}"));
                None
            }
        };
    }

    let event_app = app.clone();
    let event_config = Arc::clone(&state.config);
    let event_combat = Arc::clone(&state.combat);
    let event_path = log_path.clone();
    let watcher = Watcher::new(
        move |event| {
            handle_kikimeter_log_event(
                &event_app,
                &event_config,
                &event_combat,
                &event_path,
                event,
            );
        },
        NotifyConfig::default(),
    )
    .and_then(|mut watcher: RecommendedWatcher| {
        watcher.watch(&parent, RecursiveMode::NonRecursive)?;
        watcher.watch(&log_path, RecursiveMode::NonRecursive)?;
        Ok(watcher)
    });

    match watcher {
        Ok(watcher) => {
            *state.combat_watcher.lock() = Some(watcher);
        }
        Err(error) => {
            state.combat_watcher.lock().take();
            let mut runtime = state.combat.write();
            runtime.tailer = None;
            runtime.error = Some(format!("Unable to watch Wakfu log: {error}"));
        }
    }
}

#[cfg(target_os = "macos")]
fn configure_overlay_space_behavior(window: &tauri::Window) -> Result<(), String> {
    use cocoa::appkit::{NSWindow, NSWindowCollectionBehavior};

    let ns_window = window.ns_window().map_err(|error| error.to_string())? as cocoa::base::id;
    unsafe {
        let behavior = ns_window.collectionBehavior()
            | NSWindowCollectionBehavior::NSWindowCollectionBehaviorCanJoinAllSpaces
            | NSWindowCollectionBehavior::NSWindowCollectionBehaviorFullScreenAuxiliary;
        ns_window.setCollectionBehavior_(behavior);
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn configure_overlay_space_behavior(_window: &tauri::Window) -> Result<(), String> {
    Ok(())
}

fn sync_kikimeter_window(app: &AppHandle, config: &KikimeterConfig) {
    let scale = f64::from(config.scale) / 100.0;
    let state = app.state::<AppState>();
    let visible = kikimeter_should_be_visible(config.visible, state.runtime.is_wakfu_foreground());
    if let Some(window) = app.get_window("kikimeter") {
        let _ = window.set_size(LogicalSize::new(420.0 * scale, 260.0 * scale));
        if let Some(position) = config.position {
            let desired = PhysicalPosition::new(position.x, position.y);
            let recovered = recover_kikimeter_position(
                desired,
                window.outer_size().unwrap_or_default(),
                &monitor_bounds(&window),
            );
            let _ = window.set_position(recovered);
            if recovered != desired {
                state.config.set_kikimeter_position(Some(WindowPosition {
                    x: recovered.x,
                    y: recovered.y,
                }));
            }
        }
        let _ = window.set_always_on_top(config.always_on_top);
        let _ = window.set_ignore_cursor_events(config.click_through);
        if visible {
            let _ = window.show();
        } else {
            let _ = window.hide();
        }
    }

    if let Some(handle) = app.get_window("kikimeter-handle") {
        let _ = handle.set_always_on_top(config.always_on_top);
        if visible && config.click_through {
            position_kikimeter_handle(app);
            let _ = handle.show();
        } else {
            let _ = handle.hide();
        }
    }
}

fn kikimeter_should_be_visible(user_visible: bool, wakfu_foreground: bool) -> bool {
    user_visible && wakfu_foreground
}

fn expected_kikimeter_handle_position(
    meter_position: PhysicalPosition<i32>,
    meter_size: PhysicalSize<u32>,
    handle_size: PhysicalSize<u32>,
    scale: f64,
) -> PhysicalPosition<i32> {
    PhysicalPosition::new(
        meter_position.x + (meter_size.width as i32 - handle_size.width as i32) / 2,
        meter_position.y + (6.0 * scale).round() as i32,
    )
}

fn kikimeter_position_from_handle(
    handle_position: PhysicalPosition<i32>,
    meter_size: PhysicalSize<u32>,
    handle_size: PhysicalSize<u32>,
    scale: f64,
) -> PhysicalPosition<i32> {
    PhysicalPosition::new(
        handle_position.x - (meter_size.width as i32 - handle_size.width as i32) / 2,
        handle_position.y - (6.0 * scale).round() as i32,
    )
}

fn translated_kikimeter_position(
    position: PhysicalPosition<i32>,
    delta_x: i32,
    delta_y: i32,
) -> PhysicalPosition<i32> {
    PhysicalPosition::new(position.x + delta_x, position.y + delta_y)
}

fn monitor_bounds(window: &tauri::Window) -> Vec<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    window
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|monitor| (*monitor.position(), *monitor.size()))
        .collect()
}

fn recover_kikimeter_position(
    position: PhysicalPosition<i32>,
    window_size: PhysicalSize<u32>,
    monitors: &[(PhysicalPosition<i32>, PhysicalSize<u32>)],
) -> PhysicalPosition<i32> {
    let Some((monitor_position, monitor_size)) =
        monitors
            .iter()
            .min_by_key(|(monitor_position, monitor_size)| {
                let x = i64::from(position.x);
                let y = i64::from(position.y);
                let left = i64::from(monitor_position.x);
                let top = i64::from(monitor_position.y);
                let right = left + i64::from(monitor_size.width.saturating_sub(1));
                let bottom = top + i64::from(monitor_size.height.saturating_sub(1));
                let dx = if x < left {
                    left - x
                } else if x > right {
                    x - right
                } else {
                    0
                };
                let dy = if y < top {
                    top - y
                } else if y > bottom {
                    y - bottom
                } else {
                    0
                };
                dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
            })
    else {
        return position;
    };

    let left = i64::from(monitor_position.x);
    let top = i64::from(monitor_position.y);
    let right = (left + i64::from(monitor_size.width) - i64::from(window_size.width)).max(left);
    let bottom = (top + i64::from(monitor_size.height) - i64::from(window_size.height)).max(top);
    PhysicalPosition::new(
        i64::from(position.x).clamp(left, right) as i32,
        i64::from(position.y).clamp(top, bottom) as i32,
    )
}

fn position_kikimeter_handle(app: &AppHandle) {
    let Some(meter) = app.get_window("kikimeter") else {
        return;
    };
    let Some(handle) = app.get_window("kikimeter-handle") else {
        return;
    };
    let (Ok(meter_position), Ok(meter_size), Ok(handle_size)) = (
        meter.outer_position(),
        meter.outer_size(),
        handle.outer_size(),
    ) else {
        return;
    };
    let scale = meter.scale_factor().unwrap_or(1.0);
    let position =
        expected_kikimeter_handle_position(meter_position, meter_size, handle_size, scale);
    if handle.outer_position().ok() != Some(position) {
        let _ = handle.set_position(position);
    }
}

fn move_kikimeter_from_handle(app: &AppHandle, handle_position: PhysicalPosition<i32>) {
    let state = app.state::<AppState>();
    if !state.config.snapshot().kikimeter.click_through {
        return;
    }
    let Some(meter) = app.get_window("kikimeter") else {
        return;
    };
    let Some(handle) = app.get_window("kikimeter-handle") else {
        return;
    };
    let (Ok(meter_position), Ok(meter_size), Ok(handle_size)) = (
        meter.outer_position(),
        meter.outer_size(),
        handle.outer_size(),
    ) else {
        return;
    };
    let scale = meter.scale_factor().unwrap_or(1.0);
    let expected =
        expected_kikimeter_handle_position(meter_position, meter_size, handle_size, scale);
    if handle_position == expected {
        return;
    }
    let position = kikimeter_position_from_handle(handle_position, meter_size, handle_size, scale);
    if position == meter_position {
        return;
    }
    let _ = meter.set_position(position);
    state.config.set_kikimeter_position(Some(WindowPosition {
        x: position.x,
        y: position.y,
    }));
}

fn compute_overlay_position(
    position: NotificationPosition,
    screen_width: i32,
    screen_height: i32,
    window_width: i32,
    window_height: i32,
) -> (i32, i32) {
    let margin = 32;
    let center_x = (screen_width - window_width) / 2;
    let center_y = (screen_height - window_height) / 2;

    match position {
        NotificationPosition::TopLeft => (margin, margin),
        NotificationPosition::Top => (center_x, margin),
        NotificationPosition::TopRight => (screen_width - window_width - margin, margin),
        NotificationPosition::Center => (center_x, center_y),
        NotificationPosition::BottomLeft => (margin, screen_height - window_height - margin),
        NotificationPosition::Bottom => (center_x, screen_height - window_height - margin),
        NotificationPosition::BottomRight => (
            screen_width - window_width - margin,
            screen_height - window_height - margin,
        ),
    }
}

fn frame_to_rgba(frame: FrameBuffer) -> RegionCapture {
    let expected = frame.width as usize * frame.height as usize * 4;
    let mut packed = Vec::with_capacity(expected);
    let row_bytes = frame.width as usize * 4;
    let height = frame.height as usize;
    let stride = if height > 0 {
        frame.pixels.len() / height
    } else {
        row_bytes
    };

    for row in 0..height {
        let start = row * stride;
        if start >= frame.pixels.len() {
            break;
        }
        let end = (start + stride).min(frame.pixels.len());
        let slice = &frame.pixels[start..end];
        if slice.len() >= row_bytes {
            packed.extend_from_slice(&slice[..row_bytes]);
        } else {
            packed.extend_from_slice(slice);
            packed.resize(packed.len() + (row_bytes - slice.len()), 0);
        }
    }

    packed.resize(expected, 0);

    for chunk in packed.chunks_exact_mut(4) {
        chunk.swap(0, 2);
        chunk[3] = 255;
    }
    RegionCapture {
        width: frame.width,
        height: frame.height,
        rgba: packed,
    }
}

fn resolved_pass_region(
    bounds: &Rect,
    config: &UserConfig,
) -> (CaptureRegion, Option<CaptureRegion>) {
    let custom = config
        .detection
        .pass_region
        .map(|region| region.clamp(bounds));
    let active = custom.unwrap_or_else(|| rules::pass_region(bounds).clamp(bounds));
    (active, custom)
}

fn resolved_player_name_region(
    bounds: &Rect,
    config: &UserConfig,
) -> (CaptureRegion, Option<CaptureRegion>) {
    let custom = config
        .detection
        .player_name_region
        .map(|region| region.clamp(bounds));
    let active = custom.unwrap_or_else(|| rules::player_name_region(bounds).clamp(bounds));
    (active, custom)
}

fn resolved_timeline_region(
    bounds: &Rect,
    config: &UserConfig,
) -> (CaptureRegion, Option<CaptureRegion>) {
    let custom = config
        .detection
        .timeline_region
        .map(|region| region.clamp(bounds));
    let active = custom.unwrap_or_else(|| rules::timeline_region(bounds).clamp(bounds));
    (active, custom)
}

fn resolved_pa_pm_region(
    bounds: &Rect,
    config: &UserConfig,
) -> (CaptureRegion, Option<CaptureRegion>) {
    let custom = config
        .detection
        .pa_pm_region
        .map(|region| region.clamp(bounds));
    let active = custom.unwrap_or_else(|| rules::pa_pm_region(bounds).clamp(bounds));
    (active, custom)
}

fn select_wakfu_window(
    platform: &SharedPlatform,
    preferred: Option<u64>,
) -> Result<WindowInfo, String> {
    let windows = platform
        .enumerate_windows()
        .map_err(|err| err.to_string())?;
    if windows.is_empty() {
        return Err("Aucune fenêtre détectée".into());
    }

    let candidates: Vec<WindowInfo> = windows
        .iter()
        .filter(|win| {
            let t = win.title.to_lowercase();
            !(t.contains("wakfocus") || t.contains("calibration"))
        })
        .cloned()
        .collect();

    let mut wakfu: Vec<WindowInfo> = candidates
        .iter()
        .filter(|win| win.title.to_lowercase().contains("wakfu"))
        .cloned()
        .collect();

    if wakfu.is_empty() {
        wakfu = if candidates.is_empty() {
            windows.clone()
        } else {
            candidates
        };
    }

    choose_wakfu_window(wakfu, preferred)
}

fn choose_wakfu_window(
    mut windows: Vec<WindowInfo>,
    preferred: Option<u64>,
) -> Result<WindowInfo, String> {
    if let Some(target) = preferred {
        return windows
            .into_iter()
            .find(|window| window.handle.0 == target)
            .ok_or_else(|| "La fenêtre Wakfu calibrée n'est plus disponible.".to_string());
    }

    windows
        .drain(..)
        .next()
        .ok_or_else(|| "Aucune fenêtre Wakfu détectée".to_string())
}

fn broadcast_config(app: &AppHandle, config: &Arc<ConfigStore>) -> UserConfig {
    let snapshot = config.snapshot();
    let _ = app.emit_all("config_updated", &snapshot);
    snapshot
}

fn broadcast_kikimeter(app: &AppHandle, state: &AppState) -> KikimeterStatePayload {
    let config = state.config.snapshot().kikimeter;
    let runtime = state.combat.read();
    let payload = kikimeter_payload(&config, &runtime);
    let _ = app.emit_to("kikimeter", "kikimeter_snapshot", &payload);
    let _ = app.emit_to("main", "kikimeter_snapshot", &payload);
    payload
}

fn sync_aux_window_visibility(app: &AppHandle, visible: bool, aux_visible: &Arc<AtomicBool>) {
    aux_visible.store(visible, Ordering::SeqCst);
    if let Some(window) = app.get_window("notify") {
        if visible {
            let _ = window.show();
        } else {
            let _ = window.hide();
        }
    }
}

fn focus_auxiliary_window(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.aux_visible.load(Ordering::SeqCst) {
        return;
    }
    if let Some(window) = app.get_window("notify").or_else(|| app.get_window("main")) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn focus_main_window(app: &AppHandle) {
    if let Some(window) = app.get_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn serialize_runtime(snapshot: RuntimeSnapshot) -> FrontendRuntimeSnapshot {
    FrontendRuntimeSnapshot {
        permission: snapshot.permission,
        windows: snapshot.windows.into_iter().map(serialize_window).collect(),
    }
}

fn serialize_window(window: WindowSnapshot) -> FrontendWindowSnapshot {
    FrontendWindowSnapshot {
        handle: window.handle.0,
        title: window.title,
        character_name: window.character_name,
        is_player_turn: window.is_player_turn,
        last_update: window.last_update.to_rfc3339(),
        detection: window.detection,
    }
}

#[tauri::command]
fn get_calibration_context(state: State<'_, AppState>) -> Result<CalibrationContext, String> {
    let window = select_wakfu_window(&state.platform, None)?;
    let snapshot = state.config.snapshot();
    let (pass_region, pass_custom_region) = resolved_pass_region(&window.bounds, &snapshot);
    let (name_region, name_custom_region) = resolved_player_name_region(&window.bounds, &snapshot);
    let (timeline_region, timeline_custom_region) =
        resolved_timeline_region(&window.bounds, &snapshot);
    let (pa_pm_region, pa_pm_custom_region) = resolved_pa_pm_region(&window.bounds, &snapshot);

    Ok(CalibrationContext {
        window: CalibrationWindow {
            handle: window.handle.0,
            title: window.title,
            bounds: window.bounds,
        },
        pass_region,
        pass_custom_region,
        name_region,
        name_custom_region,
        timeline_region,
        timeline_custom_region,
        pa_pm_region,
        pa_pm_custom_region,
    })
}

#[tauri::command]
fn capture_calibration_region(
    handle: Option<u64>,
    region: CaptureRegion,
    state: State<'_, AppState>,
) -> Result<RegionCapture, String> {
    let window = select_wakfu_window(&state.platform, handle)?;
    let frame = state
        .platform
        .capture_region(window.handle, region.clamp(&window.bounds))
        .map_err(|err| err.to_string())?;
    Ok(frame_to_rgba(frame))
}

#[tauri::command]
fn save_pass_region(
    region: Option<CaptureRegion>,
    pass_colors: Option<Vec<[u8; 3]>>,
    window_handle: Option<u64>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    let (stored_region, pass_template) = if let Some(region) = region {
        let window = select_wakfu_window(&state.platform, window_handle)?;
        let clamped_region = region.clamp(&window.bounds);
        let template_size = state.config.snapshot().detection.pass_template_size;
        let pass_template = state
            .platform
            .capture_region(window.handle, clamped_region)
            .ok()
            .and_then(|frame| {
                wakfocus_core::config::PassTemplate::from_frame_with_size(&frame, template_size)
            });
        (Some(clamped_region), pass_template)
    } else {
        (None, None)
    };

    state.config.set_pass_region(stored_region);
    state.config.set_pass_colors(pass_colors.map(|colors| {
        colors
            .into_iter()
            .map(|c| wakfocus_core::config::PassColor {
                r: c[0],
                g: c[1],
                b: c[2],
            })
            .collect()
    }));
    state.config.set_pass_template(pass_template);

    let snapshot = broadcast_config(&app_handle, &state.config);
    let message = if snapshot.detection.pass_region.is_some() {
        "Région PASS enregistrée."
    } else {
        "Région PASS réinitialisée."
    };
    emit_status(&app_handle, message, "success");
    Ok(snapshot)
}

#[tauri::command]
fn save_player_name_region(
    region: Option<CaptureRegion>,
    window_handle: Option<u64>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    let stored_region = if let Some(region) = region {
        let window = select_wakfu_window(&state.platform, window_handle)?;
        Some(region.clamp(&window.bounds))
    } else {
        None
    };
    state.config.set_player_name_region(stored_region);

    let snapshot = broadcast_config(&app_handle, &state.config);
    let message = if snapshot.detection.player_name_region.is_some() {
        "Région du nom enregistrée."
    } else {
        "Région du nom réinitialisée."
    };
    emit_status(&app_handle, message, "success");
    Ok(snapshot)
}

#[tauri::command]
fn save_timeline_region(
    region: Option<CaptureRegion>,
    window_handle: Option<u64>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    let stored_region = if let Some(region) = region {
        let window = select_wakfu_window(&state.platform, window_handle)?;
        Some(region.clamp(&window.bounds))
    } else {
        None
    };
    state.config.set_timeline_region(stored_region);
    Ok(broadcast_config(&app_handle, &state.config))
}

#[tauri::command]
fn save_pa_pm_region(
    region: Option<CaptureRegion>,
    window_handle: Option<u64>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    let stored_region = if let Some(region) = region {
        let window = select_wakfu_window(&state.platform, window_handle)?;
        Some(region.clamp(&window.bounds))
    } else {
        None
    };
    state.config.set_pa_pm_region(stored_region);
    Ok(broadcast_config(&app_handle, &state.config))
}

#[tauri::command]
fn get_initial_state(state: State<'_, AppState>, app_handle: AppHandle) -> InitialState {
    let snapshot = state.config.snapshot();
    let aux_visible = snapshot.aux_window.visible;
    sync_aux_window_visibility(&app_handle, aux_visible, &state.aux_visible);
    apply_overlay_position(&app_handle, &snapshot);

    InitialState {
        config: snapshot,
        runtime: serialize_runtime(state.runtime.snapshot()),
        logs: telemetry::read_recent(200),
        aux_visible,
    }
}

#[tauri::command]
fn toggle_focus(state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.toggle_focus_application();
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn toggle_notify(state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.toggle_notify_user();
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn toggle_notify_end(state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.toggle_notify_user_end_turn();
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn toggle_sound(state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.toggle_enable_song();
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_notification_position(
    position: NotificationPosition,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_notification_position(position);
    let snapshot = broadcast_config(&app_handle, &state.config);
    apply_overlay_position(&app_handle, &snapshot);
    snapshot
}

#[tauri::command]
fn set_theme(theme: Theme, state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.set_theme(theme);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_match_threshold(
    value: f32,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_match_threshold(value);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_pass_detection_enabled(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_pass_detection_enabled(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_scan_interval(value: u64, state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.set_scan_interval_ms(value);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_ocr_sample_interval(
    value: u64,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_ocr_sample_interval_ms(value);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_ocr_confirmations(
    value: u32,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_ocr_confirmations(value);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_template_size(
    value: u32,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    let size = state.config.set_pass_template_size(value);

    // Try to regenerate template with new size using current region.
    let snapshot = state.config.snapshot();
    let window = select_wakfu_window(&state.platform, None)?;
    let (region, _) = resolved_pass_region(&window.bounds, &snapshot);
    let pass_template = state
        .platform
        .capture_region(window.handle, region)
        .ok()
        .and_then(|frame| wakfocus_core::config::PassTemplate::from_frame_with_size(&frame, size));
    state.config.set_pass_template(pass_template);

    let snapshot = broadcast_config(&app_handle, &state.config);
    emit_status(
        &app_handle,
        &format!("Taille du template PASS définie sur {size}px"),
        "success",
    );
    Ok(snapshot)
}

#[tauri::command]
fn set_ocr_enabled(enabled: bool, state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.set_ocr_enabled(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_show_pass_preview(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_show_pass_preview(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_show_pass_similarity(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_show_pass_similarity(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_show_check_flash(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_show_check_flash(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_show_fight_flag(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_show_fight_flag(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_show_pass_flag(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_show_pass_flag(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_show_name_ocr(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_show_name_ocr(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn set_show_ocr_debug(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_show_ocr_debug(enabled);
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn save_profile(
    name: String,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    if name.trim().is_empty() {
        return Err("Nom du profil requis".into());
    }
    state.config.save_detection_profile(name.clone());
    let snapshot = broadcast_config(&app_handle, &state.config);
    emit_status(
        &app_handle,
        &format!("Profil \"{}\" enregistré.", name.trim()),
        "success",
    );
    Ok(snapshot)
}

#[tauri::command]
fn load_profile(
    name: String,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    if name.trim().is_empty() {
        return Err("Nom du profil requis".into());
    }
    state
        .config
        .load_detection_profile(name.clone())
        .map_err(|err| err.to_string())?;
    let snapshot = broadcast_config(&app_handle, &state.config);
    emit_status(
        &app_handle,
        &format!("Profil \"{}\" chargé.", name.trim()),
        "success",
    );
    Ok(snapshot)
}

#[tauri::command]
fn delete_profile(
    name: String,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    if name.trim().is_empty() {
        return Err("Nom du profil requis".into());
    }
    state.config.delete_detection_profile(name.clone());
    let snapshot = broadcast_config(&app_handle, &state.config);
    emit_status(
        &app_handle,
        &format!("Profil \"{}\" supprimé.", name.trim()),
        "success",
    );
    Ok(snapshot)
}

#[tauri::command]
fn set_aux_window_visible(
    visible: bool,
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.config.set_aux_window_visible(visible);
    let snapshot = broadcast_config(&app_handle, &state.config);

    if app_handle.get_window("notify").is_none() {
        state.aux_visible.store(visible, Ordering::SeqCst);
        return Err("Fenêtre auxiliaire introuvable".into());
    }

    apply_overlay_position(&app_handle, &snapshot);
    sync_aux_window_visibility(&app_handle, visible, &state.aux_visible);
    Ok(())
}

#[tauri::command]
fn get_kikimeter_state(state: State<'_, AppState>) -> KikimeterStatePayload {
    let config = state.config.snapshot().kikimeter;
    let runtime = state.combat.read();
    kikimeter_payload(&config, &runtime)
}

#[tauri::command]
fn set_kikimeter_visible(
    visible: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> KikimeterStatePayload {
    state.config.set_kikimeter_visible(visible);
    let config = state.config.snapshot().kikimeter;
    sync_kikimeter_window(&app_handle, &config);
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn set_kikimeter_log_path(
    path: Option<String>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<KikimeterStatePayload, String> {
    let normalized = path
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    if let Some(path) = normalized.as_ref() {
        std::fs::File::open(path)
            .with_context(|| format!("Unable to read {}", path.display()))
            .map_err(|error| error.to_string())?;
    }
    state.config.set_kikimeter_log_path(normalized);
    {
        let mut runtime = state.combat.write();
        runtime.log_path = None;
        runtime.tailer = None;
        runtime.error = None;
        runtime.meter.reset();
    }
    configure_kikimeter_watcher(&app_handle);
    Ok(broadcast_kikimeter(&app_handle, &state))
}

#[tauri::command]
fn set_kikimeter_opacity(
    opacity: u8,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> KikimeterStatePayload {
    state.config.set_kikimeter_opacity(opacity);
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn set_kikimeter_scale(
    scale: u16,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> KikimeterStatePayload {
    state.config.set_kikimeter_scale(scale);
    let config = state.config.snapshot().kikimeter;
    sync_kikimeter_window(&app_handle, &config);
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn set_kikimeter_click_through(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> KikimeterStatePayload {
    state.config.set_kikimeter_click_through(enabled);
    let config = state.config.snapshot().kikimeter;
    sync_kikimeter_window(&app_handle, &config);
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn set_kikimeter_always_on_top(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> KikimeterStatePayload {
    state.config.set_kikimeter_always_on_top(enabled);
    let config = state.config.snapshot().kikimeter;
    sync_kikimeter_window(&app_handle, &config);
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn set_kikimeter_metric(
    metric: MetricKind,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> KikimeterStatePayload {
    state.config.set_kikimeter_metric(metric);
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn pause_kikimeter(
    paused: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> KikimeterStatePayload {
    state.combat.write().meter.set_paused(paused);
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn reset_kikimeter(state: State<'_, AppState>, app_handle: AppHandle) -> KikimeterStatePayload {
    state.combat.write().meter.reset();
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn set_kikimeter_character_class(
    name: String,
    breed: Option<u8>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<KikimeterStatePayload, String> {
    let mut runtime = state.combat.write();
    let history = runtime
        .history
        .as_mut()
        .ok_or_else(|| "Kikimeter history is unavailable".to_string())?;
    let updated = history
        .set_class_override(&name, breed)
        .map_err(|error| error.to_string())?;
    if !updated {
        return Err("Personnage Kikimeter introuvable ou classe invalide".to_string());
    }
    drop(runtime);
    Ok(broadcast_kikimeter(&app_handle, &state))
}

#[tauri::command]
fn reset_kikimeter_character(
    name: String,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<KikimeterStatePayload, String> {
    let mut runtime = state.combat.write();
    let updated = reset_character_history(&mut runtime, &name)?;
    if !updated {
        return Err("Personnage Kikimeter introuvable".to_string());
    }
    drop(runtime);
    Ok(broadcast_kikimeter(&app_handle, &state))
}

#[tauri::command]
fn delete_kikimeter_character(
    name: String,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<KikimeterStatePayload, String> {
    let mut runtime = state.combat.write();
    let deleted = delete_character_history(&mut runtime, &name)?;
    if !deleted {
        return Err("Personnage Kikimeter introuvable".to_string());
    }
    drop(runtime);
    Ok(broadcast_kikimeter(&app_handle, &state))
}

#[tauri::command]
fn nudge_kikimeter(
    delta_x: i32,
    delta_y: i32,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<(), String> {
    let window = app_handle
        .get_window("kikimeter")
        .ok_or_else(|| "Kikimeter window not found".to_string())?;
    let position = window.outer_position().map_err(|error| error.to_string())?;
    let monitors = monitor_bounds(&window);
    let next = recover_kikimeter_position(
        translated_kikimeter_position(position, delta_x, delta_y),
        window.outer_size().map_err(|error| error.to_string())?,
        &monitors,
    );
    window
        .set_position(next)
        .map_err(|error| error.to_string())?;

    state.config.set_kikimeter_position(Some(WindowPosition {
        x: next.x,
        y: next.y,
    }));
    if state.config.snapshot().kikimeter.click_through {
        position_kikimeter_handle(&app_handle);
    }
    Ok(())
}

#[tauri::command]
fn focus_window(
    handle: u64,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<(), String> {
    let result = state
        .platform
        .focus_window(WindowHandle(handle))
        .map_err(|err| format!("{err}"));
    if result.is_ok() {
        let mut guard = state.last_focused.write();
        *guard = Some(WindowHandle(handle));
    }
    focus_auxiliary_window(&app_handle);
    result
}

#[tauri::command]
fn focus_next_window(state: State<'_, AppState>) -> Result<(), String> {
    let snapshot = state.runtime.snapshot();
    if snapshot.windows.is_empty() {
        return Err("Aucune fenêtre Wakfu détectée".into());
    }

    let current = { *state.last_focused.read() };
    let mut idx = 0usize;
    if let Some(handle) = current {
        if let Some(pos) = snapshot.windows.iter().position(|w| w.handle == handle) {
            idx = (pos + 1) % snapshot.windows.len();
        }
    }

    let target = snapshot.windows[idx].handle;
    let result = state
        .platform
        .focus_window(target)
        .map_err(|err| format!("{err}"));
    if result.is_ok() {
        let mut guard = state.last_focused.write();
        *guard = Some(target);
    }
    result
}

#[tauri::command]
fn copy_sound_file(
    path: String,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<(), String> {
    let source = PathBuf::from(path);
    if !source.exists() {
        return Err("Fichier introuvable".into());
    }

    let target = state.config.paths().custom_sound.clone();
    std::fs::copy(&source, &target)
        .with_context(|| format!("Impossible de copier vers {}", target.display()))
        .map_err(|err| err.to_string())?;

    emit_status(
        &app_handle,
        &format!("Son copié vers {}", target.display()),
        "success",
    );
    Ok(())
}

#[tauri::command]
fn open_permission_settings(
    permission: PermissionState,
    app_handle: AppHandle,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let url = match permission {
            PermissionState::ScreenRecordingRequired => {
                ensure_screen_capture_permission();
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenRecording"
            }
            PermissionState::AccessibilityRequired => {
                ensure_accessibility_permission();
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            _ => "x-apple.systempreferences:com.apple.preference.security",
        };
        tauri::api::shell::open(&app_handle.shell_scope(), url, None).map_err(|err| err.to_string())
    }

    #[cfg(not(target_os = "macos"))]
    {
        let url = "https://support.microsoft.com/windows/manage-app-permissions-2140d28c-d5da-1e8e-6b00-380fd2671afa";
        tauri::api::shell::open(&app_handle.shell_scope(), url, None).map_err(|err| err.to_string())
    }
}

#[cfg(test)]
mod calibration_tests {
    use super::*;

    #[test]
    fn calibration_context_uses_detection_specific_region_fallbacks() {
        let bounds = Rect {
            x: 0,
            y: 0,
            width: 3486,
            height: 1461,
        };
        let config = UserConfig::default();

        assert_eq!(
            resolved_player_name_region(&bounds, &config).0,
            rules::player_name_region(&bounds).clamp(&bounds)
        );
        assert_eq!(
            resolved_timeline_region(&bounds, &config).0,
            rules::timeline_region(&bounds).clamp(&bounds)
        );
        assert_eq!(
            resolved_pa_pm_region(&bounds, &config).0,
            rules::pa_pm_region(&bounds).clamp(&bounds)
        );
    }

    #[test]
    fn stale_calibration_handle_is_rejected_instead_of_selecting_another_window() {
        let windows = vec![WindowInfo {
            handle: WindowHandle(7),
            title: "Client - WAKFU".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
        }];

        let error = choose_wakfu_window(windows, Some(99)).unwrap_err();

        assert!(error.contains("n'est plus disponible"));
    }
}

#[cfg(test)]
mod kikimeter_window_tests {
    use super::*;
    use std::io::Write;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};
    use tauri::PhysicalSize;

    #[test]
    fn automatic_visibility_preserves_the_user_preference() {
        assert!(kikimeter_should_be_visible(true, true));
        assert!(!kikimeter_should_be_visible(true, false));
        assert!(!kikimeter_should_be_visible(false, true));
        assert!(!kikimeter_should_be_visible(false, false));
    }

    #[test]
    fn kikimeter_history_collection_stays_enabled_while_backgrounded() {
        assert!(should_process_kikimeter_log(true));
        assert!(!should_process_kikimeter_log(false));
    }

    #[test]
    fn kikimeter_only_reacts_to_the_watched_log() {
        let watched = PathBuf::from("/tmp/wakfu.log");
        let matching = NotifyEvent::new(NotifyEventKind::Any).add_path(watched.clone());
        let unrelated =
            NotifyEvent::new(NotifyEventKind::Any).add_path(PathBuf::from("/tmp/other.log"));

        assert!(kikimeter_event_matches(&matching, &watched));
        assert!(!kikimeter_event_matches(&unrelated, &watched));
    }

    #[test]
    fn native_watcher_reports_a_log_append() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow the Unix epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-log-watcher-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).expect("temporary watcher directory should exist");
        let log_path = directory.join("wakfu.log");
        std::fs::write(&log_path, b"existing\n").expect("test log should be writable");

        let (sender, receiver) = std::sync::mpsc::channel();
        let mut watcher: RecommendedWatcher = Watcher::new(
            move |event| sender.send(event).unwrap(),
            NotifyConfig::default(),
        )
        .expect("native watcher should initialize");
        watcher
            .watch(&directory, RecursiveMode::NonRecursive)
            .expect("temporary directory should be watchable");
        watcher
            .watch(&log_path, RecursiveMode::NonRecursive)
            .expect("temporary log should be watchable");
        std::thread::sleep(Duration::from_millis(500));

        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&log_path)
            .expect("test log should open for append");
        writeln!(file, "new combat line").expect("test log append should succeed");
        file.sync_all().expect("test log append should flush");

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut observed = false;
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Ok(event)) if kikimeter_event_matches(&event, &log_path) => {
                    observed = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }

        drop(watcher);
        std::fs::remove_file(&log_path).expect("temporary log should be removable");
        std::fs::remove_dir(&directory).expect("temporary watcher directory should be removable");
        assert!(
            observed,
            "native watcher did not report the appended log line"
        );
    }

    #[test]
    fn deleted_character_is_not_recreated_without_a_new_join_record() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow the Unix epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-deleted-history-{}-{suffix}",
            std::process::id()
        ));
        let mut runtime = CombatRuntime::new(directory.join("kikimeter-history.json"));
        runtime.meter.process_line("CREATION DU COMBAT");
        runtime
            .meter
            .process_line("[_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false");
        queue_detected_characters(&mut runtime);
        persist_kikimeter_history(&mut runtime);
        assert_eq!(
            runtime
                .history
                .as_ref()
                .unwrap()
                .snapshot()
                .characters
                .len(),
            1
        );

        runtime
            .history
            .as_mut()
            .unwrap()
            .delete_character("Nim-Aster")
            .unwrap();
        forget_pending_detected_character(&mut runtime, "Nim-Aster");
        runtime
            .meter
            .process_line("[Information (combat)] Nim-Aster lance le sort Impact");
        queue_detected_characters(&mut runtime);
        persist_kikimeter_history(&mut runtime);

        assert!(runtime
            .history
            .as_ref()
            .unwrap()
            .snapshot()
            .characters
            .is_empty());
        std::fs::remove_dir_all(directory)
            .expect("temporary history directory should be removable");
    }

    #[test]
    fn detected_character_write_errors_remain_visible_and_retryable() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow the Unix epoch")
            .as_nanos();
        let blocked_parent = std::env::temp_dir().join(format!(
            "wakfocus-blocked-detected-history-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir(&blocked_parent).expect("history directory should be creatable");
        let mut runtime = CombatRuntime::new(blocked_parent.join("kikimeter-history.json"));
        std::fs::remove_dir(&blocked_parent).expect("empty history directory should be removable");
        std::fs::write(&blocked_parent, b"not a directory")
            .expect("blocking file should be writable");
        runtime.meter.process_line("CREATION DU COMBAT");
        runtime
            .meter
            .process_line("[_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false");
        queue_detected_characters(&mut runtime);

        persist_kikimeter_history(&mut runtime);

        assert!(runtime.history_error.is_some());
        assert_eq!(runtime.pending_detected_players.len(), 1);
        assert!(runtime
            .history
            .as_ref()
            .unwrap()
            .snapshot()
            .characters
            .is_empty());
        std::fs::remove_file(&blocked_parent).expect("blocking file should be removable");
        std::fs::create_dir(&blocked_parent).expect("history directory should be restorable");

        persist_kikimeter_history(&mut runtime);

        assert!(runtime.history_error.is_none());
        assert!(runtime.pending_detected_players.is_empty());
        assert_eq!(
            runtime
                .history
                .as_ref()
                .unwrap()
                .snapshot()
                .characters
                .len(),
            1
        );
        std::fs::remove_dir_all(blocked_parent)
            .expect("temporary history directory should be removable");
    }

    #[test]
    fn character_history_write_errors_remain_visible_and_retryable() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow the Unix epoch")
            .as_nanos();
        let blocked_parent = std::env::temp_dir().join(format!(
            "wakfocus-blocked-history-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir(&blocked_parent).expect("history directory should be creatable");
        let history_path = blocked_parent.join("kikimeter-history.json");
        let mut runtime = CombatRuntime::new(history_path);
        std::fs::remove_dir(&blocked_parent).expect("empty history directory should be removable");
        std::fs::write(&blocked_parent, b"not a directory")
            .expect("blocking file should be writable");
        runtime.meter.process_line("CREATION DU COMBAT");
        runtime.meter.process_line(
            "[_FL_] join the fight at fightId=1 Fae-Lin breed : 7 [102] isControlledByAI=false",
        );
        runtime
            .meter
            .process_line("[Information (combat)] Fae-Lin lance le sort Flèche");
        runtime
            .meter
            .process_line("[Information (combat)] Ennemi: -70 PV (Air)");
        runtime
            .meter
            .process_line("[Information (combat)] Fae-Lin est KO !");
        runtime.meter.process_line("[FIGHT] End fight");

        persist_kikimeter_history(&mut runtime);

        assert!(runtime.history_error.is_some());
        assert_eq!(runtime.pending_history.len(), 1);
        assert!(runtime
            .history
            .as_ref()
            .expect("history should remain available")
            .snapshot()
            .characters
            .is_empty());
        std::fs::remove_file(&blocked_parent).expect("blocking file should be removable");
        std::fs::create_dir(&blocked_parent).expect("history directory should be restorable");

        persist_kikimeter_history(&mut runtime);

        assert!(runtime.history_error.is_none());
        let character = &runtime
            .history
            .as_ref()
            .expect("history should remain available")
            .snapshot()
            .characters[0];
        assert_eq!(character.damage_dealt, 70);
        assert_eq!(character.fights, 1);
        assert_eq!(character.suffered_kos, 1);
        assert!(runtime.pending_history.is_empty());

        persist_kikimeter_history(&mut runtime);
        assert_eq!(
            runtime.history.as_ref().unwrap().snapshot().characters[0].fights,
            1
        );
        std::fs::remove_dir_all(blocked_parent)
            .expect("temporary history directory should be removable");
    }

    #[test]
    fn character_reset_flushes_pending_completed_encounters_before_zeroing_totals() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow the Unix epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-reset-pending-history-{}-{suffix}",
            std::process::id()
        ));
        let mut runtime = CombatRuntime::new(directory.join("kikimeter-history.json"));
        for line in [
            "CREATION DU COMBAT",
            "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
            "[Information (combat)] Nim-Aster lance le sort Impact",
            "[Information (combat)] Ennemi: -70 PV (Air)",
            "[FIGHT] End fight with id 1",
        ] {
            runtime.meter.process_line(line);
        }

        assert!(reset_character_history(&mut runtime, "Nim-Aster").unwrap());
        assert!(runtime.pending_history.is_empty());
        let character = &runtime.history.as_ref().unwrap().snapshot().characters[0];
        assert_eq!(character.damage_dealt, 0);
        assert_eq!(character.fights, 0);

        persist_kikimeter_history(&mut runtime);
        let character = &runtime.history.as_ref().unwrap().snapshot().characters[0];
        assert_eq!(character.damage_dealt, 0);
        assert_eq!(character.fights, 0);
        std::fs::remove_dir_all(directory)
            .expect("temporary history directory should be removable");
    }

    #[test]
    fn character_delete_flushes_pending_completed_encounters_before_removal() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow the Unix epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-delete-pending-history-{}-{suffix}",
            std::process::id()
        ));
        let mut runtime = CombatRuntime::new(directory.join("kikimeter-history.json"));
        for line in [
            "CREATION DU COMBAT",
            "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
            "[FIGHT] End fight with id 1",
        ] {
            runtime.meter.process_line(line);
        }

        assert!(delete_character_history(&mut runtime, "Nim-Aster").unwrap());
        assert!(runtime.pending_history.is_empty());
        assert!(runtime
            .history
            .as_ref()
            .unwrap()
            .snapshot()
            .characters
            .is_empty());

        persist_kikimeter_history(&mut runtime);
        assert!(runtime
            .history
            .as_ref()
            .unwrap()
            .snapshot()
            .characters
            .is_empty());
        std::fs::remove_dir_all(directory)
            .expect("temporary history directory should be removable");
    }

    #[test]
    fn watcher_startup_recovers_current_players_as_a_partial_encounter() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow the Unix epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-current-fight-recovery-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let log_path = directory.join("wakfu.log");
        std::fs::write(
            &log_path,
            concat!(
                "CREATION DU COMBAT\n",
                "[_FL_] fightId=2 Nim-Aster breed : 8 [101] isControlledByAI=false\n",
                "[Information (combat)] Nim-Aster lance le sort Impact\n",
                "[Information (combat)] Ennemi: -70 PV (Air)\n",
            ),
        )
        .unwrap();
        let mut runtime = CombatRuntime::new(directory.join("kikimeter-history.json"));

        runtime.tailer = Some(open_kikimeter_tailer(&mut runtime, &log_path).unwrap());

        let snapshot = runtime.meter.snapshot();
        assert_eq!(
            snapshot.status,
            wakfocus_combat_meter::EncounterStatus::Active
        );
        assert!(snapshot.partial);
        assert_eq!(snapshot.players.len(), 1);
        assert_eq!(snapshot.players[0].name, "Nim-Aster");
        assert_eq!(snapshot.players[0].damage_dealt, 70);
        assert!(runtime.pending_history.is_empty());
        std::fs::remove_dir_all(directory)
            .expect("temporary recovery directory should be removable");
    }

    #[test]
    fn programmatic_handle_position_round_trips_without_moving_meter() {
        let meter_position = PhysicalPosition::new(60, 1173);
        let meter_size = PhysicalSize::new(420, 145);
        let handle_size = PhysicalSize::new(30, 30);

        let handle_position =
            expected_kikimeter_handle_position(meter_position, meter_size, handle_size, 1.0);
        let recovered =
            kikimeter_position_from_handle(handle_position, meter_size, handle_size, 1.0);

        assert_eq!(recovered, meter_position);
    }

    #[test]
    fn dragged_handle_delta_moves_meter_by_the_same_delta() {
        let meter_position = PhysicalPosition::new(60, 1173);
        let meter_size = PhysicalSize::new(420, 145);
        let handle_size = PhysicalSize::new(30, 30);
        let expected =
            expected_kikimeter_handle_position(meter_position, meter_size, handle_size, 1.0);
        let dragged = PhysicalPosition::new(expected.x + 24, expected.y - 8);

        let recovered = kikimeter_position_from_handle(dragged, meter_size, handle_size, 1.0);

        assert_eq!(recovered, PhysicalPosition::new(84, 1165));
    }

    #[test]
    fn nudge_translates_the_saved_position() {
        assert_eq!(
            translated_kikimeter_position(PhysicalPosition::new(60, 1173), 24, -8),
            PhysicalPosition::new(84, 1165)
        );
    }

    #[test]
    fn stale_end_turn_does_not_clear_the_new_active_character() {
        let current = Some("Fae-Lin".to_string());
        let stale_end = TurnEvent::EndTurn {
            window: WindowInfo {
                handle: WindowHandle(1),
                title: "Nim-Aster - WAKFU".to_string(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            character_name: "Nim-Aster".to_string(),
            timestamp: Utc::now(),
        };
        let matching_end = TurnEvent::EndTurn {
            window: WindowInfo {
                handle: WindowHandle(2),
                title: "Fae-Lin - WAKFU".to_string(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            character_name: "Fae-Lin".to_string(),
            timestamp: Utc::now(),
        };

        assert_eq!(next_active_character(current.clone(), &stale_end), current);
        assert_eq!(
            next_active_character(Some("Fae-Lin".to_string()), &matching_end),
            None
        );
    }

    #[test]
    fn saved_position_is_clamped_to_an_available_monitor() {
        let monitors = [(PhysicalPosition::new(0, 0), PhysicalSize::new(1920, 1080))];

        assert_eq!(
            recover_kikimeter_position(
                PhysicalPosition::new(3000, 1400),
                PhysicalSize::new(420, 145),
                &monitors,
            ),
            PhysicalPosition::new(1500, 935)
        );
        assert_eq!(
            recover_kikimeter_position(
                PhysicalPosition::new(-800, -400),
                PhysicalSize::new(420, 145),
                &monitors,
            ),
            PhysicalPosition::new(0, 0)
        );
    }
}
