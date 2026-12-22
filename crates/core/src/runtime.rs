use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use tokio::sync::{broadcast, mpsc, watch};

use crate::config::ConfigStore;
use crate::events::{RuntimeSnapshot, TurnEvent, WindowSnapshot};
use crate::platform::{PermissionState, Platform, WindowHandle, WindowInfo};

#[derive(Clone)]
struct Shared {
    snapshot: Arc<RwLock<RuntimeSnapshot>>,
    foreground: Arc<AtomicBool>,
}

enum Fact {
    Turn(String, bool),
    Fight(bool),
}

pub struct FocusRuntimeHandle {
    events: broadcast::Sender<TurnEvent>,
    facts: mpsc::UnboundedSender<Fact>,
    shared: Shared,
    shutdown: watch::Sender<bool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl FocusRuntimeHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<TurnEvent> {
        self.events.subscribe()
    }
    pub fn snapshot(&self) -> RuntimeSnapshot {
        self.shared.snapshot.read().clone()
    }
    pub fn is_wakfu_foreground(&self) -> bool {
        self.shared.foreground.load(Ordering::Acquire)
    }
    /// A fighter's turn started, read from the game log. Never blocks.
    pub fn turn_started(&self, character_name: String, controlled_by_ai: bool) {
        let _ = self
            .facts
            .send(Fact::Turn(character_name, controlled_by_ai));
    }
    /// Whether a fight is running according to the log. Never blocks.
    pub fn set_in_fight(&self, in_fight: bool) {
        let _ = self.facts.send(Fact::Fight(in_fight));
    }
}
impl Drop for FocusRuntimeHandle {
    fn drop(&mut self) {
        let _ = self.shutdown.send(true);
        if let Some(thread) = self.thread.take() {
            if let Err(error) = thread.join() {
                tracing::error!(?error, "runtime thread failed");
            }
        }
    }
}

pub struct FocusRuntime;
impl FocusRuntime {
    pub fn spawn(platform: Arc<dyn Platform>, config: Arc<ConfigStore>) -> FocusRuntimeHandle {
        let _ = &config;
        let (events, _) = broadcast::channel(64);
        let (facts, mut fact_rx) = mpsc::unbounded_channel();
        let (shutdown, mut shutdown_rx) = watch::channel(false);
        let foreground = platform
            .foreground_identity()
            .map(|id| classify(id.as_deref()) == Foreground::Wakfu)
            .unwrap_or(true);
        let shared = Shared {
            snapshot: Arc::new(RwLock::new(RuntimeSnapshot::empty(
                PermissionState::Unknown,
            ))),
            foreground: Arc::new(AtomicBool::new(foreground)),
        };
        let worker_shared = shared.clone();
        let worker_events = events.clone();
        let thread = std::thread::Builder::new().name("wakfocus-runtime".into()).spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().expect("runtime creation failed");
            runtime.block_on(async move {
                let mut state = State::default();
                let mut tick = tokio::time::interval(Duration::from_millis(500));
                let mut retry_tick = tokio::time::interval(Duration::from_millis(150));
                retry_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    tokio::select! {
                        _ = tick.tick() => state.poll(&*platform, &worker_events, &worker_shared),
                        _ = retry_tick.tick(), if state.pending.is_some() => state.retry(Instant::now(), &*platform, &worker_events, &worker_shared),
                        fact = fact_rx.recv() => match fact { Some(fact) => state.fact(fact, Instant::now(), &*platform, &worker_events, &worker_shared), None => break },
                        result = shutdown_rx.changed() => if result.is_err() || *shutdown_rx.borrow() { break },
                    }
                }
            });
        }).expect("runtime thread creation failed");
        FocusRuntimeHandle {
            events,
            facts,
            shared,
            shutdown,
            thread: Some(thread),
        }
    }
}

