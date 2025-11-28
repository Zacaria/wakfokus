#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::Context;
use chrono::Utc;
use parking_lot::RwLock;
use serde::Serialize;
use tauri::{AppHandle, Manager, PhysicalPosition, State, WindowEvent};
use tokio::sync::broadcast;

use wakfocus_audio::AudioEngine;
use wakfocus_core::config::{
    ConfigPaths, ConfigStore, NotificationPosition, Theme, UserConfig, WindowPosition,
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

    #[cfg(target_os = "macos")]
    {
        ensure_screen_capture_permission();
        ensure_accessibility_permission();
    }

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
    let initial_aux_visible = config.snapshot().aux_window.visible;
    let runtime = Arc::new(FocusRuntime::spawn(
        Arc::clone(&platform),
        Arc::clone(&config),
    ));
    let audio = AudioController::spawn(config.paths().clone());

    let aux_visible = Arc::new(AtomicBool::new(initial_aux_visible));
    let last_focused = Arc::new(RwLock::new(None));
    let config_for_window_events = Arc::clone(&config);

    tauri::Builder::default()
        .manage(AppState {
            config: Arc::clone(&config),
            runtime: Arc::clone(&runtime),
            platform: Arc::clone(&platform),
            audio: audio.clone(),
            aux_visible: Arc::clone(&aux_visible),
            last_focused: Arc::clone(&last_focused),
        })
        .on_window_event(move |event| {
            if event.window().label() == "notify" {
                if let WindowEvent::Moved(position) = event.event() {
                    config_for_window_events.set_aux_window_position(Some(WindowPosition {
                        x: position.x,
                        y: position.y,
                    }));
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle();
            start_runtime_tasks(handle.clone());
            let state = handle.state::<AppState>();
            let snapshot = state.config.snapshot();
            apply_overlay_position(&handle, &snapshot);
            sync_aux_window_visibility(&handle, snapshot.aux_window.visible, &state.aux_visible);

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
            set_match_threshold,
            set_pass_detection_enabled,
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
            set_aux_window_visible
        ])
        .run(tauri::generate_context!())
        .expect("error while running WakFocus");
}

fn start_runtime_tasks(handle: AppHandle) {
    let state = handle.state::<AppState>();
    let runtime_events = Arc::clone(&state.runtime);
    let runtime_snapshots = Arc::clone(&state.runtime);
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
                    let _ = turn_handle.emit_all("turn_event", &payload);
                    process_turn_event(&turn_handle, &config, &platform, &last_focused, &audio, &event);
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
            if snapshot_handle
                .emit_all("runtime_snapshot", &payload)
                .is_err()
            {
                break;
            }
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
    let active = custom.unwrap_or_else(|| rules::pass_region(bounds).clamp(bounds));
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

    if let Some(target) = preferred {
        if let Some(window) = wakfu.iter().find(|w| w.handle.0 == target) {
            return Ok(window.clone());
        }
    }

    Ok(wakfu.remove(0))
}

fn broadcast_config(app: &AppHandle, config: &Arc<ConfigStore>) -> UserConfig {
    let snapshot = config.snapshot();
    let _ = app.emit_all("config_updated", &snapshot);
    snapshot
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
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    let window = select_wakfu_window(&state.platform, None)?;
    let region_to_use = region.unwrap_or_else(|| rules::pass_region(&window.bounds));
    let clamped_region = region_to_use.clamp(&window.bounds);
    let template_size = state.config.snapshot().detection.pass_template_size;
    let pass_template = state
        .platform
        .capture_region(window.handle, clamped_region)
        .ok()
        .and_then(|frame| {
            wakfocus_core::config::PassTemplate::from_frame_with_size(&frame, template_size)
        });

    state.config.set_pass_region(region);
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
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    let window = select_wakfu_window(&state.platform, None)?;
    state
        .config
        .set_player_name_region(region.map(|reg| reg.clamp(&window.bounds)));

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
fn set_ocr_enabled(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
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
fn focus_next_window(
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<(), String> {
    let snapshot = state.runtime.snapshot();
    if snapshot.windows.is_empty() {
        return Err("Aucune fenêtre Wakfu détectée".into());
    }

    let current = { *state.last_focused.read() };
    let mut idx = 0usize;
    if let Some(handle) = current {
        if let Some(pos) = snapshot
            .windows
            .iter()
            .position(|w| w.handle == handle)
        {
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
    focus_auxiliary_window(&app_handle);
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
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenRecording"
            }
            PermissionState::AccessibilityRequired => {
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
