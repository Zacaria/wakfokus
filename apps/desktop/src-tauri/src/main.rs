#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod stratfu;
mod turn_follow;

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender, TrySendError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Context;
use chrono::Utc;
use notify::{
    Config as NotifyConfig, Event as NotifyEvent, EventKind as NotifyEventKind, RecursiveMode,
    Watcher,
};
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent};
use tokio::sync::broadcast;

use wakfocus_audio::AudioEngine;
use wakfocus_combat_meter::prompter::{canonical_name, Alert, AlertKind, Prompter};
use wakfocus_combat_meter::tally::{Tally, TallyView};
use wakfocus_combat_meter::{
    discover_log_file, is_related_log_path, turns::TurnTracker, CharacterHistorySnapshot,
    CharacterHistoryStore, CombatMeter, EncounterSnapshot, EncounterStatus, FaceState, LogFollower,
    MetricKind, PlayerStats,
};
use wakfocus_core::config::{
    ConfigPaths, ConfigStore, KikimeterConfig, NotificationPosition, SouffleurConfig, Theme,
    TurnMethod, UserConfig, WindowPosition,
};
use wakfocus_core::events::{RuntimeSnapshot, ScreenReading, TurnEvent, WindowSnapshot};
use wakfocus_core::platform::{
    CaptureRegion, FrameBuffer, PermissionState, Platform, Rect, WindowHandle, WindowInfo,
};
use wakfocus_core::rules;
use wakfocus_core::runtime::{FocusRuntime, FocusRuntimeHandle};
use wakfocus_core::turn_log;

use turn_follow::{
    log_needed_for_turns, prepare_turn_log, split_batch, BatchFacts, TurnFollowPayload, TurnSignal,
};

#[cfg(windows)]
type PlatformImpl = wakfocus_platform_win::WindowsPlatform;
#[cfg(target_os = "macos")]
type PlatformImpl = wakfocus_platform_mac::MacPlatform;
#[cfg(target_os = "macos")]
use wakfocus_platform_mac::{ensure_accessibility_permission, ensure_screen_capture_permission};

type SharedPlatform = Arc<dyn Platform + 'static>;

#[cfg(target_os = "macos")]
type KikimeterLogWatcher = notify::KqueueWatcher;
#[cfg(not(target_os = "macos"))]
type KikimeterParentWatcher = notify::RecommendedWatcher;
#[cfg(not(target_os = "macos"))]
type KikimeterLogWatcher = notify::RecommendedWatcher;

struct AppState {
    config: Arc<ConfigStore>,
    runtime: Arc<FocusRuntimeHandle>,
    platform: SharedPlatform,
    audio: AudioController,
    aux_visible: Arc<AtomicBool>,
    last_focused: Arc<RwLock<Option<WindowHandle>>>,
    combat: Arc<RwLock<CombatRuntime>>,
    combat_watcher: Arc<Mutex<Option<KikimeterWatcher>>>,
    stratfu: Arc<Mutex<stratfu::StratfuState>>,
    journal: Mutex<VecDeque<String>>,
    turn_signal: Mutex<TurnSignal>,
    turn_follow_sent: Mutex<Option<TurnFollowPayload>>,
    souffleur_detail_open: AtomicBool,
    kikimeter_content_height: Mutex<f64>,
    kikimeter_programmatic_position: Mutex<Option<PhysicalPosition<i32>>>,
    kikimeter_unsaved_anchor: Mutex<Option<PhysicalPosition<i32>>>,
}

fn request_kikimeter_watch_refresh(refreshes: &SyncSender<()>) -> bool {
    match refreshes.try_send(()) {
        Ok(()) | Err(TrySendError::Full(())) => true,
        Err(TrySendError::Disconnected(())) => false,
    }
}

fn update_active_watched_log(
    active_log_path: &RwLock<PathBuf>,
    next_log_path: Option<PathBuf>,
) -> bool {
    let Some(next_log_path) = next_log_path else {
        return false;
    };
    let mut active_log_path = active_log_path.write();
    if *active_log_path == next_log_path {
        return false;
    }
    *active_log_path = next_log_path;
    true
}

#[cfg(target_os = "macos")]
struct KikimeterParentWatcher {
    stop: std::os::unix::net::UnixStream,
    thread: Option<thread::JoinHandle<()>>,
}