struct State {
    windows: Vec<WindowInfo>,
    names: HashMap<WindowHandle, String>,
    active: Option<(WindowInfo, String)>,
    in_fight: bool,
    log_turn_seen: bool,
    pending: Option<(String, Instant)>,
    observed: Option<(WindowHandle, String)>,
    permission: PermissionState,
}
impl Default for State {
    fn default() -> Self {
        Self {
            windows: Vec::new(),
            names: HashMap::new(),
            active: None,
            in_fight: false,
            log_turn_seen: false,
            pending: None,
            observed: None,
            permission: PermissionState::Unknown,
        }
    }
}
impl State {
    fn emit(events: &broadcast::Sender<TurnEvent>, event: TurnEvent) {
        let _ = events.send(event);
    }
    fn refresh(&mut self, platform: &dyn Platform) -> anyhow::Result<()> {
        let windows: Vec<_> = platform
            .enumerate_windows()?
            .into_iter()
            .filter(|w| w.title.to_lowercase().contains("wakfu"))
            .collect();
        for w in &windows {
            let name = w.character_name();
            if !(self.in_fight
                && is_owner_bound_phorreur_name(&name)
                && self.names.contains_key(&w.handle))
            {
                self.names.insert(w.handle, name);
            }
        }
        self.names
            .retain(|handle, _| windows.iter().any(|w| w.handle == *handle));
        self.windows = windows;
        Ok(())
    }
    fn publish(&self, shared: &Shared) {
        let windows = if self.permission == PermissionState::ScreenRecordingRequired {
            Vec::new()
        } else {
            self.windows
                .iter()
                .map(|w| WindowSnapshot {
                    handle: w.handle,
                    title: w.title.clone(),
                    character_name: self
                        .names
                        .get(&w.handle)
                        .cloned()
                        .unwrap_or_else(|| w.character_name()),
                    is_player_turn: self
                        .active
                        .as_ref()
                        .is_some_and(|(active, _)| active.handle == w.handle),
                    in_fight: self.in_fight,
                    last_update: chrono::Utc::now(),
                    screen: None,
                })
                .collect()
        };
        *shared.snapshot.write() = RuntimeSnapshot {
            permission: self.permission,
            windows,
            ocr_models_missing: false,
        };
    }
    fn poll(
        &mut self,
        platform: &dyn Platform,
        events: &broadcast::Sender<TurnEvent>,
        shared: &Shared,
    ) {
        let permission = platform.permission_state(false);
        if permission != self.permission {
            if permission == PermissionState::Granted {
                Self::emit(events, TurnEvent::PermissionRestored);
            } else {
                Self::emit(events, TurnEvent::PermissionRequired(permission));
            }
            self.permission = permission;
        }
        let identity = match platform.foreground_identity() {
            Ok(identity) => {
                let previous = shared.foreground.load(Ordering::Acquire);
                let foreground = match classify(identity.as_deref()) {
                    Foreground::Wakfu => true,
                    Foreground::Overlay => previous,
                    Foreground::Other => false,
                };
                shared.foreground.store(foreground, Ordering::Release);
                identity
            }
            Err(error) => {
                tracing::warn!(%error, "foreground query failed; preserving state");
                None
            }
        };
        if permission == PermissionState::ScreenRecordingRequired {
            self.windows.clear();
            self.publish(shared);
            return;
        }
        if let Err(error) = self.refresh(platform) {
            tracing::warn!(%error, "window enumeration failed");
            self.publish(shared);
            return;
        }
        if self.in_fight && !self.log_turn_seen {
            if let Some(identity) = identity
                .as_deref()
                .filter(|id| classify(Some(id)) == Foreground::Wakfu)
            {
                if let Some(window) = self.windows.iter().find(|w| {
                    w.title == identity
                        || canonicalize(identity) == canonicalize(&w.character_name())
                }) {
                    let name = self
                        .names
                        .get(&window.handle)
                        .cloned()
                        .unwrap_or_else(|| window.character_name());
                    let key = (window.handle, canonicalize(&name));
                    if self.observed.as_ref() != Some(&key) {
                        Self::emit(
                            events,
                            TurnEvent::ActiveCharacterObserved {
                                window: window.clone(),
                                character_name: name,
                                timestamp: chrono::Utc::now(),
                            },
                        );
                        self.observed = Some(key);
                    }
                }
            }
        }
        self.publish(shared);
    }
    fn end_active(&mut self, events: &broadcast::Sender<TurnEvent>) {
        if let Some((window, character_name)) = self.active.take() {
            Self::emit(
                events,
                TurnEvent::EndTurn {
                    window,
                    character_name,
                    timestamp: chrono::Utc::now(),
                },
            );
        }
    }
    fn match_and_emit(
        &mut self,
        name: &str,
        platform: &dyn Platform,
        events: &broadcast::Sender<TurnEvent>,
    ) -> bool {
        if self.permission == PermissionState::ScreenRecordingRequired {
            return false;
        }
        if let Err(error) = self.refresh(platform) {
            tracing::warn!(%error, "window enumeration failed for turn");
            return false;
        }
        let key = canonicalize(name);
        let window = self
            .windows
            .iter()
            .find(|w| {
                !key.is_empty()
                    && (canonicalize(&w.character_name()) == key
                        || self
                            .names
                            .get(&w.handle)
                            .is_some_and(|n| canonicalize(n) == key))
            })
            .cloned();
        if let Some(window) = window {
            self.active = Some((window.clone(), name.to_owned()));
            Self::emit(
                events,
                TurnEvent::PlayerTurn {
                    window,
                    character_name: name.to_owned(),
                    timestamp: chrono::Utc::now(),
                },
            );
            true
        } else {
            false
        }
    }
    fn retry(
        &mut self,
        now: Instant,
        platform: &dyn Platform,
        events: &broadcast::Sender<TurnEvent>,
        shared: &Shared,
    ) {
        if let Some((name, deadline)) = self.pending.take() {
            if now < deadline && !self.match_and_emit(&name, platform, events) {
                self.pending = Some((name, deadline));
            }
            self.publish(shared);
        }
    }
    fn fact(
        &mut self,
        fact: Fact,
        now: Instant,
        platform: &dyn Platform,
        events: &broadcast::Sender<TurnEvent>,
        shared: &Shared,
    ) {
        match fact {
            Fact::Fight(value) => {
                if !value {
                    self.pending = None;
                }
                if self.in_fight != value {
                    self.in_fight = value;
                    if !value {
                        self.end_active(events);
                        Self::emit(
                            events,
                            TurnEvent::ActiveCharacterCleared {
                                timestamp: chrono::Utc::now(),
                            },
                        );
                        self.log_turn_seen = false;
                        self.observed = None;
                    }
                }
            }
            Fact::Turn(name, ai) => {
                self.pending = None;
                self.in_fight = true;
                self.log_turn_seen = true;
                if self
                    .active
                    .as_ref()
                    .is_some_and(|(_, old)| ai || canonicalize(old) != canonicalize(&name))
                {
                    self.end_active(events);
                }
                if !ai && self.match_and_emit(&name, platform, events) {
                    // Matched immediately.
                } else {
                    if !ai {
                        self.pending = Some((name, now + Duration::from_secs(3)));
                    }
                    self.end_active(events);
                    Self::emit(
                        events,
                        TurnEvent::ActiveCharacterCleared {
                            timestamp: chrono::Utc::now(),
                        },
                    );
                }
            }
        }
        self.publish(shared);
    }
}

