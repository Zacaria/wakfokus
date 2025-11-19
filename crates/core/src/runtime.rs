use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use parking_lot::RwLock;
use tokio::runtime::Runtime;
use tokio::sync::{broadcast, watch};

use crate::events::{RuntimeSnapshot, TurnEvent, WindowSnapshot};
use crate::platform::{PermissionState, Platform, WindowInfo};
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
    pub fn spawn(platform: Arc<dyn Platform + 'static>) -> FocusRuntimeHandle {
        let (event_tx, _rx) = broadcast::channel(64);
        let snapshot = Arc::new(RwLock::new(RuntimeSnapshot::empty(
            PermissionState::Unknown,
        )));
        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        let thread_snapshot = Arc::clone(&snapshot);
        let event_tx_clone = event_tx.clone();
        let platform_clone = Arc::clone(&platform);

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

    if current_permission != PermissionState::Granted {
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

    let mut active_handles = HashSet::new();
    for info in wakfu_windows.iter() {
        active_handles.insert(info.handle);
        let another_turn_active = state.any_player_turn();
        let entry = state.upsert(info);
        entry.set_character_name(info.character_name());

        process_window(platform, events, another_turn_active, info, entry)?;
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
) -> Result<()> {
    let bounds = &info.bounds;

    let boutique_region = rules::boutique_region(bounds).clamp(bounds);
    let boutique_frame = platform.capture_region(info.handle, boutique_region);
    let pa_pm_region = rules::pa_pm_region(bounds).clamp(bounds);
    let pa_pm_frame = platform.capture_region(info.handle, pa_pm_region);

    let in_fight = match (boutique_frame, pa_pm_frame) {
        (Ok(boutique), Ok(pa_pm)) => {
            !rules::matches_boutique(&boutique) && rules::matches_pa_pm(&pa_pm)
        }
        _ => false,
    };

    if !in_fight {
        entry.set_player_turn(false);
        return Ok(());
    }

    let timeline_region = rules::timeline_region(bounds).clamp(bounds);
    let timeline_frame = match platform.capture_region(info.handle, timeline_region) {
        Ok(frame) => frame,
        Err(_) => return Ok(()),
    };

    let is_pass = rules::matches_timeline_pass(&timeline_frame);
    let allies = rules::matches_allies(&timeline_frame);
    let opponents = rules::matches_opponents(&timeline_frame);

    if is_pass && !entry.is_player_turn && !another_turn_active {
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

    if entry.is_player_turn {
        if allies || opponents {
            entry.set_player_turn(false);
            return Ok(());
        }

        if !is_pass && !allies && !opponents {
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
    }

    Ok(())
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
            });
        }
    }

    *snapshot.write() = new_snapshot;
}