#[cfg(target_os = "macos")]
impl KikimeterParentWatcher {
    fn start(parent: &Path, refreshes: SyncSender<()>) -> Result<Self, String> {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        use std::os::unix::net::UnixStream;

        let directory = std::fs::File::open(parent).map_err(|error| error.to_string())?;
        let (stop_reader, stop_writer) = UnixStream::pair().map_err(|error| error.to_string())?;
        let raw_kqueue = unsafe { libc::kqueue() };
        if raw_kqueue < 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let kqueue = unsafe { OwnedFd::from_raw_fd(raw_kqueue) };

        let changes = [
            libc::kevent {
                ident: directory.as_raw_fd() as libc::uintptr_t,
                filter: libc::EVFILT_VNODE,
                flags: libc::EV_ADD | libc::EV_ENABLE | libc::EV_CLEAR,
                fflags: libc::NOTE_WRITE | libc::NOTE_RENAME | libc::NOTE_DELETE,
                data: 0,
                udata: std::ptr::null_mut(),
            },
            libc::kevent {
                ident: stop_reader.as_raw_fd() as libc::uintptr_t,
                filter: libc::EVFILT_READ,
                flags: libc::EV_ADD | libc::EV_ENABLE | libc::EV_CLEAR,
                fflags: 0,
                data: 0,
                udata: std::ptr::null_mut(),
            },
        ];
        let registered = unsafe {
            libc::kevent(
                kqueue.as_raw_fd(),
                changes.as_ptr(),
                changes.len() as libc::c_int,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        };
        if registered < 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }

        let thread = thread::Builder::new()
            .name("wakfocus-kikimeter-parent-watch".to_string())
            .spawn(move || {
                let _directory = directory;
                let stop_reader = stop_reader;
                let kqueue = kqueue;
                loop {
                    let mut event = std::mem::MaybeUninit::<libc::kevent>::uninit();
                    let count = unsafe {
                        libc::kevent(
                            kqueue.as_raw_fd(),
                            std::ptr::null(),
                            0,
                            event.as_mut_ptr(),
                            1,
                            std::ptr::null(),
                        )
                    };
                    if count < 0 {
                        if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
                        {
                            continue;
                        }
                        break;
                    }
                    if count == 0 {
                        continue;
                    }
                    let event = unsafe { event.assume_init() };
                    if event.filter == libc::EVFILT_READ
                        && event.ident == stop_reader.as_raw_fd() as libc::uintptr_t
                    {
                        break;
                    }
                    if !request_kikimeter_watch_refresh(&refreshes) {
                        break;
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        Ok(Self {
            stop: stop_writer,
            thread: Some(thread),
        })
    }
}

#[cfg(target_os = "macos")]
impl Drop for KikimeterParentWatcher {
    fn drop(&mut self) {
        use std::io::Write;

        let _ = self.stop.write_all(&[1]);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(target_os = "macos")]
fn start_parent_directory_watcher(
    parent: &Path,
    refreshes: SyncSender<()>,
) -> Result<KikimeterParentWatcher, String> {
    KikimeterParentWatcher::start(parent, refreshes)
}

#[cfg(not(target_os = "macos"))]
fn start_parent_directory_watcher(
    parent: &Path,
    refreshes: SyncSender<()>,
) -> Result<KikimeterParentWatcher, String> {
    let mut watcher: KikimeterParentWatcher = Watcher::new(
        move |event: notify::Result<NotifyEvent>| {
            let changed_entries = event.as_ref().is_ok_and(|event| {
                matches!(
                    event.kind,
                    NotifyEventKind::Create(_)
                        | NotifyEventKind::Remove(_)
                        | NotifyEventKind::Modify(notify::event::ModifyKind::Name(_))
                )
            });
            if changed_entries {
                request_kikimeter_watch_refresh(&refreshes);
            }
        },
        NotifyConfig::default(),
    )
    .map_err(|error| error.to_string())?;
    watcher
        .watch(parent, RecursiveMode::NonRecursive)
        .map_err(|error| error.to_string())?;
    Ok(watcher)
}

struct KikimeterWatcher {
    refreshes: SyncSender<()>,
    stop_requested: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for KikimeterWatcher {
    fn drop(&mut self) {
        self.stop_requested.store(true, Ordering::Release);
        request_kikimeter_watch_refresh(&self.refreshes);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct CombatRuntime {
    meter: CombatMeter,
    prompter: Prompter,
    tally: Tally,
    tally_path: Option<PathBuf>,
    stratfu_recovery: Option<Vec<String>>,
    follower: Option<LogFollower>,
    turns: TurnTracker,
    network_seen: bool,
    log_path: Option<PathBuf>,
    error: Option<String>,
    history: Option<CharacterHistoryStore>,
    history_error: Option<String>,
    pending_history: VecDeque<EncounterSnapshot>,
    pending_detected_players: BTreeMap<String, PlayerStats>,
    pending_detected_player_order: VecDeque<String>,
    history_retry_overflow: bool,
    active_entity: Option<ActiveEntity>,
    active_character: Option<String>,
}

#[derive(Clone)]
struct ActiveEntity {
    window: WindowInfo,
    character_name: String,
}

impl CombatRuntime {
    fn new(history_path: PathBuf) -> Self {
        let tally_path = history_path.with_file_name("session.json");
        let (tally, tally_path) = match Tally::load(&tally_path) {
            Ok(tally) => (tally, Some(tally_path)),
            Err(error) => {
                tracing::error!(%error, "failed to load session tally; saving disabled");
                (Tally::default(), None)
            }
        };
        let (history, history_error) = match CharacterHistoryStore::open(history_path) {
            Ok(history) => (Some(history), None),
            Err(error) => (
                None,
                Some(format!("Unable to load Kikimeter history: {error}")),
            ),
        };
        Self {
            meter: CombatMeter::default(),
            prompter: Prompter::default(),
            tally,
            tally_path,
            stratfu_recovery: None,
            follower: None,
            turns: TurnTracker::default(),
            network_seen: false,
            log_path: None,
            error: None,
            history,
            history_error,
            pending_history: VecDeque::new(),
            pending_detected_players: BTreeMap::new(),
            pending_detected_player_order: VecDeque::new(),
            history_retry_overflow: false,
            active_entity: None,
            active_character: None,
        }
    }
}

const MAX_PENDING_HISTORY_RETRIES: usize = 50;
const MAX_PENDING_DETECTED_PLAYER_RETRIES: usize = 256;
const HISTORY_RETRY_OVERFLOW_ERROR: &str =
    "Kikimeter history retry buffer full; oldest unsaved records were discarded";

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
    ocr_models_missing: bool,
}

#[derive(Serialize, Clone)]
struct FrontendWindowSnapshot {
    handle: u64,
    title: String,
    character_name: String,
    is_player_turn: bool,
    last_update: String,
    in_fight: bool,
    screen: Option<ScreenReading>,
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
    faces: BTreeMap<String, FaceState>,
    encounter_generation: u64,
    history: CharacterHistorySnapshot,
    active_character: Option<String>,
    log_path: Option<String>,
    expected_log_path: Option<String>,
    log_healthy: bool,
    error: Option<String>,
    history_error: Option<String>,
}

#[derive(Serialize, Clone)]
struct KikimeterLivePayload {
    snapshot: EncounterSnapshot,
    faces: BTreeMap<String, FaceState>,
    encounter_generation: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    history: Option<CharacterHistorySnapshot>,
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
        println!("Permission state: {:?}", platform.permission_state(true));
        return;
    }

    // Guard against devserver URLs leaking into release runs (blank window if localhost:1420 is down).
    std::env::remove_var("TAURI_DEV_SERVER_URL");
    std::env::remove_var("TAURI_DEVSERVER_URL");

    let platform: SharedPlatform = Arc::new(PlatformImpl::new());
    let config = Arc::new(ConfigStore::load().expect("Failed to load config"));
    let startup_config = config.snapshot();
    if log_needed(&startup_config) && startup_config.kikimeter.log_path.is_none() {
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
    let stratfu = Arc::new(Mutex::new(stratfu::StratfuState::new(
        &config.paths().base_dir.join("stratfu"),
    )));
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
            stratfu: Arc::clone(&stratfu),
            journal: Mutex::new(VecDeque::new()),
            turn_signal: Mutex::new(TurnSignal::new(turn_log_directory().map(|dir| turn_log::java_option(&dir)).unwrap_or_default())),
            turn_follow_sent: Mutex::new(None),
            souffleur_detail_open: AtomicBool::new(false),
            kikimeter_content_height: Mutex::new(260.0),
            kikimeter_programmatic_position: Mutex::new(None),
            kikimeter_unsaved_anchor: Mutex::new(None),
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
                        let app = event.window().app_handle();
                        let state = app.state::<AppState>();
                        let mut programmatic = state.kikimeter_programmatic_position.lock();
                        if programmatic.as_ref() == Some(position) {
                            *programmatic = None;
                        } else {
                            *programmatic = None;
                            *state.kikimeter_unsaved_anchor.lock() = None;
                            config_for_window_events.set_kikimeter_position(Some(WindowPosition { x: position.x, y: position.y }));
                        }
                        drop(programmatic);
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
            } else if event.window().label() == "souffleur" {
                if let WindowEvent::Moved(position) = event.event() {
                    let position = position.to_logical::<i32>(event.window().scale_factor().unwrap_or(1.0));
                    config_for_window_events.set_souffleur_position(Some(WindowPosition { x: position.x, y: position.y }));
                    sync_souffleur_detail(&event.window().app_handle(), position.x, position.y);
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
            for label in ["kikimeter", "kikimeter-handle", "souffleur", "souffleur-detail"] {
                if let Some(window) = handle.get_window(label) {
                    if let Err(error) = configure_overlay_space_behavior(&window) {
                        tracing::warn!(%error, %label, "failed to configure overlay workspace behavior");
                    }
                }
            }
            apply_overlay_position(&handle, &snapshot);
            sync_aux_window_visibility(&handle, snapshot.aux_window.visible, &state.aux_visible);
            sync_kikimeter_window(&handle, &snapshot.kikimeter);
            position_souffleur_window(&handle);
            sync_souffleur_window(&handle);
            configure_kikimeter_watcher(&handle);
            if log_needed_for_turns(&snapshot) {
                prepare_turn_signal(&state);
            }
            // Automatic Stratfu check: at most once per 24 h, tried hourly while open.
            let refresh_handle = handle.clone();
            thread::spawn(move || loop {
                refresh_stratfu(&refresh_handle, false);
                thread::sleep(Duration::from_secs(3600));
            });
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
                    window.open_devtools();
                }
                if let Some(window) = handle.get_window("notify") {
                    window.open_devtools();
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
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
            save_profile,
            load_profile,
            delete_profile,
            set_turn_method,
            get_initial_state,
            focus_next_window,
            set_follow_turn,
            get_turn_follow,
            set_game_dir,
            finish_setup,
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
            get_souffleur,
            set_souffleur,
            set_souffleur_detail,
            get_stratfu_state,
            get_dungeon_catalog,
            get_monster_sheets,
            refresh_dungeon_catalog,
            select_dungeon,
            set_stratfu_expanded,
            set_kikimeter_content_height,
            set_kikimeter_visible,
            set_kikimeter_log_path,
            set_kikimeter_opacity,
            set_kikimeter_scale,
            set_kikimeter_click_through,
            set_kikimeter_always_on_top,
            set_kikimeter_metric,
            pause_kikimeter,
            reset_kikimeter,
            clear_kikimeter_fight_history,
            set_kikimeter_character_class,
            set_kikimeter_character_appearance,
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
                    if let Some(line) = journal_event(&payload) {
                        push_journal(&turn_handle.state::<AppState>().journal, line);
                    }
                    let _ = turn_handle.emit_to("main", "turn_event", &payload);
                    let _ = turn_handle.emit_to("notify", "turn_event", &payload);
                    let active_character = {
                        let state = turn_handle.state::<AppState>();
                        let mut combat = state.combat.write();
                        update_active_identity_from_event(&mut combat, &event)
                    };
                    let _ = turn_handle.emit_to(
                        "kikimeter",
                        "kikimeter_active_character",
                        &active_character,
                    );
                    if is_actionable_runtime_event(&event) {
                        process_turn_event(
                            &turn_handle,
                            &config,
                            &platform,
                            &last_focused,
                            &audio,
                            &event,
                        );
                    }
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
            let state = snapshot_handle.state::<AppState>();
            let config = state.config.snapshot();
            if log_needed(&config)
                && config.kikimeter.log_path.is_none()
                && discover_log_file().is_some()
            {
                configure_kikimeter_watcher(&snapshot_handle);
                broadcast_kikimeter(&snapshot_handle, &state);
            }
            let runtime = runtime_snapshots.snapshot();
            let names = runtime
                .windows
                .iter()
                .filter_map(|window| {
                    let name = window.title.strip_suffix(" - WAKFU")?.trim();
                    (!name.is_empty() && name != "WAKFU" && name != "WakfuClient")
                        .then(|| name.to_string())
                })
                .collect();
            if state.config.learn_souffleur_characters(names) {
                sync_souffleur_window(&snapshot_handle);
                broadcast_souffleur(&snapshot_handle);
                broadcast_config(&snapshot_handle, &state.config);
            }
            let payload = RuntimeBroadcast {
                runtime: serialize_runtime(runtime),
                logs: snapshot_handle
                    .state::<AppState>()
                    .journal
                    .lock()
                    .iter()
                    .cloned()
                    .collect(),
            };
            let main_result = snapshot_handle.emit_to("main", "runtime_snapshot", &payload);
            let notify_result = snapshot_handle.emit_to("notify", "runtime_snapshot", &payload);
            if main_result.is_err() && notify_result.is_err() {
                break;
            }
        }
    });

    let signal_handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        loop {
            interval.tick().await;
            broadcast_turn_follow(&signal_handle);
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
            sync_souffleur_window(&foreground_handle);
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
        TurnEvent::ActiveCharacterObserved { .. } | TurnEvent::ActiveCharacterCleared { .. } => {}
        TurnEvent::PlayerTurn {
            window,
            character_name: _,
            timestamp: _,
        } => {
            if snapshot.enable_song {
                audio.play();
            }

            match follow_player_turn(
                &**platform,
                snapshot.follow_turn,
                window.handle,
                last_focused,
            ) {
                Ok(true) => push_journal(
                    &handle.state::<AppState>().journal,
                    format!("Fenêtre activée : {}", window.character_name()),
                ),
                Ok(false) => {}
                Err(err) => {
                    push_journal(
                        &handle.state::<AppState>().journal,
                        format!("Impossible de focus la fenêtre : {err}"),
                    );
                    tracing::warn!(%err, "auto focus failed");
                    emit_status(
                        handle,
                        &format!("Impossible de focus la fenêtre: {err}"),
                        "error",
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
                    "Autorisez WakFocus dans Confidentialité > Enregistrement de l'écran pour utiliser la détection OCR."
                        .to_string()
                }
                PermissionState::AccessibilityRequired => {
                    "Autorisez WakFocus dans Confidentialité > Accessibilité pour changer de fenêtre.".to_string()
                }
                PermissionState::Unknown | PermissionState::Granted => {
                    "Autorisez WakFocus dans Confidentialité > Accessibilité pour changer de fenêtre."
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

fn follow_player_turn(
    platform: &dyn Platform,
    follow: bool,
    handle: WindowHandle,
    last_focused: &RwLock<Option<WindowHandle>>,
) -> Result<bool, String> {
    if !follow {
        return Ok(false);
    }
    platform
        .focus_window(handle)
        .map_err(|error| error.to_string())?;
    *last_focused.write() = Some(handle);
    Ok(true)
}

fn is_actionable_runtime_event(event: &TurnEvent) -> bool {
    !matches!(
        event,
        TurnEvent::ActiveCharacterObserved { .. } | TurnEvent::ActiveCharacterCleared { .. }
    )
}

fn next_active_character(
    current: Option<String>,
    event: &TurnEvent,
    players: &[PlayerStats],
) -> Option<String> {
    match event {
        TurnEvent::PlayerTurn { .. } | TurnEvent::ActiveCharacterObserved { .. } => {
            resolve_kikimeter_active_character(event, players)
        }
        TurnEvent::EndTurn { .. }
        | TurnEvent::ActiveCharacterCleared { .. }
        | TurnEvent::PermissionRequired(_) => None,
        TurnEvent::PermissionRestored => current,
    }
}

fn resolve_kikimeter_active_character(
    event: &TurnEvent,
    players: &[PlayerStats],
) -> Option<String> {
    active_entity_from_event(event)
        .as_ref()
        .and_then(|entity| resolve_active_entity(entity, players))
}

fn active_entity_from_event(event: &TurnEvent) -> Option<ActiveEntity> {
    let (window, character_name) = match event {
        TurnEvent::PlayerTurn {
            window,
            character_name,
            ..
        }
        | TurnEvent::ActiveCharacterObserved {
            window,
            character_name,
            ..
        } => (window, character_name),
        TurnEvent::EndTurn { .. }
        | TurnEvent::ActiveCharacterCleared { .. }
        | TurnEvent::PermissionRequired(_)
        | TurnEvent::PermissionRestored => return None,
    };

    Some(ActiveEntity {
        window: window.clone(),
        character_name: character_name.clone(),
    })
}

fn resolve_active_entity(entity: &ActiveEntity, players: &[PlayerStats]) -> Option<String> {
    let window_name = entity.window.character_name();
    if let Some(player) = find_roster_player(players, &window_name) {
        return Some(player.name.clone());
    }
    if let Some(player) = find_roster_player(players, &entity.character_name) {
        return Some(player.name.clone());
    }
    let is_phorreur = is_phorreur_name(&window_name) || is_phorreur_name(&entity.character_name);
    if is_phorreur {
        let mut enutrofs = players.iter().filter(|player| player.breed == Some(3));
        let owner = enutrofs.next();
        if owner.is_some() && enutrofs.next().is_none() {
            return owner.map(|player| player.name.clone());
        }
    }

    (players.is_empty() && !is_phorreur).then(|| entity.character_name.clone())
}

fn refresh_active_character(runtime: &mut CombatRuntime) {
    let players = runtime.meter.snapshot().players;
    runtime.active_character = runtime
        .active_entity
        .as_ref()
        .and_then(|entity| resolve_active_entity(entity, &players));
}

fn clear_active_identity(runtime: &mut CombatRuntime) {
    runtime.active_entity = None;
    runtime.active_character = None;
}

fn update_active_identity_from_event(
    runtime: &mut CombatRuntime,
    event: &TurnEvent,
) -> Option<String> {
    if let Some(active_entity) = active_entity_from_event(event) {
        runtime.active_entity = Some(active_entity);
    } else if matches!(
        event,
        TurnEvent::EndTurn { .. }
            | TurnEvent::ActiveCharacterCleared { .. }
            | TurnEvent::PermissionRequired(_)
    ) {
        clear_active_identity(runtime);
    }

    let players = runtime.meter.snapshot().players;
    runtime.active_character =
        next_active_character(runtime.active_character.clone(), event, &players);
    runtime.active_character.clone()
}

fn sync_active_identity_with_meter(runtime: &mut CombatRuntime) {
    match runtime.meter.snapshot().status {
        EncounterStatus::Ended => clear_active_identity(runtime),
        EncounterStatus::Waiting
        | EncounterStatus::Active
        | EncounterStatus::Partial
        | EncounterStatus::Paused
        | EncounterStatus::Error => refresh_active_character(runtime),
    }
}

fn reset_kikimeter_encounter(runtime: &mut CombatRuntime) {
    runtime.meter.reset();
    clear_active_identity(runtime);
}

fn find_roster_player<'a>(players: &'a [PlayerStats], name: &str) -> Option<&'a PlayerStats> {
    let canonical_name = canonicalize_kikimeter_name(name);
    players
        .iter()
        .find(|player| canonicalize_kikimeter_name(&player.name) == canonical_name)
}

fn is_phorreur_name(name: &str) -> bool {
    canonicalize_kikimeter_name(name).contains("phorreur")
}

fn canonicalize_kikimeter_name(value: &str) -> String {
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

fn push_journal(journal: &Mutex<VecDeque<String>>, line: String) {
    tracing::info!(%line, "journal");
    let mut entries = journal.lock();
    entries.push_front(line);
    entries.truncate(100);
}

fn journal_event(payload: &TurnEventPayload) -> Option<String> {
    let detail = match payload.kind {
        "player_turn" | "end_turn" => payload.character_name.clone().unwrap_or_default(),
        "permission_required" => format!("{:?}", payload.permission?),
        _ => return None,
    };
    Some(format!(
        "{}\t{}\t{}",
        payload.timestamp,
        payload.kind,
        detail.replace(['\t', '\n', '\r'], " ")
    ))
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
        TurnEvent::ActiveCharacterObserved {
            window,
            character_name,
            timestamp,
        } => TurnEventPayload {
            kind: "active_character_observed",
            character_name: Some(character_name.clone()),
            timestamp: timestamp.to_rfc3339(),
            window_handle: Some(window.handle.0),
            window_title: Some(window.title.clone()),
            permission: None,
        },
        TurnEvent::ActiveCharacterCleared { timestamp } => TurnEventPayload {
            kind: "active_character_cleared",
            character_name: None,
            timestamp: timestamp.to_rfc3339(),
            window_handle: None,
            window_title: None,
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
        faces: runtime.meter.faces().clone(),
        encounter_generation: runtime.meter.encounter_generation(),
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
        expected_log_path: wakfocus_combat_meter::expected_log_path()
            .map(|path| path.to_string_lossy().into_owned()),
        log_healthy,
        error: runtime.error.clone(),
        history_error: runtime.history_error.clone(),
    }
}

fn kikimeter_live_payload(runtime: &CombatRuntime, include_history: bool) -> KikimeterLivePayload {
    KikimeterLivePayload {
        snapshot: runtime.meter.snapshot(),
        faces: runtime.meter.faces().clone(),
        encounter_generation: runtime.meter.encounter_generation(),
        history: include_history.then(|| {
            runtime
                .history
                .as_ref()
                .map(CharacterHistoryStore::snapshot)
                .unwrap_or_default()
        }),
        active_character: runtime.active_character.clone(),
        log_healthy: runtime.log_path.as_ref().is_some_and(|path| path.is_file())
            && runtime.error.is_none(),
        error: runtime.error.clone(),
    }
}

fn persist_completed_encounters(runtime: &mut CombatRuntime) -> Result<(), String> {
    while let Some(encounter) = runtime.meter.take_completed_encounter() {
        if runtime.pending_history.len() >= MAX_PENDING_HISTORY_RETRIES {
            runtime.pending_history.pop_front();
            runtime.history_retry_overflow = true;
        }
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
    runtime.pending_detected_player_order.clear();
    Ok(())
}

fn queue_detected_characters(runtime: &mut CombatRuntime) {
    for player in runtime.meter.take_observed_players() {
        let key = player.name.trim().to_lowercase();
        if runtime.pending_detected_players.contains_key(&key) {
            runtime
                .pending_detected_player_order
                .retain(|pending| pending != &key);
        } else if runtime.pending_detected_players.len() >= MAX_PENDING_DETECTED_PLAYER_RETRIES {
            if let Some(oldest) = runtime.pending_detected_player_order.pop_front() {
                runtime.pending_detected_players.remove(&oldest);
            }
            runtime.history_retry_overflow = true;
        }
        runtime.pending_detected_player_order.push_back(key.clone());
        runtime.pending_detected_players.insert(key, player);
    }
}

fn forget_pending_detected_character(runtime: &mut CombatRuntime, name: &str) {
    let key = name.trim().to_lowercase();
    runtime.pending_detected_players.remove(&key);
    runtime
        .pending_detected_player_order
        .retain(|pending| pending != &key);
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

fn clear_encounter_history(runtime: &mut CombatRuntime) -> Result<bool, String> {
    persist_completed_encounters(runtime)?;
    runtime
        .history
        .as_mut()
        .ok_or_else(|| "Kikimeter history is unavailable".to_string())?
        .clear_encounters()
        .map_err(|error| error.to_string())
}

fn persist_kikimeter_history(runtime: &mut CombatRuntime) {
    let open_error = runtime
        .history
        .is_none()
        .then(|| runtime.history_error.clone())
        .flatten();
    let completion_error = persist_completed_encounters(runtime).err();
    let detection_error = persist_detected_characters(runtime).err();
    let overflow_error = runtime
        .history_retry_overflow
        .then(|| HISTORY_RETRY_OVERFLOW_ERROR.to_string());
    runtime.history_error = overflow_error
        .or(open_error)
        .or(completion_error)
        .or(detection_error);
}

fn normalized_existing_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        path.parent()
            .and_then(|parent| std::fs::canonicalize(parent).ok())
            .and_then(|parent| path.file_name().map(|name| parent.join(name)))
            .unwrap_or_else(|| path.to_path_buf())
    })
}

fn kikimeter_event_matches(event: &NotifyEvent, log_path: &Path) -> bool {
    let log_path = normalized_existing_path(log_path);
    !matches!(event.kind, NotifyEventKind::Access(_))
        && event.paths.iter().any(|path| {
            let path = normalized_existing_path(path);
            is_related_log_path(&log_path, &path)
                || log_path.parent().is_some_and(|parent| path == parent)
        })
}

/// The game log feeds the Kikimeter and everything announced at the start of a turn.
fn log_needed(config: &UserConfig) -> bool {
    config.kikimeter.enabled || config.souffleur.enabled || log_needed_for_turns(config)
}

fn install_kikimeter_log_source(
    runtime: &mut CombatRuntime,
    log_path: &Path,
    meter_enabled: bool,
) -> Result<(), String> {
    let (follower, opening) = LogFollower::open(log_path).map_err(|error| error.to_string())?;
    let mut turns = TurnTracker::default();
    for line in &opening.joins {
        turns.learn(line);
    }
    turns.resume(&opening.recovery);
    runtime.turns = turns;
    runtime.network_seen |= opening.network_seen_recently;
    runtime.active_entity = None;
    runtime.active_character = None;
    runtime.log_path = Some(log_path.to_path_buf());
    runtime.follower = Some(follower);
    if meter_enabled {
        if !opening.recovery.is_empty() {
            runtime.meter.reset();
        }
        runtime.stratfu_recovery = Some(opening.recovery.clone());
        apply_kikimeter_recovery(runtime, opening.recovery);
    }
    runtime.error = None;
    Ok(())
}

/// What one read of the game log changed.
#[derive(Default)]
struct LogRead {
    /// `None` when the log could not be read.
    facts: Option<BatchFacts>,
    /// Whether the Kikimeter has something new to show.
    meter_changed: bool,
}

fn read_combat_log(
    runtime: &mut CombatRuntime,
    configured_path: &Path,
    meter_enabled: bool,
) -> LogRead {
    let previous_error = runtime.error.clone();
    let mut installed = false;
    if runtime.follower.is_none() {
        if let Err(error) = install_kikimeter_log_source(runtime, configured_path, meter_enabled) {
            runtime.error = Some(format!("Unable to read Wakfu log: {error}"));
            return LogRead {
                facts: None,
                meter_changed: meter_enabled && previous_error != runtime.error,
            };
        }
        installed = true;
    }
    let Some(read) = runtime.follower.as_mut().map(LogFollower::read) else {
        return LogRead::default();
    };
    let batch = match read {
        Ok(batch) => batch,
        Err(error) => {
            runtime.error = Some(format!("Unable to follow Wakfu log: {error}"));
            return LogRead {
                facts: None,
                meter_changed: meter_enabled && previous_error != runtime.error,
            };
        }
    };
    runtime.error = None;
    let facts = split_batch(&mut runtime.turns, batch.lines);
    runtime.network_seen |= facts.network_seen;

    // The game writes network lines several times a second: alone, they change nothing here.
    let only_network = facts.network_seen && facts.combat_lines.is_empty();
    let retry_history = !only_network
        && (!runtime.pending_history.is_empty()
            || !runtime.pending_detected_players.is_empty()
            || runtime.history_error.is_some());
    let meter_changed = meter_enabled
        && (installed
            || batch.dropped_data
            || !facts.combat_lines.is_empty()
            || previous_error.is_some()
            || retry_history);
    if meter_changed {
        for line in &facts.combat_lines {
            runtime.meter.process_line(line);
        }
        queue_detected_characters(runtime);
        if batch.dropped_data {
            runtime.meter.mark_partial();
            runtime.error = Some(
                "Le journal Wakfu a dépassé la limite de lecture sûre ; les données de combat concernées peuvent être incomplètes"
                    .to_string(),
            );
        }
        persist_kikimeter_history(runtime);
        sync_active_identity_with_meter(runtime);
    }
    LogRead {
        facts: Some(facts),
        meter_changed,
    }
}

fn handle_kikimeter_log_event(
    app: &AppHandle,
    config: &Arc<ConfigStore>,
    combat: &Arc<RwLock<CombatRuntime>>,
    configured_path: &Path,
    event: notify::Result<NotifyEvent>,
) {
    let snapshot = config.snapshot();
    let meter_config = &snapshot.kikimeter;
    if !log_needed(&snapshot) || meter_config.log_path.as_deref() != Some(configured_path) {
        return;
    }

    let state = app.state::<AppState>();
    let now = Utc::now().timestamp().max(0) as u64;
    let settings = &snapshot.souffleur;
    let (before_alerts, before_view) = {
        let runtime = combat.read();
        (
            runtime.prompter.visible(&settings.characters),
            runtime
                .tally
                .view(&settings.characters, &settings.hunted, now),
        )
    };
    let (payloads, stratfu_recovery, facts, network_seen, in_fight) = match event {
        Ok(event) if kikimeter_event_matches(&event, configured_path) => {
            let mut runtime = combat.write();
            let previous_error = runtime.error.clone();
            let previous_history_error = runtime.history_error.clone();
            let previous_history_revision = runtime
                .history
                .as_ref()
                .map(CharacterHistoryStore::revision);
            let read = read_combat_log(&mut runtime, configured_path, meter_config.enabled);
            let payloads = read.meter_changed.then(|| {
                let history_changed = previous_history_revision
                    != runtime
                        .history
                        .as_ref()
                        .map(CharacterHistoryStore::revision);
                let health_changed = previous_error != runtime.error
                    || previous_history_error != runtime.history_error;
                (
                    kikimeter_live_payload(&runtime, history_changed),
                    (history_changed || health_changed)
                        .then(|| kikimeter_payload(meter_config, &runtime)),
                )
            });
            (
                payloads,
                runtime.stratfu_recovery.take(),
                read.facts,
                std::mem::take(&mut runtime.network_seen),
                runtime.turns.in_fight(),
            )
        }
        Ok(_) => return,
        Err(error) => {
            let mut runtime = combat.write();
            runtime.error = Some(format!("Unable to watch Wakfu log: {error}"));
            let payloads = meter_config.enabled.then(|| {
                (
                    kikimeter_live_payload(&runtime, false),
                    Some(kikimeter_payload(meter_config, &runtime)),
                )
            });
            let in_fight = runtime.turns.in_fight();
            (payloads, None, None, false, in_fight)
        }
    };

    let changed = {
        let mut runtime = combat.write();
        let mut activity = false;
        if let Some(facts) = &facts {
            for line in &facts.combat_lines {
                activity |= runtime.tally.observe(line, now);
                if settings.enabled {
                    runtime.prompter.observe(line, &settings.alerts);
                }
            }
        }
        if activity {
            if let Some(path) = &runtime.tally_path {
                if let Err(error) = runtime.tally.save(path) {
                    tracing::error!(%error, "failed to save session tally");
                }
            }
        }
        before_alerts != runtime.prompter.visible(&settings.characters)
            || before_view
                != runtime
                    .tally
                    .view(&settings.characters, &settings.hunted, now)
    };
    if changed {
        sync_souffleur_window(app);
        broadcast_souffleur(app);
    }

    // The window comes first: everything below is only display.
    if let Some(facts) = &facts {
        state.runtime.set_in_fight(in_fight);
        if let Some(turn) = &facts.last_turn {
            state
                .runtime
                .turn_started(turn.name.clone(), turn.controlled_by_ai);
        }
    }
    let turns = facts.as_ref().map_or(&[][..], |facts| &facts.turns);
    if network_seen || !turns.is_empty() {
        {
            let mut signal = state.turn_signal.lock();
            signal.network_seen(Instant::now());
            for turn in turns {
                signal.turn_read(turn, Instant::now(), Utc::now());
            }
        }
        broadcast_turn_follow(app);
    }

    let combat_lines = facts
        .as_ref()
        .filter(|_| meter_config.enabled)
        .map_or(&[][..], |facts| &facts.combat_lines);
    if stratfu_recovery.is_some() || !combat_lines.is_empty() {
        let stratfu_changed = {
            let mut stratfu = state.stratfu.lock();
            let before = serde_json::to_value(stratfu.payload()).ok();
            if let Some(lines) = stratfu_recovery {
                stratfu.recover(&lines);
            }
            for line in combat_lines {
                stratfu.process_line(line);
            }
            before != serde_json::to_value(stratfu.payload()).ok()
        };
        if stratfu_changed {
            broadcast_stratfu(app);
        }
    }
    if let Some((live_payload, main_payload)) = payloads {
        if meter_config.visible {
            let _ = app.emit_to("kikimeter", "kikimeter_snapshot", &live_payload);
        }
        if let Some(payload) = main_payload {
            let _ = app.emit_to("main", "kikimeter_snapshot", &payload);
        }
    }
}

/// WakFocus's own log settings, outside the game's directory.
fn turn_log_directory() -> std::io::Result<PathBuf> {
    let home = home_directory().unwrap_or_default();
    let own = turn_log::turn_log_dir(&home);
    if turn_log::java_option_is_usable(&own) {
        return Ok(own);
    }
    let user_id = wakfocus_core::private_dir::current_user_id()?;
    Ok(turn_log::turn_log_location(
        &home,
        &wakfocus_core::private_dir::shared_dir(),
        &user_id,
    ))
}

fn home_directory() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

fn prepare_turn_signal(state: &AppState) {
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let config = state.config.snapshot();
    let candidates = turn_log::game_dir_candidates(local_app_data.as_deref());
    let game = turn_log::find_game_dir(config.game_dir.as_deref(), &candidates);
    let error = if log_needed_for_turns(&config) {
        match turn_log_directory() {
            Ok(dir) => prepare_turn_log(
                game.as_deref(),
                &dir,
                &turn_log::turn_log_dir(&home_directory().unwrap_or_default()),
            ),
            Err(error) => Some(format!(
                "Impossible de préparer le réglage du signal : {error}"
            )),
        }
    } else {
        None
    };
    let mut signal = state.turn_signal.lock();
    signal.set_game_dir(game.as_deref());
    signal.set_error(error);
}

fn turn_follow_payload(state: &AppState) -> TurnFollowPayload {
    let config = state.config.snapshot();
    state.turn_signal.lock().payload(
        config.follow_turn,
        log_needed_for_turns(&config),
        Instant::now(),
    )
}

fn broadcast_turn_follow(app: &AppHandle) -> TurnFollowPayload {
    let state = app.state::<AppState>();
    let payload = turn_follow_payload(&state);
    let changed = state
        .turn_follow_sent
        .lock()
        .replace(payload.clone())
        .as_ref()
        != Some(&payload);
    if changed {
        let _ = app.emit_to("main", "turn_follow", &payload);
    }
    payload
}

/// Applies a change to one of the settings that depend on the start of a turn.
fn refresh_turn_settings(app: &AppHandle, state: &AppState) -> UserConfig {
    let config = state.config.snapshot();
    if log_needed(&config) != state.combat_watcher.lock().is_some() {
        configure_kikimeter_watcher(app);
    }
    if log_needed_for_turns(&config) {
        prepare_turn_signal(state);
    }
    broadcast_turn_follow(app);
    broadcast_config(app, &state.config)
}

fn apply_kikimeter_recovery(runtime: &mut CombatRuntime, recovered_lines: Vec<String>) {
    if !recovered_lines.is_empty() {
        for line in recovered_lines {
            runtime.meter.process_line(&line);
        }
        runtime.meter.mark_recovered_partial();
        queue_detected_characters(runtime);
        persist_kikimeter_history(runtime);
    }
}

const MAX_DIRECT_KIKIMETER_LOG_WATCHES: usize = 64;

#[cfg(unix)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct DirectWatchIdentity {
    device: u64,
    inode: u64,
}

#[cfg(unix)]
fn direct_watch_identity(path: &Path) -> Option<DirectWatchIdentity> {
    use std::os::unix::fs::MetadataExt;

    let metadata = std::fs::metadata(path).ok()?;
    Some(DirectWatchIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
    })
}

#[cfg(not(unix))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct DirectWatchIdentity {
    modified: std::time::SystemTime,
    length: u64,
}

#[cfg(not(unix))]
fn direct_watch_identity(path: &Path) -> Option<DirectWatchIdentity> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(DirectWatchIdentity {
        modified: metadata.modified().ok()?,
        length: metadata.len(),
    })
}

fn direct_kikimeter_log_watch_paths(parent: &Path, log_path: &Path) -> Vec<PathBuf> {
    let mut related_logs = std::fs::read_dir(parent)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_related_log_path(log_path, path))
        .map(|path| {
            let modified = std::fs::metadata(&path)
                .and_then(|metadata| metadata.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            (path == log_path, modified, path)
        })
        .collect::<Vec<_>>();
    related_logs.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| right.1.cmp(&left.1))
            .then_with(|| left.2.cmp(&right.2))
    });
    related_logs.truncate(MAX_DIRECT_KIKIMETER_LOG_WATCHES);
    related_logs
        .into_iter()
        .map(|(_, _, related_log)| related_log)
        .collect()
}

fn attach_direct_kikimeter_log_watches<F>(
    parent: &Path,
    log_path: &Path,
    mut watch: F,
) -> notify::Result<()>
where
    F: FnMut(&Path, RecursiveMode) -> notify::Result<()>,
{
    for related_log in direct_kikimeter_log_watch_paths(parent, log_path) {
        let _ = watch(&related_log, RecursiveMode::NonRecursive);
    }

    Ok(())
}

fn configure_kikimeter_runtime_source(
    runtime: &mut CombatRuntime,
    configured_path: &Path,
    meter_enabled: bool,
) {
    let already_followed = runtime.follower.is_some()
        && runtime
            .log_path
            .as_deref()
            .is_some_and(|path| is_related_log_path(configured_path, path));
    if already_followed {
        runtime.log_path = Some(configured_path.to_path_buf());
        return;
    }
    if let Err(error) = install_kikimeter_log_source(runtime, configured_path, meter_enabled) {
        runtime.log_path = None;
        runtime.follower = None;
        runtime.turns = TurnTracker::default();
        runtime.active_entity = None;
        runtime.active_character = None;
        runtime.meter.reset();
        runtime.error = Some(format!("Unable to read Wakfu log: {error}"));
    }
}

fn start_kikimeter_watcher<F>(
    parent: PathBuf,
    initial_log_path: PathBuf,
    on_event: F,
) -> Result<KikimeterWatcher, String>
where
    F: FnMut(notify::Result<NotifyEvent>) -> Option<PathBuf> + Send + 'static,
{
    let (refreshes, refresh_receiver) = mpsc::sync_channel(1);
    let parent_refreshes = refreshes.clone();
    let direct_refreshes = refreshes.clone();
    let manager_refreshes = refreshes.clone();
    let stop_requested = Arc::new(AtomicBool::new(false));
    let watcher_stop_requested = Arc::clone(&stop_requested);
    let active_log_path = Arc::new(RwLock::new(initial_log_path.clone()));
    let direct_active_log_path = Arc::clone(&active_log_path);
    let manager_active_log_path = Arc::clone(&active_log_path);
    let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
    let thread = thread::Builder::new()
        .name("wakfocus-kikimeter-watcher".to_string())
        .spawn(move || {
            let parent_watcher = start_parent_directory_watcher(&parent, parent_refreshes);
            let on_event = Arc::new(Mutex::new(on_event));
            let direct_on_event = Arc::clone(&on_event);
            let log_watcher = Watcher::new(
                move |event: notify::Result<NotifyEvent>| {
                    let next_log_path = direct_on_event.lock()(event);
                    if update_active_watched_log(&direct_active_log_path, next_log_path) {
                        request_kikimeter_watch_refresh(&direct_refreshes);
                    }
                },
                NotifyConfig::default(),
            )
            .and_then(|mut watcher: KikimeterLogWatcher| {
                let mut watched_paths = HashMap::new();
                attach_direct_kikimeter_log_watches(&parent, &initial_log_path, |path, mode| {
                    let result = watcher.watch(path, mode);
                    if result.is_ok() {
                        if let Some(identity) = direct_watch_identity(path) {
                            watched_paths.insert(path.to_path_buf(), identity);
                        } else {
                            let _ = watcher.unwatch(path);
                        }
                    }
                    result
                })?;
                Ok((watcher, watched_paths))
            })
            .map_err(|error| error.to_string());

            let (_parent_watcher, mut log_watcher, mut watched_paths) = match parent_watcher
                .and_then(|parent_watcher| {
                    log_watcher.map(|(log_watcher, watched_paths)| {
                        (parent_watcher, log_watcher, watched_paths)
                    })
                }) {
                Ok(watchers) => {
                    let _ = ready_sender.send(Ok(()));
                    watchers
                }
                Err(error) => {
                    let _ = ready_sender.send(Err(error.to_string()));
                    return;
                }
            };

            while refresh_receiver.recv().is_ok() {
                if watcher_stop_requested.load(Ordering::Acquire) {
                    break;
                }
                let active_log_path = manager_active_log_path.read().clone();
                let desired_paths = direct_kikimeter_log_watch_paths(&parent, &active_log_path);
                let desired_set = desired_paths.iter().cloned().collect::<HashSet<_>>();
                let stale_paths = watched_paths
                    .iter()
                    .filter_map(|(path, watched_identity)| {
                        let current_identity = direct_watch_identity(path);
                        (!desired_set.contains(path)
                            || current_identity.as_ref() != Some(watched_identity))
                        .then(|| path.clone())
                    })
                    .collect::<Vec<_>>();
                for stale_path in stale_paths {
                    let _ = log_watcher.unwatch(&stale_path);
                    watched_paths.remove(&stale_path);
                }
                for path in desired_paths {
                    if watched_paths.contains_key(&path) {
                        continue;
                    }
                    if log_watcher
                        .watch(&path, RecursiveMode::NonRecursive)
                        .is_ok()
                    {
                        if let Some(identity) = direct_watch_identity(&path) {
                            watched_paths.insert(path, identity);
                        } else {
                            let _ = log_watcher.unwatch(&path);
                        }
                    }
                }
                let next_log_path = on_event.lock()(Ok(NotifyEvent {
                    kind: NotifyEventKind::Any,
                    paths: vec![parent.clone()],
                    attrs: Default::default(),
                }));
                if update_active_watched_log(&manager_active_log_path, next_log_path) {
                    request_kikimeter_watch_refresh(&manager_refreshes);
                }
            }
        })
        .map_err(|error| error.to_string())?;

    match ready_receiver.recv() {
        Ok(Ok(())) => Ok(KikimeterWatcher {
            refreshes,
            stop_requested,
            thread: Some(thread),
        }),
        Ok(Err(error)) => {
            let _ = thread.join();
            Err(error)
        }
        Err(error) => {
            let _ = thread.join();
            Err(format!("Unable to start Wakfu log watcher: {error}"))
        }
    }
}

fn configure_kikimeter_watcher(app: &AppHandle) {
    let state = app.state::<AppState>();
    let config = state.config.snapshot();
    let meter_config = &config.kikimeter;

    if !log_needed(&config) {
        state.combat_watcher.lock().take();
        state.combat.write().follower = None;
        state.runtime.set_in_fight(false);
        return;
    }

    let Some(configured_path) = meter_config.log_path.clone().or_else(discover_log_file) else {
        state.combat_watcher.lock().take();
        let mut runtime = state.combat.write();
        runtime.log_path = None;
        runtime.follower = None;
        runtime.error = Some("Unable to locate the Wakfu combat log".to_string());
        return;
    };
    if meter_config.log_path.is_none() {
        state
            .config
            .set_kikimeter_log_path(Some(configured_path.clone()));
    }
    let Some(parent) = configured_path.parent().map(PathBuf::from) else {
        state.combat_watcher.lock().take();
        let mut runtime = state.combat.write();
        runtime.error = Some("Wakfu combat log has no parent directory".to_string());
        return;
    };
    let (recovery, network_seen, in_fight) = {
        let mut runtime = state.combat.write();
        configure_kikimeter_runtime_source(&mut runtime, &configured_path, meter_config.enabled);
        (
            runtime.stratfu_recovery.take(),
            std::mem::take(&mut runtime.network_seen),
            runtime.turns.in_fight(),
        )
    };
    state.runtime.set_in_fight(in_fight);
    if network_seen {
        state.turn_signal.lock().network_seen(Instant::now());
    }
    if let Some(lines) = recovery {
        state.stratfu.lock().recover(&lines);
        broadcast_stratfu(app);
    }
    let event_app = app.clone();
    let event_config = Arc::clone(&state.config);
    let event_combat = Arc::clone(&state.combat);
    let event_path = configured_path.clone();
    let watcher = start_kikimeter_watcher(parent, configured_path, move |event| {
        handle_kikimeter_log_event(&event_app, &event_config, &event_combat, &event_path, event);
        event_combat
            .read()
            .log_path
            .clone()
            .or_else(|| Some(event_path.clone()))
    });

    match watcher {
        Ok(watcher) => {
            *state.combat_watcher.lock() = Some(watcher);
        }
        Err(error) => {
            state.combat_watcher.lock().take();
            let mut runtime = state.combat.write();
            runtime.follower = None;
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

fn broadcast_stratfu(app: &AppHandle) -> stratfu::Payload {
    let payload = app.state::<AppState>().stratfu.lock().payload();
    let _ = app.emit_to("kikimeter", "stratfu-state", &payload);
    payload
}

static REFRESH_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn refresh_stratfu(app: &AppHandle, manual: bool) -> stratfu::Payload {
    let _guard = REFRESH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use wakfocus_dungeons::catalog::{fetch, stamp, CATALOG_URL, VERSION_URL};
    let dir = app.state::<AppState>().stratfu.lock().store.dir.clone();
    if !wakfocus_dungeons::daily::begin_check(&dir, Utc::now(), manual) {
        return app.state::<AppState>().stratfu.lock().payload();
    }
    let version = fetch(VERSION_URL);
    let catalog = if version.is_ok() {
        fetch(CATALOG_URL)
    } else {
        Err("version indisponible".into())
    };
    app.state::<AppState>()
        .stratfu
        .lock()
        .refresh(version, catalog);
    let mut store = wakfocus_dungeons::monsters::MonsterStore::new(dir);
    store.refresh(&fetch, &stamp);
    app.state::<AppState>().stratfu.lock().apply_monsters(store);
    broadcast_stratfu(app)
}

#[tauri::command]
fn get_stratfu_state(state: State<'_, AppState>) -> stratfu::Payload {
    state.stratfu.lock().payload()
}

#[tauri::command]
fn get_dungeon_catalog(state: State<'_, AppState>) -> String {
    state.stratfu.lock().catalog.raw.clone()
}

#[tauri::command]
fn get_monster_sheets(state: State<'_, AppState>) -> String {
    state.stratfu.lock().monster_data.raw.clone()
}

#[tauri::command]
async fn refresh_dungeon_catalog(app_handle: AppHandle) -> Result<stratfu::Payload, String> {
    tauri::async_runtime::spawn_blocking(move || refresh_stratfu(&app_handle, true))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn select_dungeon(
    slug: Option<String>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<stratfu::Payload, String> {
    {
        let mut stratfu = state.stratfu.lock();
        if let Some(ref slug) = slug {
            if !stratfu.catalog.dungeons.iter().any(|d| &d.slug == slug) {
                return Err("Donjon inconnu".into());
            }
        }
        stratfu.manual = slug;
    }
    Ok(broadcast_stratfu(&app_handle))
}

#[tauri::command]
fn set_stratfu_expanded(expanded: bool, state: State<'_, AppState>) -> UserConfig {
    state.config.set_stratfu_expanded(expanded);
    state.config.snapshot()
}

#[tauri::command]
fn set_kikimeter_content_height(
    height: f64,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<(), String> {
    if !height.is_finite() {
        return Err("Hauteur invalide".into());
    }
    *state.kikimeter_content_height.lock() = height.clamp(260.0, 2400.0);
    sync_kikimeter_window(&app_handle, &state.config.snapshot().kikimeter);
    position_kikimeter_handle(&app_handle);
    Ok(())
}

#[derive(Clone, Serialize)]
struct SouffleurPayload {
    voice: bool,
    alerts: Vec<Alert>,
    session: TallyView,
}

fn tally_view(runtime: &CombatRuntime, config: &SouffleurConfig, now: u64) -> TallyView {
    let mut view = runtime.tally.view(&config.characters, &config.hunted, now);
    if let Some(history) = &runtime.history {
        let characters = history.snapshot().characters;
        for xp in &mut view.xp {
            if let Some(character) = characters
                .iter()
                .find(|c| canonical_name(&c.name) == canonical_name(&xp.name))
            {
                xp.breed = character.class_override.or(character.detected_breed);
            }
        }
    }
    view
}

fn souffleur_payload(state: &AppState) -> SouffleurPayload {
    let config = state.config.snapshot().souffleur;
    let runtime = state.combat.read();
    SouffleurPayload {
        voice: config.voice,
        alerts: runtime.prompter.visible(&config.characters),
        session: tally_view(&runtime, &config, Utc::now().timestamp().max(0) as u64),
    }
}

fn broadcast_souffleur(app: &AppHandle) {
    let payload = souffleur_payload(&app.state::<AppState>());
    let _ = app.emit_to("souffleur", "souffleur", payload.clone());
    let _ = app.emit_to("souffleur-detail", "souffleur", payload);
}

#[tauri::command]
fn get_souffleur(state: State<'_, AppState>) -> SouffleurPayload {
    souffleur_payload(&state)
}

#[tauri::command]
fn set_souffleur(
    enabled: bool,
    voice: bool,
    click_through: bool,
    alerts: Vec<AlertKind>,
    hunted: Vec<String>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    let enabled_changed = state.config.snapshot().souffleur.enabled != enabled;
    let alerts = alerts.into_iter().collect();
    state
        .config
        .set_souffleur(enabled, voice, click_through, alerts, hunted);
    let config = state.config.snapshot();
    state
        .combat
        .write()
        .prompter
        .retain(&config.souffleur.alerts);
    if enabled_changed {
        configure_kikimeter_watcher(&app_handle);
    }
    sync_souffleur_window(&app_handle);
    broadcast_souffleur(&app_handle);
    broadcast_config(&app_handle, &state.config)
}

fn position_souffleur_window(app: &AppHandle) {
    let Some(window) = app.get_window("souffleur") else {
        return;
    };
    let config = app.state::<AppState>().config.snapshot();
    // Logical coordinates throughout (macOS's own space): with a Retina and a standard screen,
    // physical ones are converted with the scale of whichever screen the window starts on.
    // The Physical* types below only carry those numbers into recover_kikimeter_position.
    let logical = |monitor: &tauri::Monitor| {
        let scale = monitor.scale_factor();
        let position = monitor.position().to_logical::<i32>(scale);
        let size = monitor.size().to_logical::<u32>(scale);
        (
            PhysicalPosition::new(position.x, position.y),
            PhysicalSize::new(size.width, size.height),
        )
    };
    let desired = config
        .souffleur
        .position
        .map(|p| PhysicalPosition::new(p.x, p.y))
        .or_else(|| {
            let (position, size) = logical(&window.primary_monitor().ok().flatten()?);
            Some(PhysicalPosition::new(
                position.x + size.width as i32 - 250,
                position.y + (size.height / 4) as i32,
            ))
        });
    if let Some(desired) = desired {
        let monitors: Vec<_> = window
            .available_monitors()
            .unwrap_or_default()
            .iter()
            .map(logical)
            .collect();
        let position = recover_kikimeter_position(desired, PhysicalSize::new(240, 88), &monitors);
        let _ = window.set_position(tauri::LogicalPosition::new(position.x, position.y));
        app.state::<AppState>()
            .config
            .set_souffleur_position(Some(WindowPosition {
                x: position.x,
                y: position.y,
            }));
    }
}

fn souffleur_rail_height(alerts: usize, hunted: usize) -> f64 {
    (40 + 48 * alerts.max(1) + 24 + 28 * (2 + hunted)) as f64
}

fn souffleur_detail_height(open: bool, loot: usize, xp: usize, available: f64) -> f64 {
    if open {
        ((116 + 24 * (loot.max(1) + xp.max(1))) as f64)
            .min(640.0)
            .min(available)
            .max(32.0)
    } else {
        32.0
    }
}

#[tauri::command]
fn set_souffleur_detail(open: bool, state: State<'_, AppState>, app_handle: AppHandle) {
    state.souffleur_detail_open.store(open, Ordering::Release);
    sync_souffleur_window(&app_handle);
}

fn sync_souffleur_detail(app: &AppHandle, x: i32, y: i32) {
    let Some(detail) = app.get_window("souffleur-detail") else {
        return;
    };
    let state = app.state::<AppState>();
    let config = state.config.snapshot().souffleur;
    let runtime = state.combat.read();
    let rail_height = souffleur_rail_height(
        runtime.prompter.visible(&config.characters).len(),
        config.hunted.len(),
    );
    let view = tally_view(&runtime, &config, Utc::now().timestamp().max(0) as u64);
    drop(runtime);
    let top = f64::from(y) + rail_height + 4.0;
    let available = detail
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .find_map(|monitor| {
            let scale = monitor.scale_factor();
            let pos = monitor.position().to_logical::<f64>(scale);
            let size = monitor.size().to_logical::<f64>(scale);
            (f64::from(x) >= pos.x
                && f64::from(x) < pos.x + size.width
                && top >= pos.y
                && top < pos.y + size.height)
                .then_some(pos.y + size.height - top)
        })
        .unwrap_or(32.0);
    let height = souffleur_detail_height(
        state.souffleur_detail_open.load(Ordering::Acquire),
        view.loot.len(),
        view.xp.len(),
        available,
    );
    let _ = detail.set_size(LogicalSize::new(240.0, height));
    let _ = detail.set_position(tauri::LogicalPosition::new(f64::from(x), top));
    if kikimeter_should_be_visible(config.enabled, state.runtime.is_wakfu_foreground()) {
        let _ = detail.show();
    } else {
        let _ = detail.hide();
    }
}

fn sync_souffleur_window(app: &AppHandle) {
    let state = app.state::<AppState>();
    let config = state.config.snapshot();
    let count = state
        .combat
        .read()
        .prompter
        .visible(&config.souffleur.characters)
        .len();
    if let Some(window) = app.get_window("souffleur") {
        let _ = window.set_ignore_cursor_events(config.souffleur.click_through);
        let _ = window.set_size(LogicalSize::new(
            240.0,
            souffleur_rail_height(count, config.souffleur.hunted.len()),
        ));
        // Restore the top after resizing: AppKit retains the bottom of hidden windows.
        let position = config.souffleur.position.or_else(|| {
            let p = window
                .outer_position()
                .ok()?
                .to_logical::<i32>(window.scale_factor().ok()?);
            Some(WindowPosition { x: p.x, y: p.y })
        });
        if let Some(p) = position {
            let _ = window.set_position(tauri::LogicalPosition::new(p.x, p.y));
            sync_souffleur_detail(app, p.x, p.y);
        }
        let _ = window.set_always_on_top(true);
        if kikimeter_should_be_visible(
            config.souffleur.enabled,
            state.runtime.is_wakfu_foreground(),
        ) {
            let _ = window.show();
        } else {
            let _ = window.hide();
        }
    }
}

fn sync_kikimeter_window(app: &AppHandle, config: &KikimeterConfig) {
    let scale = f64::from(config.scale) / 100.0;
    let state = app.state::<AppState>();
    let visible = kikimeter_should_be_visible(config.visible, state.runtime.is_wakfu_foreground());
    if let Some(window) = app.get_window("kikimeter") {
        let height = (*state.kikimeter_content_height.lock()).clamp(260.0, 2400.0);
        let current = window.outer_position().ok();
        let desired = config
            .position
            .map(|p| PhysicalPosition::new(p.x, p.y))
            .or_else(|| {
                let mut anchor = state.kikimeter_unsaved_anchor.lock();
                if anchor.is_none() {
                    *anchor = current;
                }
                *anchor
            });
        let _ = window.set_size(LogicalSize::new(420.0 * scale, height * scale));
        if let Some(desired) = desired {
            let dpi = window.scale_factor().unwrap_or(1.0);
            let size = PhysicalSize::new(
                (420.0 * scale * dpi).round() as u32,
                (height * scale * dpi).round() as u32,
            );
            let recovered = recover_kikimeter_position(desired, size, &monitor_bounds(&window));
            if current != Some(recovered) {
                *state.kikimeter_programmatic_position.lock() = Some(recovered);
                if window.set_position(recovered).is_err() {
                    *state.kikimeter_programmatic_position.lock() = None;
                }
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

fn frame_to_rgba(frame: FrameBuffer) -> RegionCapture {
    let expected = frame.width as usize * frame.height as usize * 4;
    let mut packed = Vec::with_capacity(expected);
    let row_bytes = frame.width as usize * 4;
    let height = frame.height as usize;
    let stride = frame.pixels.len().checked_div(height).unwrap_or(row_bytes);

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

    for chunk in packed.as_chunks_mut::<4>().0 {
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

    let wakfu: Vec<WindowInfo> = candidates
        .iter()
        .filter(|win| win.title.to_lowercase().contains("wakfu"))
        .cloned()
        .collect();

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

fn serialize_runtime(snapshot: RuntimeSnapshot) -> FrontendRuntimeSnapshot {
    FrontendRuntimeSnapshot {
        permission: snapshot.permission,
        ocr_models_missing: snapshot.ocr_models_missing,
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
        in_fight: window.in_fight,
        screen: window.screen,
    }
}

fn require_ocr(method: TurnMethod) -> Result<(), String> {
    if method == TurnMethod::Ocr {
        Ok(())
    } else {
        Err("Choisissez la méthode OCR pour calibrer.".into())
    }
}

fn capture_ocr(
    platform: &dyn Platform,
    method: TurnMethod,
    handle: WindowHandle,
    region: CaptureRegion,
) -> Result<FrameBuffer, String> {
    require_ocr(method)?;
    platform.capture_region(handle, region).map_err(|_| {
        "Impossible de capturer la fenêtre. Vérifiez les autorisations puis réessayez.".to_string()
    })
}

#[tauri::command]
fn set_turn_method(
    method: TurnMethod,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> UserConfig {
    state.config.set_turn_method(method);
    #[cfg(target_os = "macos")]
    if method == TurnMethod::Ocr {
        ensure_screen_capture_permission();
    }
    refresh_turn_settings(&app_handle, &state)
}

#[tauri::command]
fn get_calibration_context(state: State<'_, AppState>) -> Result<CalibrationContext, String> {
    require_ocr(state.config.snapshot().turn_method)?;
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
    require_ocr(state.config.snapshot().turn_method)?;
    let window = select_wakfu_window(&state.platform, handle)?;
    let frame = capture_ocr(
        &*state.platform,
        state.config.snapshot().turn_method,
        window.handle,
        region.clamp(&window.bounds),
    )?;
    Ok(frame_to_rgba(frame))
}

#[tauri::command]
fn save_pass_region(
    region: Option<CaptureRegion>,
    window_handle: Option<u64>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<UserConfig, String> {
    require_ocr(state.config.snapshot().turn_method)?;
    let (stored_region, pass_template) = if let Some(region) = region {
        let window = select_wakfu_window(&state.platform, window_handle)?;
        let clamped_region = region.clamp(&window.bounds);
        let template_size = state.config.snapshot().detection.pass_template_size;
        let pass_template = capture_ocr(
            &*state.platform,
            state.config.snapshot().turn_method,
            window.handle,
            clamped_region,
        )?;
        let pass_template = Some(
            wakfocus_core::config::PassTemplate::from_frame_with_size(
                &pass_template,
                template_size,
            )
            .ok_or_else(|| "Impossible de lire la zone. Sélectionnez-la à nouveau.".to_string())?,
        );
        (Some(clamped_region), pass_template)
    } else {
        (None, None)
    };

    state.config.set_pass_region(stored_region);
    state.config.set_pass_template(pass_template);

    let snapshot = broadcast_config(&app_handle, &state.config);
    let message = if snapshot.detection.pass_region.is_some() {
        "Zone « Passer » enregistrée."
    } else {
        "Zone « Passer » réinitialisée."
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
    require_ocr(state.config.snapshot().turn_method)?;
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
    require_ocr(state.config.snapshot().turn_method)?;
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
    require_ocr(state.config.snapshot().turn_method)?;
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
    require_ocr(state.config.snapshot().turn_method)?;
    let size = state.config.set_pass_template_size(value);

    // Try to regenerate template with new size using current region.
    let snapshot = state.config.snapshot();
    let window = select_wakfu_window(&state.platform, None)?;
    let (region, _) = resolved_pass_region(&window.bounds, &snapshot);
    let frame = capture_ocr(
        &*state.platform,
        state.config.snapshot().turn_method,
        window.handle,
        region,
    )?;
    let pass_template = wakfocus_core::config::PassTemplate::from_frame_with_size(&frame, size)
        .ok_or_else(|| "Impossible de lire la zone. Sélectionnez-la à nouveau.".to_string())?;
    state.config.set_pass_template(Some(pass_template));

    let snapshot = broadcast_config(&app_handle, &state.config);
    emit_status(
        &app_handle,
        &format!("Taille du modèle « Passer » définie sur {size} pixels."),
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
fn get_initial_state(state: State<'_, AppState>, app_handle: AppHandle) -> InitialState {
    let snapshot = state.config.snapshot();
    let aux_visible = snapshot.aux_window.visible;
    sync_aux_window_visibility(&app_handle, aux_visible, &state.aux_visible);
    apply_overlay_position(&app_handle, &snapshot);

    InitialState {
        config: snapshot,
        runtime: serialize_runtime(state.runtime.snapshot()),
        logs: state.journal.lock().iter().cloned().collect(),
        aux_visible,
    }
}

#[tauri::command]
fn set_follow_turn(
    enabled: bool,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> TurnFollowPayload {
    state.config.set_follow_turn(enabled);
    refresh_turn_settings(&app_handle, &state);
    turn_follow_payload(&state)
}

#[tauri::command]
fn get_turn_follow(state: State<'_, AppState>) -> TurnFollowPayload {
    prepare_turn_signal(&state);
    turn_follow_payload(&state)
}

#[tauri::command]
fn set_game_dir(
    path: String,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<TurnFollowPayload, String> {
    let dir = turn_log::game_dir_in(Path::new(&path)).ok_or_else(|| "Wakfu n'est pas dans ce dossier. Choisissez le dossier « Wakfu » créé par l'Ankama Launcher.".to_string())?;
    state.config.set_game_dir(Some(dir));
    prepare_turn_signal(&state);
    let payload = broadcast_turn_follow(&app_handle);
    broadcast_config(&app_handle, &state.config);
    Ok(payload)
}

#[tauri::command]
fn finish_setup(state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.finish_setup();
    broadcast_config(&app_handle, &state.config)
}

#[tauri::command]
fn toggle_notify(state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.toggle_notify_user();
    refresh_turn_settings(&app_handle, &state)
}

#[tauri::command]
fn toggle_notify_end(state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.toggle_notify_user_end_turn();
    refresh_turn_settings(&app_handle, &state)
}

#[tauri::command]
fn toggle_sound(state: State<'_, AppState>, app_handle: AppHandle) -> UserConfig {
    state.config.toggle_enable_song();
    refresh_turn_settings(&app_handle, &state)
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
    reset_kikimeter_encounter(&mut state.combat.write());
    broadcast_kikimeter(&app_handle, &state)
}

#[tauri::command]
fn clear_kikimeter_fight_history(
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<KikimeterStatePayload, String> {
    clear_encounter_history(&mut state.combat.write())?;
    Ok(broadcast_kikimeter(&app_handle, &state))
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
    broadcast_souffleur(&app_handle);
    Ok(broadcast_kikimeter(&app_handle, &state))
}

#[tauri::command]
fn set_kikimeter_character_appearance(
    name: String,
    sex: Option<String>,
    hair_color: Option<String>,
    skin_color: Option<String>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<KikimeterStatePayload, String> {
    let sex = match sex.as_deref() {
        None => None,
        Some("male") => Some(wakfocus_combat_meter::Sex::Male),
        Some("female") => Some(wakfocus_combat_meter::Sex::Female),
        _ => return Err("Sexe invalide".to_string()),
    };
    let mut runtime = state.combat.write();
    let history = runtime
        .history
        .as_mut()
        .ok_or_else(|| "Kikimeter history is unavailable".to_string())?;
    let updated = history
        .set_appearance(&name, sex, hair_color, skin_color)
        .map_err(|error| error.to_string())?;
    if !updated {
        return Err("Personnage Kikimeter introuvable ou couleur invalide".to_string());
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

    struct CaptureProbe(std::sync::atomic::AtomicUsize);
    impl Platform for CaptureProbe {
        fn name(&self) -> &'static str {
            "probe"
        }
        fn foreground_identity(&self) -> anyhow::Result<Option<String>> {
            Ok(None)
        }
        fn enumerate_windows(&self) -> anyhow::Result<Vec<WindowInfo>> {
            Ok(vec![])
        }
        fn focus_window(&self, _: WindowHandle) -> anyhow::Result<()> {
            Ok(())
        }
        fn capture_region(&self, _: WindowHandle, _: CaptureRegion) -> anyhow::Result<FrameBuffer> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(FrameBuffer {
                width: 1,
                height: 1,
                pixels: vec![0; 4],
            })
        }
    }
    #[test]
    fn journal_refuses_calibration() {
        assert_eq!(
            require_ocr(TurnMethod::Journal).unwrap_err(),
            "Choisissez la méthode OCR pour calibrer."
        );
        let platform = CaptureProbe(std::sync::atomic::AtomicUsize::new(0));
        let region = CaptureRegion {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        assert!(capture_ocr(&platform, TurnMethod::Journal, WindowHandle(1), region).is_err());
        assert_eq!(platform.0.load(Ordering::SeqCst), 0);
        assert!(capture_ocr(&platform, TurnMethod::Ocr, WindowHandle(1), region).is_ok());
        assert_eq!(platform.0.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn calibration_commands_are_registered() {
        let source = include_str!("main.rs");
        let handler = source
            .split(".invoke_handler(tauri::generate_handler![")
            .nth(1)
            .unwrap()
            .split("])")
            .next()
            .unwrap();
        for command in [
            "get_calibration_context",
            "capture_calibration_region",
            "save_pass_region",
            "save_player_name_region",
            "save_timeline_region",
            "save_pa_pm_region",
            "set_match_threshold",
            "set_pass_detection_enabled",
            "set_scan_interval",
            "set_ocr_sample_interval",
            "set_ocr_confirmations",
            "set_template_size",
            "set_ocr_enabled",
            "save_profile",
            "load_profile",
            "delete_profile",
            "set_turn_method",
        ] {
            assert!(
                handler
                    .lines()
                    .any(|line| line.trim().trim_end_matches(',') == command),
                "{command} is not registered"
            );
        }
    }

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

    struct FakePlatform {
        calls: Mutex<Vec<WindowHandle>>,
        fail: bool,
    }
    impl Platform for FakePlatform {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn foreground_identity(&self) -> anyhow::Result<Option<String>> {
            Ok(None)
        }
        fn enumerate_windows(&self) -> anyhow::Result<Vec<WindowInfo>> {
            Ok(Vec::new())
        }
        fn capture_region(&self, _: WindowHandle, _: CaptureRegion) -> anyhow::Result<FrameBuffer> {
            anyhow::bail!("not supported")
        }
        fn focus_window(&self, handle: WindowHandle) -> anyhow::Result<()> {
            self.calls.lock().push(handle);
            if self.fail {
                anyhow::bail!("focus failed");
            }
            Ok(())
        }
    }
    #[test]
    fn follow_turn_focuses_only_when_enabled_and_repeats_same_handle() {
        let platform = FakePlatform {
            calls: Mutex::new(Vec::new()),
            fail: false,
        };
        let last = RwLock::new(None);
        let handle = WindowHandle(42);
        assert_eq!(follow_player_turn(&platform, true, handle, &last), Ok(true));
        assert_eq!(*platform.calls.lock(), vec![handle]);
        assert_eq!(*last.read(), Some(handle));
        assert_eq!(
            follow_player_turn(&platform, false, handle, &last),
            Ok(false)
        );
        assert_eq!(*platform.calls.lock(), vec![handle]);
        assert_eq!(follow_player_turn(&platform, true, handle, &last), Ok(true));
        assert_eq!(*platform.calls.lock(), vec![handle, handle]);
    }
    #[test]
    fn follow_turn_failure_preserves_last_focused() {
        let platform = FakePlatform {
            calls: Mutex::new(Vec::new()),
            fail: true,
        };
        let last = RwLock::new(Some(WindowHandle(7)));
        assert!(follow_player_turn(&platform, true, WindowHandle(42), &last).is_err());
        assert_eq!(*platform.calls.lock(), vec![WindowHandle(42)]);
        assert_eq!(*last.read(), Some(WindowHandle(7)));
    }

    use std::io::Write;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};
    use tauri::PhysicalSize;

    #[test]
    fn journal_keeps_latest_hundred_and_formats_turns() {
        let journal = Mutex::new(VecDeque::new());
        for n in 0..101 {
            push_journal(&journal, n.to_string());
        }
        let entries = journal.lock();
        assert_eq!(entries.len(), 100);
        assert_eq!(entries.front().unwrap(), "100");
        assert_eq!(entries.back().unwrap(), "1");
        let payload = TurnEventPayload {
            kind: "player_turn",
            character_name: Some("Nim-Aster".into()),
            timestamp: "2026-12-22T12:00:00Z".into(),
            window_handle: None,
            window_title: None,
            permission: None,
        };
        assert_eq!(
            journal_event(&payload).as_deref(),
            Some("2026-12-22T12:00:00Z\tplayer_turn\tNim-Aster")
        );
    }

    #[test]
    fn unreadable_session_does_not_get_overwritten() {
        let log = GameLog::new("session-protection");
        let path = log.directory.join("session.json");
        std::fs::write(&path, b"invalid").unwrap();
        std::fs::write(log.directory.join("session.json.corrupt"), b"backup").unwrap();
        let runtime = CombatRuntime::new(log.directory.join("kikimeter-history.json"));
        assert!(runtime.tally_path.is_none());
        assert_eq!(std::fs::read(path).unwrap(), b"invalid");
    }

    #[test]
    fn souffleur_window_heights_follow_content_and_screen_space() {
        assert_eq!(souffleur_rail_height(0, 0), 168.0);
        assert_eq!(souffleur_rail_height(3, 2), 320.0);
        assert_eq!(souffleur_detail_height(false, 10, 10, 900.0), 32.0);
        assert_eq!(souffleur_detail_height(true, 0, 0, 900.0), 164.0);
        assert_eq!(souffleur_detail_height(true, 10, 10, 900.0), 596.0);
        assert_eq!(souffleur_detail_height(true, 30, 10, 900.0), 640.0);
        assert_eq!(souffleur_detail_height(true, 2, 2, 150.0), 150.0);
        assert_eq!(souffleur_detail_height(true, 2, 2, 10.0), 32.0);
    }

    #[test]
    fn automatic_visibility_preserves_the_user_preference() {
        assert!(kikimeter_should_be_visible(true, true));
        assert!(!kikimeter_should_be_visible(true, false));
        assert!(!kikimeter_should_be_visible(false, true));
        assert!(!kikimeter_should_be_visible(false, false));
    }

    #[test]
    fn the_log_is_read_for_the_kikimeter_or_any_turn_setting() {
        let mut config = UserConfig::default();
        config.kikimeter.enabled = false;
        config.follow_turn = false;
        config.notify_user = false;
        config.notify_user_end_turn = false;
        config.enable_song = false;
        assert!(log_needed(&config));
        config.souffleur.enabled = false;
        assert!(!log_needed(&config));
        config.follow_turn = true;
        assert!(log_needed(&config));
        config.follow_turn = false;
        config.kikimeter.enabled = true;
        assert!(log_needed(&config));
    }

    #[test]
    fn kikimeter_reacts_to_the_watched_log_and_numbered_siblings() {
        let watched = PathBuf::from("/tmp/wakfu.log");
        let matching = NotifyEvent::new(NotifyEventKind::Any).add_path(watched.clone());
        let numbered =
            NotifyEvent::new(NotifyEventKind::Any).add_path(PathBuf::from("/tmp/wakfu.log.1"));
        let unrelated =
            NotifyEvent::new(NotifyEventKind::Any).add_path(PathBuf::from("/tmp/other.log"));

        assert!(kikimeter_event_matches(&matching, &watched));
        assert!(kikimeter_event_matches(&numbered, &watched));
        assert!(!kikimeter_event_matches(&unrelated, &watched));
    }

    struct GameLog {
        directory: PathBuf,
        path: PathBuf,
    }

    impl GameLog {
        fn new(label: &str) -> Self {
            let directory = std::env::temp_dir().join(format!(
                "wakfocus-{label}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&directory).unwrap();
            let path = directory.join("wakfu.log");
            std::fs::write(&path, "").unwrap();
            Self { directory, path }
        }

        fn numbered(&self) -> PathBuf {
            self.directory.join("wakfu.log.1")
        }

        fn append(&self, path: &Path, lines: &[String]) {
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .unwrap();
            for line in lines {
                writeln!(file, "{line}").unwrap();
            }
        }

        fn runtime(&self) -> CombatRuntime {
            CombatRuntime::new(self.directory.join("history.json"))
        }
    }

    impl Drop for GameLog {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.directory);
        }
    }

    fn join_line(second: u32, id: i64, name: &str, ai: bool) -> String {
        format!("INFO 15:12:{second:02},000 [AWT-EventQueue-0] - [_FL_] fightId=9001 {name} breed : 8 [{id}] isControlledByAI={ai} obstacleId : 1")
    }

    fn turn_line(second: u32, id: i64) -> String {
        format!("DEBUG 15:12:{second:02},100 [Net] (io.netty.channel.DefaultChannelPipeline:1131) - Discarded inbound message aB@4b4b{{x={id}, y=66500, z=5, w=-1, v=9001, handler=cD@21c4}} that reached at the tail of the pipeline.")
    }

    fn idle_network_line(second: u32) -> String {
        format!("DEBUG 15:12:{second:02},200 [Net] (io.netty.channel.DefaultChannelPipeline:1131) - Discarded inbound message aB@4b4b{{x=1}} that reached at the tail of the pipeline.")
    }

    fn hit(second: u32, name: &str, damage: u32) -> Vec<String> {
        vec![
            format!("INFO 15:12:{second:02},300 [AWT-EventQueue-0] - [Information (combat)] {name} lance le sort Impact"),
            format!("INFO 15:12:{second:02},400 [AWT-EventQueue-0] - [Information (combat)] Ennemi: -{damage} PV (Air)"),
        ]
    }

    #[test]
    fn a_turn_in_the_log_is_reported_once_with_the_character_name() {
        let log = GameLog::new("turn");
        let mut runtime = log.runtime();
        assert!(read_combat_log(&mut runtime, &log.path, true)
            .facts
            .is_some());
        log.append(
            &log.path,
            &[
                join_line(1, -1001, "Nim-Aster", false),
                join_line(1, -2002, "Rook", true),
                turn_line(2, -2002),
                turn_line(9, -1001),
                turn_line(9, -1001),
            ],
        );

        let facts = read_combat_log(&mut runtime, &log.path, true)
            .facts
            .unwrap();

        assert_eq!(facts.turns.len(), 2);
        let turn = facts.last_turn.expect("only the latest turn is followed");
        assert_eq!(turn.name, "Nim-Aster");
        assert!(!turn.controlled_by_ai);
        assert!(facts.in_fight);
    }

    #[test]
    fn network_lines_alone_leave_the_kikimeter_untouched() {
        let log = GameLog::new("network");
        let mut runtime = log.runtime();
        read_combat_log(&mut runtime, &log.path, true);
        log.append(&log.path, &[idle_network_line(3), idle_network_line(4)]);

        let read = read_combat_log(&mut runtime, &log.path, true);

        assert!(!read.meter_changed);
        assert!(read.facts.unwrap().network_seen);
        assert!(runtime.network_seen);
    }

    #[test]
    fn turns_are_read_while_the_kikimeter_is_off() {
        let log = GameLog::new("meter-off");
        let mut runtime = log.runtime();
        read_combat_log(&mut runtime, &log.path, false);
        let waiting = runtime.meter.snapshot();
        let mut lines = vec![join_line(1, -1001, "Nim-Aster", false), turn_line(2, -1001)];
        lines.extend(hit(3, "Nim-Aster", 70));
        log.append(&log.path, &lines);

        let read = read_combat_log(&mut runtime, &log.path, false);

        assert_eq!(read.facts.unwrap().last_turn.unwrap().name, "Nim-Aster");
        assert!(!read.meter_changed);
        assert_eq!(runtime.meter.snapshot(), waiting);
    }

    #[test]
    fn opening_mid_fight_recovers_the_damage_without_replaying_a_turn() {
        let log = GameLog::new("recovery");
        let mut lines = vec![join_line(1, -1001, "Nim-Aster", false), turn_line(2, -1001)];
        lines.extend(hit(3, "Nim-Aster", 70));
        log.append(&log.numbered(), &lines);
        let mut runtime = log.runtime();

        let facts = read_combat_log(&mut runtime, &log.path, true)
            .facts
            .unwrap();

        assert!(facts.turns.is_empty());
        assert!(facts.in_fight);
        assert_eq!(runtime.meter.snapshot().status, EncounterStatus::Partial);
        assert_eq!(runtime.meter.snapshot().players[0].damage_dealt, 70);

        log.append(&log.path, &[turn_line(20, -1001)]);
        let facts = read_combat_log(&mut runtime, &log.path, true)
            .facts
            .unwrap();
        assert_eq!(facts.last_turn.unwrap().name, "Nim-Aster");
    }

    #[test]
    fn rotation_mid_fight_loses_neither_damage_nor_turn() {
        let log = GameLog::new("rotation");
        let mut runtime = log.runtime();
        read_combat_log(&mut runtime, &log.path, true);
        let mut lines = vec![join_line(1, -1001, "Nim-Aster", false)];
        lines.extend(hit(2, "Nim-Aster", 70));
        log.append(&log.path, &lines);
        read_combat_log(&mut runtime, &log.path, true);

        // One client rotates the file, the other one keeps writing in the renamed file.
        log.append(&log.path, &hit(3, "Nim-Aster", 20));
        std::fs::rename(&log.path, log.numbered()).unwrap();
        log.append(&log.path, &hit(5, "Nim-Aster", 9));
        log.append(&log.numbered(), &[turn_line(4, -1001)]);

        let facts = read_combat_log(&mut runtime, &log.path, true)
            .facts
            .unwrap();

        assert_eq!(facts.last_turn.unwrap().name, "Nim-Aster");
        assert_eq!(runtime.meter.snapshot().players[0].damage_dealt, 99);
    }

    #[test]
    fn a_missing_log_is_retried_and_then_recovers() {
        let log = GameLog::new("missing");
        std::fs::remove_file(&log.path).unwrap();
        let mut runtime = log.runtime();
        configure_kikimeter_runtime_source(&mut runtime, &log.path, true);
        assert!(runtime.follower.is_none());
        assert!(runtime.error.is_some());

        assert!(read_combat_log(&mut runtime, &log.path, true)
            .facts
            .is_none());
        assert!(runtime.error.is_some());

        log.append(&log.path, &[join_line(1, -1001, "Nim-Aster", false)]);
        let read = read_combat_log(&mut runtime, &log.path, true);
        assert!(read.facts.unwrap().in_fight);
        assert!(read.meter_changed);
        assert!(runtime.error.is_none());
        assert_eq!(runtime.log_path.as_deref(), Some(log.path.as_path()));
    }

    #[test]
    fn a_failed_read_keeps_the_current_fight() {
        let log = GameLog::new("failed-read");
        let mut runtime = log.runtime();
        read_combat_log(&mut runtime, &log.path, true);
        let mut lines = vec![join_line(1, -1001, "Nim-Aster", false)];
        lines.extend(hit(2, "Nim-Aster", 70));
        log.append(&log.path, &lines);
        read_combat_log(&mut runtime, &log.path, true);
        let before = runtime.meter.snapshot();

        let away = log.directory.join("away");
        std::fs::rename(&log.path, &away).unwrap();
        assert!(read_combat_log(&mut runtime, &log.path, true)
            .facts
            .is_none());
        assert_eq!(runtime.meter.snapshot(), before);
        assert!(runtime.follower.is_some());

        std::fs::rename(&away, &log.path).unwrap();
        log.append(&log.path, &hit(3, "Nim-Aster", 5));
        assert!(read_combat_log(&mut runtime, &log.path, true)
            .facts
            .is_some());
        assert_eq!(runtime.meter.snapshot().players[0].damage_dealt, 75);
        assert!(runtime.error.is_none());
    }

    #[test]
    fn an_ended_fight_stays_displayed_until_the_next_one() {
        let log = GameLog::new("ended");
        let mut runtime = log.runtime();
        read_combat_log(&mut runtime, &log.path, true);
        let mut lines = vec![join_line(1, -1001, "Nim-Aster", false)];
        lines.extend(hit(2, "Nim-Aster", 70));
        lines.push(turn_line(3, -1001));
        lines.push("INFO 15:12:04,000 [AWT-EventQueue-0] - [FIGHT] End fight with id 9001".into());
        log.append(&log.path, &lines);

        let facts = read_combat_log(&mut runtime, &log.path, true)
            .facts
            .unwrap();
        assert!(!facts.in_fight);
        assert!(
            facts.last_turn.is_none(),
            "a finished fight moves no window"
        );
        let ended = runtime.meter.snapshot();
        assert_eq!(ended.status, EncounterStatus::Ended);

        log.append(&log.path, &["INFO 15:12:05,000 - idle".to_string()]);
        read_combat_log(&mut runtime, &log.path, true);
        assert_eq!(runtime.meter.snapshot(), ended);

        log.append(
            &log.path,
            &[
                "INFO 15:13:00,000 [AWT-EventQueue-0] - CREATION DU COMBAT".to_string(),
                "INFO 15:13:00,100 [AWT-EventQueue-0] - [_FL_] fightId=9002 Fae-Lin breed : 3 [-3003] isControlledByAI=false obstacleId : 1".to_string(),
            ],
        );
        read_combat_log(&mut runtime, &log.path, true);
        assert_eq!(runtime.meter.snapshot().status, EncounterStatus::Active);
        assert_eq!(runtime.meter.snapshot().players[0].name, "Fae-Lin");
    }

    #[test]
    fn reconfiguring_the_same_log_keeps_the_current_fight() {
        let log = GameLog::new("reconfigure");
        let mut lines = vec![join_line(1, -1001, "Nim-Aster", false)];
        lines.extend(hit(2, "Nim-Aster", 70));
        log.append(&log.path, &lines);
        let mut runtime = log.runtime();
        configure_kikimeter_runtime_source(&mut runtime, &log.path, true);
        let before = runtime.meter.snapshot();
        log.append(&log.path, &hit(3, "Nim-Aster", 5));

        configure_kikimeter_runtime_source(&mut runtime, &log.path, true);

        assert_eq!(runtime.meter.snapshot(), before);
        read_combat_log(&mut runtime, &log.path, true);
        assert_eq!(runtime.meter.snapshot().players[0].damage_dealt, 75);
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
        let watcher = start_kikimeter_watcher(directory.clone(), log_path.clone(), move |event| {
            let _ = sender.send(event);
            None
        })
        .expect("temporary log and directory should be watchable");
        std::thread::sleep(Duration::from_millis(500));

        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&log_path)
            .expect("test log should open for append");
        writeln!(file, "new combat line").expect("test log append should succeed");
        file.sync_all().expect("test log append should flush");

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut observed = false;
        let mut received = Vec::new();
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Ok(event)) if kikimeter_event_matches(&event, &log_path) => {
                    observed = true;
                    break;
                }
                Ok(event) => received.push(format!("{event:?}")),
                Err(_) => break,
            }
        }

        drop(watcher);
        std::fs::remove_file(&log_path).expect("temporary log should be removable");
        std::fs::remove_dir(&directory).expect("temporary watcher directory should be removable");
        assert!(
            observed,
            "native watcher did not report the appended log line; received {received:?}"
        );
    }

    #[test]
    fn native_watcher_reports_a_numbered_sibling_append() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-sibling-log-watcher-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let configured_path = directory.join("wakfu.log");
        let sibling_path = directory.join("wakfu.log.1");
        std::fs::write(&configured_path, b"existing\n").unwrap();
        std::fs::write(&sibling_path, b"existing sibling\n").unwrap();

        let (sender, receiver) = std::sync::mpsc::channel();
        let watcher =
            start_kikimeter_watcher(directory.clone(), configured_path.clone(), move |event| {
                let _ = sender.send(event);
                None
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));

        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&sibling_path)
            .unwrap();
        writeln!(file, "new sibling combat line").unwrap();
        file.sync_all().unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut observed = false;
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Ok(event)) if kikimeter_event_matches(&event, &configured_path) => {
                    observed = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }

        drop(watcher);
        std::fs::remove_dir_all(directory).unwrap();
        assert!(observed, "native watcher did not report sibling append");
    }

    #[test]
    fn parent_watcher_survives_a_missing_log_and_reports_its_creation() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-missing-log-watcher-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let log_path = directory.join("wakfu.log");

        let (sender, receiver) = std::sync::mpsc::channel();
        let watcher = start_kikimeter_watcher(directory.clone(), log_path.clone(), move |event| {
            let _ = sender.send(event);
            None
        })
        .unwrap();
        std::thread::sleep(Duration::from_millis(500));

        std::fs::write(
            &log_path,
            "[_FL_] fightId=9 Nova breed : 3 [202] isControlledByAI=false\n",
        )
        .unwrap();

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
        std::fs::remove_file(&log_path).unwrap();
        std::fs::remove_dir(&directory).unwrap();
        assert!(observed, "parent watcher did not report log creation");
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

        install_kikimeter_log_source(&mut runtime, &log_path, true).unwrap();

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
    fn end_turn_and_permission_events_clear_the_active_highlight() {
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

        assert_eq!(
            next_active_character(current.clone(), &stale_end, &[]),
            None
        );
        assert_eq!(
            next_active_character(Some("Fae-Lin".to_string()), &matching_end, &[]),
            None
        );
        assert_eq!(
            next_active_character(
                current,
                &TurnEvent::PermissionRequired(PermissionState::AccessibilityRequired),
                &[],
            ),
            None
        );
        assert_eq!(
            next_active_character(
                Some("Fae-Lin".to_string()),
                &TurnEvent::ActiveCharacterCleared {
                    timestamp: Utc::now(),
                },
                &[],
            ),
            None
        );
    }

    #[test]
    fn combat_log_end_clears_only_active_identity_and_retains_completed_rows() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-active-clear-{}-{suffix}",
            std::process::id()
        ));
        let mut runtime = CombatRuntime::new(directory.join("history.json"));
        runtime.active_entity = Some(ActiveEntity {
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
        });
        runtime.active_character = Some("Nim-Aster".to_string());
        for line in [
            "CREATION DU COMBAT",
            "[_FL_] fightId=2 Nim-Aster breed : 8 [101] isControlledByAI=false",
            "[Information (combat)] Nim-Aster lance le sort Impact",
            "[Information (combat)] Ennemi: -70 PV (Air)",
            "[FIGHT] End fight with id 2",
        ] {
            runtime.meter.process_line(line);
        }
        let ended = runtime.meter.snapshot();

        sync_active_identity_with_meter(&mut runtime);

        assert_eq!(runtime.meter.snapshot(), ended);
        assert_eq!(ended.status, EncounterStatus::Ended);
        assert_eq!(ended.players[0].damage_dealt, 70);
        assert!(runtime.active_entity.is_none());
        assert!(runtime.active_character.is_none());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn explicit_meter_reset_clears_active_identity() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-reset-active-{}-{suffix}",
            std::process::id()
        ));
        let mut runtime = CombatRuntime::new(directory.join("history.json"));
        runtime.active_character = Some("Nim-Aster".to_string());
        runtime.active_entity = Some(ActiveEntity {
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
        });

        reset_kikimeter_encounter(&mut runtime);

        assert!(runtime.active_entity.is_none());
        assert!(runtime.active_character.is_none());
        assert_eq!(runtime.meter.snapshot().status, EncounterStatus::Waiting);
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn turn_end_and_permission_loss_clear_both_runtime_identity_fields() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-turn-end-clear-{}-{suffix}",
            std::process::id()
        ));
        let mut runtime = CombatRuntime::new(directory.join("history.json"));
        runtime.active_character = Some("Nim-Aster".to_string());
        runtime.active_entity = Some(ActiveEntity {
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
        });
        let end = TurnEvent::EndTurn {
            window: runtime.active_entity.as_ref().unwrap().window.clone(),
            character_name: "Nim-Aster".to_string(),
            timestamp: Utc::now(),
        };

        update_active_identity_from_event(&mut runtime, &end);

        assert!(runtime.active_entity.is_none());
        assert!(runtime.active_character.is_none());

        runtime.active_character = Some("Nim-Aster".to_string());
        runtime.active_entity = Some(ActiveEntity {
            window: match end {
                TurnEvent::EndTurn { ref window, .. } => window.clone(),
                _ => unreachable!(),
            },
            character_name: "Nim-Aster".to_string(),
        });
        update_active_identity_from_event(
            &mut runtime,
            &TurnEvent::PermissionRequired(PermissionState::AccessibilityRequired),
        );

        assert!(runtime.active_entity.is_none());
        assert!(runtime.active_character.is_none());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn active_character_clear_serializes_for_frontend_consumers() {
        let payload = serialize_turn_event(&TurnEvent::ActiveCharacterCleared {
            timestamp: Utc::now(),
        });

        assert_eq!(payload.kind, "active_character_cleared");
        assert!(payload.character_name.is_none());
        assert!(payload.window_handle.is_none());
    }

    #[test]
    fn direct_watcher_scope_is_bounded_to_existing_related_logs() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-watch-scope-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(directory.join("nested")).unwrap();
        let configured = directory.join("wakfu.log");
        let numbered = directory.join("wakfu.log.1");
        let unrelated = directory.join("other.log");
        let nested = directory.join("nested/wakfu.log.2");
        for path in [&configured, &numbered, &unrelated, &nested] {
            std::fs::write(path, b"existing\n").unwrap();
        }
        let mut observed = Vec::new();

        attach_direct_kikimeter_log_watches(&directory, &configured, |path, mode| {
            observed.push((path.to_path_buf(), mode));
            Ok(())
        })
        .unwrap();

        assert!(observed
            .iter()
            .all(|(_, mode)| matches!(mode, RecursiveMode::NonRecursive)));
        assert!(observed.iter().any(|(path, _)| path == &configured));
        assert!(observed.iter().any(|(path, _)| path == &numbered));
        assert!(!observed.iter().any(|(path, _)| path == &unrelated));
        assert!(!observed.iter().any(|(path, _)| path == &nested));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn direct_watcher_cap_prioritizes_the_freshest_related_logs() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-watch-freshness-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let configured = directory.join("wakfu.log");
        std::fs::write(&configured, b"configured\n").unwrap();
        for index in 0..65 {
            std::fs::write(
                directory.join(format!("wakfu.log.{index}")),
                format!("numbered {index}\n"),
            )
            .unwrap();
        }
        std::thread::sleep(Duration::from_millis(20));
        let freshest = directory.join("wakfu.log.9");
        std::fs::write(&freshest, b"freshest\n").unwrap();
        let mut observed = Vec::new();

        attach_direct_kikimeter_log_watches(&directory, &configured, |path, _| {
            observed.push(path.to_path_buf());
            Ok(())
        })
        .unwrap();

        assert_eq!(observed.len(), MAX_DIRECT_KIKIMETER_LOG_WATCHES);
        assert!(
            observed.contains(&freshest),
            "freshest related log was omitted by the direct-watch cap"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn direct_watcher_keeps_a_post_start_active_source_pinned_under_the_cap() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-active-watch-cap-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let configured = directory.join("wakfu.log");
        std::fs::write(&configured, b"configured\n").unwrap();
        let active = directory.join("wakfu.log.999");
        let reported_active = Arc::new(RwLock::new(configured.clone()));
        let callback_active = Arc::clone(&reported_active);

        let (sender, receiver) = std::sync::mpsc::channel();
        let watcher =
            start_kikimeter_watcher(directory.clone(), configured.clone(), move |event| {
                let _ = sender.send(event);
                Some(callback_active.read().clone())
            })
            .unwrap();

        *reported_active.write() = active.clone();
        std::fs::write(&active, b"new active source\n").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        for index in 0..65 {
            std::fs::write(
                directory.join(format!("wakfu.log.{index}")),
                format!("newer sibling {index}\n"),
            )
            .unwrap();
        }
        std::thread::sleep(Duration::from_millis(500));
        while receiver.try_recv().is_ok() {}

        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&active)
            .unwrap();
        writeln!(file, "append to current active source").unwrap();
        file.sync_all().unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut observed = false;
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Ok(event))
                    if event.paths.iter().any(|path| {
                        normalized_existing_path(path) == normalized_existing_path(&active)
                    }) && matches!(event.kind, NotifyEventKind::Modify(_)) =>
                {
                    observed = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }

        drop(watcher);
        std::fs::remove_dir_all(directory).unwrap();
        assert!(observed, "post-start active source was evicted by the cap");
    }

    #[test]
    fn parent_refresh_signals_are_bounded_and_coalesced() {
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);

        assert!(request_kikimeter_watch_refresh(&sender));
        assert!(request_kikimeter_watch_refresh(&sender));
        receiver.recv().unwrap();
        assert!(matches!(
            receiver.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn replacing_a_log_changes_its_direct_watch_identity() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "wakfocus-watch-identity-{}-{suffix}.log",
            std::process::id()
        ));
        std::fs::write(&path, b"first\n").unwrap();
        let old_file = std::fs::File::open(&path).unwrap();
        let first = direct_watch_identity(&path).unwrap();

        std::fs::remove_file(&path).unwrap();
        std::fs::write(&path, b"second\n").unwrap();
        let second = direct_watch_identity(&path).unwrap();

        assert_ne!(first, second);
        drop(old_file);
        std::fs::remove_file(path).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_log_watcher_uses_kqueue_on_macos() {
        assert_eq!(KikimeterLogWatcher::kind(), notify::WatcherKind::Kqueue);
    }

    #[test]
    fn native_parent_watch_reports_append_to_numeric_sibling_created_after_startup() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-late-watch-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let configured = directory.join("wakfu.log");
        let numbered = directory.join("wakfu.log.1");
        std::fs::write(&configured, b"existing\n").unwrap();

        let (sender, receiver) = std::sync::mpsc::channel();
        let watcher =
            start_kikimeter_watcher(directory.clone(), configured.clone(), move |event| {
                let _ = sender.send(event);
                None
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));

        std::fs::write(&numbered, b"created later\n").unwrap();
        let creation_deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < creation_deadline {
            let remaining = creation_deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Ok(event))
                    if event.paths.iter().any(|path| {
                        normalized_existing_path(path) == normalized_existing_path(&numbered)
                    }) && matches!(event.kind, NotifyEventKind::Create(_)) =>
                {
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        std::thread::sleep(Duration::from_millis(250));
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&numbered)
            .unwrap();
        writeln!(file, "later sibling append").unwrap();
        file.sync_all().unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut observed = false;
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Ok(event))
                    if event.paths.iter().any(|path| {
                        normalized_existing_path(path) == normalized_existing_path(&numbered)
                    }) && matches!(event.kind, NotifyEventKind::Modify(_)) =>
                {
                    observed = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }

        drop(watcher);
        std::fs::remove_dir_all(directory).unwrap();
        assert!(
            observed,
            "parent watcher did not report late sibling append"
        );
    }

    #[test]
    fn native_parent_watch_reconciles_a_deleted_and_recreated_log() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-recreated-watch-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let configured = directory.join("wakfu.log");
        std::fs::write(&configured, b"first incarnation\n").unwrap();

        let (sender, receiver) = std::sync::mpsc::channel();
        let watcher =
            start_kikimeter_watcher(directory.clone(), configured.clone(), move |event| {
                let _ = sender.send(event);
                None
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));

        std::fs::remove_file(&configured).unwrap();
        std::fs::write(&configured, b"second incarnation\n").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        while receiver.try_recv().is_ok() {}

        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&configured)
            .unwrap();
        writeln!(file, "append after recreation").unwrap();
        file.sync_all().unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut observed = false;
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Ok(event))
                    if event.paths.iter().any(|path| {
                        normalized_existing_path(path) == normalized_existing_path(&configured)
                    }) && matches!(event.kind, NotifyEventKind::Modify(_)) =>
                {
                    observed = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }

        drop(watcher);
        std::fs::remove_dir_all(directory).unwrap();
        assert!(observed, "recreated configured log was not rewatched");
    }

    #[test]
    fn native_parent_watch_ignores_nested_unrelated_changes() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-nested-watch-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let configured = directory.join("wakfu.log");
        std::fs::write(&configured, b"existing\n").unwrap();

        let (sender, receiver) = std::sync::mpsc::channel();
        let watcher =
            start_kikimeter_watcher(directory.clone(), configured.clone(), move |event| {
                let _ = sender.send(event);
                None
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));

        let nested = directory.join("unrelated/deeper/wakfu.log.1");
        std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
        std::fs::write(&nested, b"unrelated nested content\n").unwrap();

        let deadline = Instant::now() + Duration::from_secs(2);
        let mut observed_nested = false;
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Ok(event))
                    if event.paths.iter().any(|path| {
                        normalized_existing_path(path) == normalized_existing_path(&nested)
                    }) =>
                {
                    observed_nested = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }

        drop(watcher);
        std::fs::remove_dir_all(directory).unwrap();
        assert!(!observed_nested, "parent watcher reported a nested path");
    }

    #[test]
    fn phorreur_adulte_turn_resolves_to_the_only_enutrof_in_the_kikimeter_roster() {
        let event = TurnEvent::PlayerTurn {
            window: WindowInfo {
                handle: WindowHandle(1),
                title: "Phorreur Adulte - WAKFU".to_string(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            character_name: "Phorreur Adulte".to_string(),
            timestamp: Utc::now(),
        };
        let players = vec![
            PlayerStats {
                name: "La-Sentinelle-De-Tooitsu".to_string(),
                breed: Some(2),
                ..PlayerStats::default()
            },
            PlayerStats {
                name: "Les-Bourses-De-Tooitsu".to_string(),
                breed: Some(3),
                ..PlayerStats::default()
            },
        ];

        assert_eq!(
            resolve_kikimeter_active_character(&event, &players),
            Some("Les-Bourses-De-Tooitsu".to_string())
        );
    }

    #[test]
    fn foreground_observation_has_no_turn_audio_or_focus_side_effects() {
        let event = TurnEvent::ActiveCharacterObserved {
            window: WindowInfo {
                handle: WindowHandle(1),
                title: "Les-Bourses-De-Tooitsu - WAKFU".to_string(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            character_name: "Les-Bourses-De-Tooitsu".to_string(),
            timestamp: Utc::now(),
        };

        assert!(!is_actionable_runtime_event(&event));
    }

    #[test]
    fn preserved_owner_resolves_the_correct_enutrof_when_multiple_are_present() {
        let event = TurnEvent::ActiveCharacterObserved {
            window: WindowInfo {
                handle: WindowHandle(1),
                title: "Phorreur Adulte - WAKFU".to_string(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            character_name: "Les-Bourses-De-Tooitsu".to_string(),
            timestamp: Utc::now(),
        };
        let players = vec![
            PlayerStats {
                name: "Autre-Enutrof".to_string(),
                breed: Some(3),
                ..PlayerStats::default()
            },
            PlayerStats {
                name: "Les-Bourses-De-Tooitsu".to_string(),
                breed: Some(3),
                ..PlayerStats::default()
            },
        ];

        assert_eq!(
            resolve_kikimeter_active_character(&event, &players),
            Some("Les-Bourses-De-Tooitsu".to_string())
        );
    }

    #[test]
    fn unresolved_phorreur_observation_is_resolved_when_the_roster_arrives() {
        let event = TurnEvent::ActiveCharacterObserved {
            window: WindowInfo {
                handle: WindowHandle(1),
                title: "Phorreur Adulte - WAKFU".to_string(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            character_name: "Phorreur Adulte".to_string(),
            timestamp: Utc::now(),
        };
        let active_entity = active_entity_from_event(&event).expect("foreground actor");

        assert_eq!(resolve_active_entity(&active_entity, &[]), None);

        let players = vec![PlayerStats {
            name: "Les-Bourses-De-Tooitsu".to_string(),
            breed: Some(3),
            ..PlayerStats::default()
        }];
        assert_eq!(
            resolve_active_entity(&active_entity, &players),
            Some("Les-Bourses-De-Tooitsu".to_string())
        );
    }

    #[test]
    fn direct_window_title_wins_over_a_stale_runtime_owner() {
        let event = TurnEvent::PlayerTurn {
            window: WindowInfo {
                handle: WindowHandle(1),
                title: "La-Sentinelle-De-Tooitsu - WAKFU".to_string(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            character_name: "Les-Bourses-De-Tooitsu".to_string(),
            timestamp: Utc::now(),
        };
        let players = vec![
            PlayerStats {
                name: "La-Sentinelle-De-Tooitsu".to_string(),
                ..PlayerStats::default()
            },
            PlayerStats {
                name: "Les-Bourses-De-Tooitsu".to_string(),
                breed: Some(3),
                ..PlayerStats::default()
            },
        ];

        assert_eq!(
            resolve_kikimeter_active_character(&event, &players),
            Some("La-Sentinelle-De-Tooitsu".to_string())
        );
    }

    #[test]
    fn unmatched_entity_clears_the_kikimeter_highlight() {
        let event = TurnEvent::PlayerTurn {
            window: WindowInfo {
                handle: WindowHandle(1),
                title: "Scaraboss - WAKFU".to_string(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
            },
            character_name: "Scaraboss".to_string(),
            timestamp: Utc::now(),
        };
        let players = vec![PlayerStats {
            name: "Les-Bourses-De-Tooitsu".to_string(),
            breed: Some(3),
            ..PlayerStats::default()
        }];

        assert_eq!(resolve_kikimeter_active_character(&event, &players), None);
    }

    #[test]
    fn clear_encounter_history_preserves_character_totals() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-history-clear-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let mut runtime = CombatRuntime::new(directory.join("kikimeter-history.json"));
        for line in [
            "CREATION DU COMBAT",
            "[_FL_] fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false",
            "[Information (combat)] Nim-Aster lance le sort Impact",
            "[Information (combat)] Bouftou: -120 PV (Air)",
            "[FIGHT] End fight with id 1",
        ] {
            runtime.meter.process_line(line);
        }
        persist_kikimeter_history(&mut runtime);
        let before = runtime.history.as_ref().unwrap().snapshot();
        assert_eq!(before.characters[0].damage_dealt, 120);
        assert_eq!(before.encounters.len(), 1);

        assert!(clear_encounter_history(&mut runtime).unwrap());

        let after = runtime.history.as_ref().unwrap().snapshot();
        assert_eq!(after.characters[0].damage_dealt, 120);
        assert!(after.encounters.is_empty());
        drop(runtime);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn desktop_recovery_archives_an_explicitly_ended_partial_fight() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-history-recovery-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let mut runtime = CombatRuntime::new(directory.join("kikimeter-history.json"));

        apply_kikimeter_recovery(
            &mut runtime,
            vec![
                "[_FL_] join the fight at fightId=1 Nim-Aster breed : 8 [101] isControlledByAI=false".to_string(),
                "[Information (combat)] Nim-Aster lance le sort Impact".to_string(),
                "[Information (combat)] Bouftou: -120 PV (Air)".to_string(),
            ],
        );
        runtime.meter.process_line("[FIGHT] End fight with id 1");
        persist_kikimeter_history(&mut runtime);

        let history = runtime.history.as_ref().unwrap().snapshot();
        assert_eq!(history.encounters.len(), 1);
        assert!(history.encounters[0].partial);
        assert_eq!(history.encounters[0].players[0].damage_dealt, 120);
        assert_eq!(history.characters[0].fights, 0);
        assert_eq!(history.characters[0].damage_dealt, 0);
        drop(runtime);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn unavailable_history_keeps_retry_state_bounded_and_reports_data_loss() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-history-retry-bounds-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let history_path = directory.join("kikimeter-history.json");
        std::fs::write(&history_path, b"{").unwrap();
        let mut runtime = CombatRuntime::new(history_path);
        assert!(runtime.history.is_none());

        for index in 0..300 {
            runtime.meter.process_line("CREATION DU COMBAT");
            runtime.meter.process_line(&format!(
                "[_FL_] join the fight at fightId={index} Fighter-{index} breed : 8 [{}] isControlledByAI=false",
                index + 1
            ));
            runtime
                .meter
                .process_line(&format!("[FIGHT] End fight with id {index}"));
            queue_detected_characters(&mut runtime);
            persist_kikimeter_history(&mut runtime);
        }

        assert_eq!(runtime.pending_history.len(), 50);
        assert_eq!(runtime.pending_detected_players.len(), 256);
        assert_eq!(
            runtime.pending_history.front().unwrap().players[0].name,
            "Fighter-250"
        );
        assert!(!runtime.pending_detected_players.contains_key("fighter-0"));
        assert!(runtime.pending_detected_players.contains_key("fighter-299"));
        assert!(runtime
            .history_error
            .as_deref()
            .is_some_and(|error| error.contains("retry buffer full")));

        drop(runtime);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn live_payload_only_includes_history_when_requested() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "wakfocus-history-payload-{}-{suffix}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let runtime = CombatRuntime::new(directory.join("kikimeter-history.json"));

        let sparse = serde_json::to_value(kikimeter_live_payload(&runtime, false)).unwrap();
        let with_history = serde_json::to_value(kikimeter_live_payload(&runtime, true)).unwrap();

        assert_eq!(sparse["encounter_generation"], 0);
        assert_eq!(with_history["encounter_generation"], 0);
        assert!(sparse.get("history").is_none());
        assert!(with_history.get("history").is_some());
        assert!(
            sparse["faces"].is_object(),
            "live payload carries the heads' reactions"
        );
        drop(runtime);
        std::fs::remove_dir_all(directory).unwrap();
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