#[derive(PartialEq, Eq)]
enum Foreground {
    Wakfu,
    Overlay,
    Other,
}
fn classify(identity: Option<&str>) -> Foreground {
    let name = identity.unwrap_or("").trim().to_ascii_uppercase();
    if matches!(
        name.as_str(),
        "WAKFOCUS OVERLAY"
            | "WAKFOCUS KIKIMETER"
            | "WAKFOCUS KIKIMETER HANDLE"
            | "WAKFOCUS MONSTRES"
            | "WAKFOCUS DONJON"
    ) {
        Foreground::Overlay
    } else if matches!(name.as_str(), "WAKFU" | "WAKFUCLIENT") || name.ends_with(" - WAKFU") {
        Foreground::Wakfu
    } else {
        Foreground::Other
    }
}
fn canonicalize(value: &str) -> String {
    value
        .chars()
        .filter_map(|c| {
            let c = c.to_lowercase().next()?;
            let c = match c {
                'à' | 'â' | 'ä' => 'a',
                'ç' => 'c',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'î' | 'ï' => 'i',
                'ô' | 'ö' => 'o',
                'ù' | 'û' | 'ü' => 'u',
                'ÿ' => 'y',
                c => c,
            };
            c.is_alphanumeric().then_some(c)
        })
        .collect()
}
fn is_owner_bound_phorreur_name(value: &str) -> bool {
    let words: Vec<_> = value
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(canonicalize)
        .collect();
    words.len() <= 3 && words.iter().any(|w| w == "phorreur")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{CaptureRegion, FrameBuffer, Rect};
    use parking_lot::Mutex;
    #[derive(Default)]
    struct Fake {
        windows: Mutex<Vec<WindowInfo>>,
        foreground: Mutex<Option<String>>,
        fail: Mutex<bool>,
        foreground_fail: Mutex<bool>,
        focused: Mutex<Vec<WindowHandle>>,
    }
    impl Platform for Fake {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn foreground_identity(&self) -> anyhow::Result<Option<String>> {
            if *self.foreground_fail.lock() {
                anyhow::bail!("foreground unavailable");
            }
            Ok(self.foreground.lock().clone())
        }
        fn enumerate_windows(&self) -> anyhow::Result<Vec<WindowInfo>> {
            if *self.fail.lock() {
                anyhow::bail!("fail")
            }
            Ok(self.windows.lock().clone())
        }
        fn capture_region(&self, _: WindowHandle, _: CaptureRegion) -> anyhow::Result<FrameBuffer> {
            anyhow::bail!("no capture expected")
        }
        fn focus_window(&self, h: WindowHandle) -> anyhow::Result<()> {
            self.focused.lock().push(h);
            Ok(())
        }
    }
    fn window(id: u64, name: &str) -> WindowInfo {
        WindowInfo {
            handle: WindowHandle(id),
            title: format!("{name} - WAKFU"),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
        }
    }
    struct Harness {
        fake: Fake,
        state: State,
        shared: Shared,
        tx: broadcast::Sender<TurnEvent>,
        rx: broadcast::Receiver<TurnEvent>,
    }
    impl Harness {
        fn new() -> Self {
            let (tx, rx) = broadcast::channel(64);
            Self {
                fake: Fake::default(),
                state: State::default(),
                shared: Shared {
                    snapshot: Arc::new(RwLock::new(RuntimeSnapshot::empty(
                        PermissionState::Unknown,
                    ))),
                    foreground: Arc::new(AtomicBool::new(false)),
                },
                tx,
                rx,
            }
        }
        fn poll(&mut self) {
            self.state.poll(&self.fake, &self.tx, &self.shared);
        }
        fn fact(&mut self, f: Fact) {
            self.state
                .fact(f, Instant::now(), &self.fake, &self.tx, &self.shared);
        }
        fn turn(&mut self, name: &str, ai: bool) {
            self.fact(Fact::Turn(name.into(), ai));
        }
        fn drain(&mut self) -> Vec<TurnEvent> {
            let mut out = vec![];
            while let Ok(e) = self.rx.try_recv() {
                out.push(e);
            }
            out
        }
    }
    #[test]
    fn delayed_title_emits_one_player_turn() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(1, "Old"));
        h.poll();
        h.drain();
        h.turn("Hero", false);
        assert!(matches!(
            &h.drain()[..],
            [TurnEvent::ActiveCharacterCleared { .. }]
        ));
        *h.fake.windows.lock() = vec![window(1, "Hero")];
        h.state.retry(Instant::now(), &h.fake, &h.tx, &h.shared);
        assert!(
            matches!(&h.drain()[..], [TurnEvent::PlayerTurn { window, .. }] if window.handle == WindowHandle(1))
        );
        h.poll();
        assert!(h.drain().is_empty());
    }
    #[test]
    fn pending_turn_is_cancelled_or_expires() {
        let now = Instant::now();
        for next in [
            Some(Fact::Turn("Enemy".into(), true)),
            Some(Fact::Turn("Other".into(), false)),
            Some(Fact::Fight(false)),
            None,
        ] {
            let mut h = Harness::new();
            h.fake.windows.lock().push(window(1, "Old"));
            h.state.fact(
                Fact::Turn("Hero".into(), false),
                now,
                &h.fake,
                &h.tx,
                &h.shared,
            );
            h.drain();
            let retry_at = if next.is_some() {
                now + Duration::from_secs(2)
            } else {
                now + Duration::from_secs(3)
            };
            if let Some(fact) = next {
                h.state.fact(
                    fact,
                    now + Duration::from_secs(1),
                    &h.fake,
                    &h.tx,
                    &h.shared,
                );
            }
            h.drain();
            *h.fake.windows.lock() = vec![window(1, "Hero")];
            h.state.retry(retry_at, &h.fake, &h.tx, &h.shared);
            assert!(h.drain().is_empty());
        }
    }
    #[test]
    fn exact_matching_and_each_fact_including_next_round() {
        let mut h = Harness::new();
        *h.fake.windows.lock() = vec![window(1, "Nim-Aster"), window(2, "Fae-Lin")];
        h.poll();
        h.drain();
        h.turn("NIM ASTÉR", false);
        h.turn("nim-aster", false);
        let e = h.drain();
        assert_eq!(e.len(), 2);
        assert!(e.iter().all(
            |e| matches!(e,TurnEvent::PlayerTurn{window,..} if window.handle==WindowHandle(1))
        ));
        h.turn("Fae-Lin", false);
        let e = h.drain();
        assert!(
            matches!(&e[..], [TurnEvent::EndTurn{window,..},TurnEvent::PlayerTurn{..}] if window.handle==WindowHandle(1))
        );
        assert!(h.fake.focused.lock().is_empty());
    }
    #[test]
    fn ai_unknown_prefix_and_enumeration_failure_clear() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        h.poll();
        h.drain();
        for (name, ai) in [("Nim", false), ("Rook", true), ("Rook", false)] {
            h.turn(name, ai);
            assert!(matches!(
                &h.drain()[..],
                [TurnEvent::ActiveCharacterCleared { .. }]
            ));
        }
        h.turn("Nim-Aster", false);
        h.drain();
        *h.fake.fail.lock() = true;
        h.turn("Fae-Lin", false);
        assert!(matches!(
            &h.drain()[..],
            [
                TurnEvent::EndTurn { .. },
                TurnEvent::ActiveCharacterCleared { .. }
            ]
        ));
    }
    #[test]
    fn new_window_and_duplicate_name_pick_first() {
        let mut h = Harness::new();
        h.poll();
        h.drain();
        *h.fake.windows.lock() = vec![window(3, "Fae-Lin"), window(4, "Fae-Lin")];
        h.turn("Fae-Lin", false);
        assert!(
            matches!(&h.drain()[..],[TurnEvent::PlayerTurn{window,..}] if window.handle==WindowHandle(3))
        );
    }
    #[test]
    fn fight_end_is_idempotent_and_resets_flags() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        h.poll();
        h.drain();
        h.turn("Nim-Aster", false);
        h.drain();
        h.fact(Fact::Fight(false));
        h.fact(Fact::Fight(false));
        assert!(matches!(
            &h.drain()[..],
            [
                TurnEvent::EndTurn { .. },
                TurnEvent::ActiveCharacterCleared { .. }
            ]
        ));
        let snap = h.shared.snapshot.read();
        assert!(!snap.windows[0].in_fight && !snap.windows[0].is_player_turn);
        assert!(!h.state.log_turn_seen);
    }
    #[test]
    fn foreground_observation_stops_after_first_fact_and_resumes_next_fight() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        *h.fake.foreground.lock() = Some("Nim-Aster - WAKFU".into());
        h.fact(Fact::Fight(true));
        h.poll();
        assert!(h
            .drain()
            .iter()
            .any(|e| matches!(e, TurnEvent::ActiveCharacterObserved { .. })));
        h.turn("Rook", true);
        h.drain();
        *h.fake.windows.lock() = vec![window(2, "Fae-Lin")];
        *h.fake.foreground.lock() = Some("Fae-Lin - WAKFU".into());
        h.poll();
        assert!(h.drain().is_empty());
        h.fact(Fact::Fight(false));
        h.drain();
        h.fact(Fact::Fight(true));
        h.poll();
        assert!(h
            .drain()
            .iter()
            .any(|e| matches!(e, TurnEvent::ActiveCharacterObserved { .. })));
    }
    #[test]
    fn overlay_and_foreground_errors_preserve_previous_state() {
        let mut h = Harness::new();
        *h.fake.foreground.lock() = Some("Nim-Aster - WAKFU".into());
        h.poll();
        assert!(h.shared.foreground.load(Ordering::Acquire));
        *h.fake.foreground.lock() = Some("WakFocus Monstres".into());
        h.poll();
        assert!(h.shared.foreground.load(Ordering::Acquire));
        *h.fake.foreground_fail.lock() = true;
        h.poll();
        assert!(h.shared.foreground.load(Ordering::Acquire));
        *h.fake.foreground_fail.lock() = false;
        *h.fake.foreground.lock() = Some("Other".into());
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        h.poll();
        assert!(!h.shared.foreground.load(Ordering::Acquire));
        assert_eq!(h.shared.snapshot.read().windows.len(), 1);
    }
    #[test]
    fn summon_title_preserves_owner_while_in_fight() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        h.poll();
        h.drain();
        h.fact(Fact::Fight(true));
        *h.fake.windows.lock() = vec![window(1, "Bébé Phorreur")];
        h.poll();
        assert_eq!(
            h.shared.snapshot.read().windows[0].character_name,
            "Nim-Aster"
        );
        h.turn("Bebe Phorreur", false);
        assert!(h.drain().iter().any(
            |e| matches!(e,TurnEvent::PlayerTurn{window,..} if window.handle==WindowHandle(1))
        ));
    }
}
