use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use tokio::sync::{broadcast, mpsc, watch};

use crate::config::{ConfigStore, TurnMethod};
use crate::events::{RuntimeSnapshot, TurnEvent, WindowSnapshot};
use crate::platform::{PermissionState, Platform, WindowHandle, WindowInfo};
use crate::screen::{ScreenDetector, ScreenFact};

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
                state.change_method(config.snapshot().turn_method, &worker_events);
                state.poll(&*platform, &worker_events, &worker_shared);
                let mut tick = tokio::time::interval_at(tokio::time::Instant::now() + Duration::from_millis(500), Duration::from_millis(500));
                let mut scan_tick = tokio::time::interval(Duration::from_millis(50));
                scan_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                let mut retry_tick = tokio::time::interval(Duration::from_millis(150));
                retry_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    tokio::select! {
                        _ = tick.tick() => { let cfg = config.snapshot(); state.change_method(cfg.turn_method, &worker_events); state.poll(&*platform, &worker_events, &worker_shared); },
                        _ = scan_tick.tick(), if state.method == TurnMethod::Ocr => { let cfg = config.snapshot(); state.scan(&*platform, &cfg.detection, &worker_events, &worker_shared); },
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
    turn_seen: bool,
    method: TurnMethod,
    detector: Option<ScreenDetector>,
    log_in_fight: bool,
    last_scan: Option<Instant>,
    pending: Option<(String, Instant, bool)>,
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
            turn_seen: false,
            method: TurnMethod::Journal,
            detector: None,
            log_in_fight: false,
            last_scan: None,
            pending: None,
            observed: None,
            permission: PermissionState::Unknown,
        }
    }
}
impl State {
    fn change_method(&mut self, method: TurnMethod, events: &broadcast::Sender<TurnEvent>) {
        if self.method == method {
            return;
        }
        let clear = self.active.is_some() || self.observed.is_some() || self.in_fight;
        self.end_active(events);
        if clear {
            Self::emit(
                events,
                TurnEvent::ActiveCharacterCleared {
                    timestamp: chrono::Utc::now(),
                },
            );
        }
        self.pending = None;
        self.observed = None;
        self.turn_seen = false;
        self.method = method;
        self.in_fight = method == TurnMethod::Journal && self.log_in_fight;
        self.detector = (method == TurnMethod::Ocr).then(ScreenDetector::new);
        self.last_scan = None;
    }
    fn scan(
        &mut self,
        platform: &dyn Platform,
        detection: &crate::config::DetectionConfig,
        events: &broadcast::Sender<TurnEvent>,
        shared: &Shared,
    ) {
        if self.method != TurnMethod::Ocr
            || self.permission == PermissionState::ScreenRecordingRequired
            || !shared.foreground.load(Ordering::Acquire)
        {
            return;
        }
        let now = Instant::now();
        if self.last_scan.is_some_and(|t| {
            now.duration_since(t)
                < Duration::from_millis(detection.scan_interval_ms.clamp(200, 2000))
        }) {
            return;
        }
        if self.refresh(platform).is_err() {
            return;
        }
        self.last_scan = Some(now);
        let facts = self
            .detector
            .as_mut()
            .unwrap()
            .scan(platform, &self.windows, detection, now);
        for fact in facts {
            self.screen_fact(fact, now, platform, events);
        }
        self.publish(shared);
    }
    fn screen_fact(
        &mut self,
        fact: ScreenFact,
        now: Instant,
        platform: &dyn Platform,
        events: &broadcast::Sender<TurnEvent>,
    ) {
        match fact {
            ScreenFact::Fight(value) => {
                if self.in_fight != value {
                    self.in_fight = value;
                    if !value {
                        self.pending = None;
                        self.end_active(events);
                        Self::emit(
                            events,
                            TurnEvent::ActiveCharacterCleared {
                                timestamp: chrono::Utc::now(),
                            },
                        );
                        self.turn_seen = false;
                        self.observed = None;
                    }
                }
            }
            ScreenFact::PassShown(handle) => {
                self.turn_seen = true;
                self.pending = None;
                if !self
                    .active
                    .as_ref()
                    .is_some_and(|(w, _)| w.handle == handle)
                {
                    if let Some(name) = self.names.get(&handle).cloned() {
                        self.match_and_emit(&name, false, platform, events);
                    }
                }
            }
            ScreenFact::PassGone(handle) => {
                if self
                    .active
                    .as_ref()
                    .is_some_and(|(w, _)| w.handle == handle)
                {
                    self.end_active(events);
                    Self::emit(
                        events,
                        TurnEvent::ActiveCharacterCleared {
                            timestamp: chrono::Utc::now(),
                        },
                    );
                }
            }
            ScreenFact::NameRead { text, .. } => {
                if canonicalize(&text).chars().count() < 4 {
                    return;
                }
                self.turn_seen = true;
                self.pending = None;
                if !self.match_and_emit(&text, false, platform, events) {
                    self.end_active(events);
                    Self::emit(
                        events,
                        TurnEvent::ActiveCharacterCleared {
                            timestamp: chrono::Utc::now(),
                        },
                    );
                    self.pending = Some((text, now + Duration::from_secs(3), false));
                }
            }
        }
    }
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
                    screen: self.detector.as_ref().and_then(|d| d.reading(w.handle)),
                })
                .collect()
        };
        *shared.snapshot.write() = RuntimeSnapshot {
            permission: self.permission,
            windows,
            ocr_models_missing: self.detector.as_ref().is_some_and(|d| d.models_missing()),
        };
    }
    fn poll(
        &mut self,
        platform: &dyn Platform,
        events: &broadcast::Sender<TurnEvent>,
        shared: &Shared,
    ) {
        let permission = platform.permission_state(self.method == TurnMethod::Ocr);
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
        if self.in_fight && !self.turn_seen {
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
        title_only: bool,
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
                        || (!title_only
                            && self
                                .names
                                .get(&w.handle)
                                .is_some_and(|n| canonicalize(n) == key)))
            })
            .cloned();
        let window = window.or_else(|| {
            if self.method == TurnMethod::Ocr {
                self.windows
                    .iter()
                    .find(|w| {
                        character_names_match(name, &w.character_name())
                            || self
                                .names
                                .get(&w.handle)
                                .is_some_and(|n| character_names_match(name, n))
                    })
                    .cloned()
            } else {
                None
            }
        });
        if let Some(window) = window {
            let name = if self.method == TurnMethod::Ocr {
                self.names
                    .get(&window.handle)
                    .cloned()
                    .unwrap_or_else(|| window.character_name())
            } else {
                name.to_owned()
            };
            if self.method == TurnMethod::Ocr
                && self.active.as_ref().is_some_and(|(active, old)| {
                    active.handle == window.handle
                        && canonicalize(old) == canonicalize(&name)
                        && canonicalize(&active.character_name())
                            == canonicalize(&window.character_name())
                })
            {
                return true;
            }
            if self.method == TurnMethod::Ocr {
                self.end_active(events);
            }
            self.active = Some((window.clone(), name.clone()));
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
        if let Some((name, deadline, title_only)) = self.pending.take() {
            if now < deadline && !self.match_and_emit(&name, title_only, platform, events) {
                self.pending = Some((name, deadline, title_only));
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
                self.log_in_fight = value;
                if self.method == TurnMethod::Ocr {
                    return;
                }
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
                        self.turn_seen = false;
                        self.observed = None;
                    }
                }
            }
            Fact::Turn(name, ai) => {
                if self.method == TurnMethod::Ocr {
                    return;
                }
                self.pending = None;
                self.in_fight = true;
                self.turn_seen = true;
                if self
                    .active
                    .as_ref()
                    .is_some_and(|(_, old)| ai || canonicalize(old) != canonicalize(&name))
                {
                    self.end_active(events);
                }
                if self.match_and_emit(&name, ai, platform, events) {
                    // Matched immediately.
                } else {
                    self.pending = Some((name, now + Duration::from_secs(3), ai));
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
            | "WAKFOCUS SOUFFLEUR"
            | "WAKFOCUS SOUFFLEUR DETAIL"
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
fn character_names_match(a: &str, b: &str) -> bool {
    let a = canonicalize(a);
    let b = canonicalize(b);
    a.chars().count() >= 4 && b.chars().count() >= 4 && (a.contains(&b) || b.contains(&a))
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

    #[test]
    fn souffleur_detail_is_an_overlay() {
        assert!(matches!(
            classify(Some("WakFocus Souffleur Detail")),
            Foreground::Overlay
        ));
    }
    use crate::platform::{CaptureRegion, FrameBuffer, Rect};
    use parking_lot::Mutex;
    #[derive(Default)]
    struct Fake {
        windows: Mutex<Vec<WindowInfo>>,
        foreground: Mutex<Option<String>>,
        fail: Mutex<bool>,
        foreground_fail: Mutex<bool>,
        focused: Mutex<Vec<WindowHandle>>,
        captures: Mutex<usize>,
        permissions: Mutex<Vec<bool>>,
        synthetic_capture: bool,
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
        fn capture_region(
            &self,
            _: WindowHandle,
            region: CaptureRegion,
        ) -> anyhow::Result<FrameBuffer> {
            *self.captures.lock() += 1;
            if !self.synthetic_capture {
                anyhow::bail!("no capture expected");
            }
            let colors: &[[u8; 3]] = if region.x == 10 {
                &[[0, 0, 0]]
            } else if region.x == 2 {
                &[[11, 145, 227], [32, 126, 5], [255, 255, 255]]
            } else {
                &[[68, 155, 219]]
            };
            let pixels = (0..100)
                .flat_map(|i| {
                    let c = colors[i % colors.len()];
                    [c[2], c[1], c[0], 255]
                })
                .collect();
            Ok(FrameBuffer {
                width: 10,
                height: 10,
                pixels,
            })
        }
        fn permission_state(&self, needs_capture: bool) -> PermissionState {
            self.permissions.lock().push(needs_capture);
            PermissionState::Granted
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
    fn journal_fight_never_captures_or_requests_recording() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        *h.fake.foreground.lock() = Some("Nim-Aster - WAKFU".into());
        h.fact(Fact::Fight(true));
        h.poll();
        h.state.scan(
            &h.fake,
            &crate::config::DetectionConfig::default(),
            &h.tx,
            &h.shared,
        );
        assert_eq!(*h.fake.captures.lock(), 0);
        assert_eq!(&*h.fake.permissions.lock(), &[false]);
        assert!(h.state.detector.is_none());
    }
    #[test]
    fn screen_names_and_pass_are_deduplicated_and_retry_title_changes() {
        let mut h = Harness::new();
        *h.fake.windows.lock() = vec![window(1, "Nim-Aster"), window(2, "Fae-Lin")];
        h.poll();
        h.drain();
        h.state.method = TurnMethod::Ocr;
        let now = Instant::now();
        h.state
            .screen_fact(ScreenFact::Fight(true), now, &h.fake, &h.tx);
        h.state.screen_fact(
            ScreenFact::NameRead {
                text: "Fae Lin".into(),
                window: WindowHandle(1),
            },
            now,
            &h.fake,
            &h.tx,
        );
        h.state.screen_fact(
            ScreenFact::NameRead {
                text: "Fae-Lin".into(),
                window: WindowHandle(2),
            },
            now,
            &h.fake,
            &h.tx,
        );
        h.state
            .screen_fact(ScreenFact::PassShown(WindowHandle(2)), now, &h.fake, &h.tx);
        assert!(
            matches!(&h.drain()[..], [TurnEvent::PlayerTurn { window, character_name, .. }] if window.handle == WindowHandle(2) && character_name == "Fae-Lin")
        );
        h.state.screen_fact(
            ScreenFact::NameRead {
                text: "Rook".into(),
                window: WindowHandle(1),
            },
            now,
            &h.fake,
            &h.tx,
        );
        assert!(matches!(
            &h.drain()[..],
            [
                TurnEvent::EndTurn { .. },
                TurnEvent::ActiveCharacterCleared { .. }
            ]
        ));
        *h.fake.windows.lock() = vec![window(1, "Rook"), window(2, "Fae-Lin")];
        h.state
            .retry(now + Duration::from_secs(2), &h.fake, &h.tx, &h.shared);
        assert!(
            matches!(&h.drain()[..], [TurnEvent::PlayerTurn { window, character_name, .. }] if window.handle == WindowHandle(1) && character_name == "Rook")
        );
    }
    #[test]
    fn ocr_summon_then_owner_each_emit_a_turn_for_the_owner_window() {
        let mut h = Harness::new();
        *h.fake.windows.lock() = vec![window(1, "Nim-Aster"), window(2, "Fae-Lin")];
        h.poll();
        h.drain();
        h.state.method = TurnMethod::Ocr;
        let now = Instant::now();
        h.state
            .screen_fact(ScreenFact::Fight(true), now, &h.fake, &h.tx);
        h.state.screen_fact(
            ScreenFact::NameRead {
                text: "Fae-Lin".into(),
                window: WindowHandle(1),
            },
            now,
            &h.fake,
            &h.tx,
        );
        let first = h.drain();
        assert!(
            matches!(&first[..], [TurnEvent::PlayerTurn { window, character_name, .. }] if window.handle == WindowHandle(2) && character_name == "Fae-Lin")
        );

        *h.fake.windows.lock() = vec![window(1, "Bébé Phorreur"), window(2, "Fae-Lin")];
        h.state.screen_fact(
            ScreenFact::NameRead {
                text: "Bébé Phorreur".into(),
                window: WindowHandle(2),
            },
            now,
            &h.fake,
            &h.tx,
        );
        let summon = h.drain();
        assert!(
            matches!(&summon[..], [TurnEvent::EndTurn { .. }, TurnEvent::PlayerTurn { window, character_name, .. }] if window.handle == WindowHandle(1) && character_name == "Nim-Aster")
        );

        *h.fake.windows.lock() = vec![window(1, "Nim-Aster"), window(2, "Fae-Lin")];
        h.state.screen_fact(
            ScreenFact::NameRead {
                text: "Nim-Aster".into(),
                window: WindowHandle(2),
            },
            now,
            &h.fake,
            &h.tx,
        );
        let owner = h.drain();
        assert!(
            matches!(&owner[..], [TurnEvent::EndTurn { .. }, TurnEvent::PlayerTurn { window, character_name, .. }] if window.handle == WindowHandle(1) && character_name == "Nim-Aster")
        );
        h.state.screen_fact(
            ScreenFact::NameRead {
                text: "Nim-Aster".into(),
                window: WindowHandle(1),
            },
            now,
            &h.fake,
            &h.tx,
        );
        assert!(h.drain().is_empty());
    }
    #[test]
    fn ocr_capture_confirmations_process_summon_then_owner() {
        let mut h = Harness::new();
        h.fake.synthetic_capture = true;
        let sized_window = |id, name| {
            let mut w = window(id, name);
            w.bounds.width = 1000;
            w.bounds.height = 1000;
            w
        };
        *h.fake.windows.lock() = vec![sized_window(1, "Nim-Aster"), sized_window(2, "Fae-Lin")];
        *h.fake.foreground.lock() = Some("Nim-Aster - WAKFU".into());
        h.state.method = TurnMethod::Ocr;
        let text = Arc::new(Mutex::new(String::from("Fae-Lin")));
        let reader_text = text.clone();
        h.state.detector = Some(ScreenDetector::with_test_reader(move |_| {
            Some(reader_text.lock().clone())
        }));
        h.poll();
        h.drain();
        let region = |x| {
            Some(CaptureRegion {
                x,
                y: 0,
                width: 10,
                height: 10,
            })
        };
        let config = crate::config::DetectionConfig {
            pa_pm_region: region(2),
            timeline_region: region(3),
            player_name_region: region(5),
            pass_detection_enabled: false,
            ocr_confirmations: 2,
            ocr_sample_interval_ms: 10,
            ..Default::default()
        };
        let scan = |h: &mut Harness| {
            h.state.last_scan = None;
            h.state.scan(&h.fake, &config, &h.tx, &h.shared);
            std::thread::sleep(Duration::from_millis(12));
        };
        scan(&mut h);
        assert!(!h
            .drain()
            .iter()
            .any(|e| matches!(e, TurnEvent::PlayerTurn { .. })));
        scan(&mut h);
        assert!(h.drain().iter().any(|e| matches!(e, TurnEvent::PlayerTurn { window, character_name, .. } if window.handle == WindowHandle(2) && character_name == "Fae-Lin")));
        *h.fake.windows.lock() = vec![sized_window(1, "Bébé Phorreur"), sized_window(2, "Fae-Lin")];
        *text.lock() = "Bébé Phorreur".into();
        scan(&mut h);
        assert!(h.drain().is_empty());
        scan(&mut h);
        let summon = h.drain();
        assert!(
            matches!(&summon[..], [TurnEvent::EndTurn { .. }, TurnEvent::PlayerTurn { window, character_name, .. }] if window.handle == WindowHandle(1) && character_name == "Nim-Aster")
        );
        *h.fake.windows.lock() = vec![sized_window(1, "Nim-Aster"), sized_window(2, "Fae-Lin")];
        *text.lock() = "Nim-Aster".into();
        scan(&mut h);
        assert!(h.drain().is_empty());
        scan(&mut h);
        let owner = h.drain();
        assert!(
            matches!(&owner[..], [TurnEvent::EndTurn { .. }, TurnEvent::PlayerTurn { window, character_name, .. }] if window.handle == WindowHandle(1) && character_name == "Nim-Aster")
        );
        scan(&mut h);
        assert!(h.drain().is_empty());
        assert!(*h.fake.captures.lock() > 0);
    }
    #[test]
    fn method_change_ends_active_turn_and_remembers_log_fight() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        h.poll();
        h.drain();
        h.fact(Fact::Fight(true));
        h.turn("Nim-Aster", false);
        h.drain();
        h.state.change_method(TurnMethod::Ocr, &h.tx);
        assert!(matches!(
            &h.drain()[..],
            [
                TurnEvent::EndTurn { .. },
                TurnEvent::ActiveCharacterCleared { .. }
            ]
        ));
        h.turn("Nim-Aster", false);
        assert!(h.drain().is_empty());
        h.state.change_method(TurnMethod::Journal, &h.tx);
        assert!(h.state.in_fight);
        h.turn("Nim-Aster", false);
        assert!(matches!(&h.drain()[..], [TurnEvent::PlayerTurn { .. }]));
    }
    #[test]
    fn ocr_ignores_log_turns() {
        let dir = std::env::temp_dir().join(format!(
            "ocr-runtime-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let paths = crate::config::ConfigPaths {
            base_dir: dir.clone(),
            config_file: dir.join("config.json"),
            sounds_dir: dir.join("sounds"),
            custom_sound: dir.join("sound.wav"),
            legacy_properties: dir.join("legacy"),
        };
        let config = Arc::new(ConfigStore::load_with_paths(paths).unwrap());
        config.set_turn_method(crate::config::TurnMethod::Ocr);
        let fake = Arc::new(Fake::default());
        fake.windows.lock().push(window(1, "Nim-Aster"));
        let runtime = FocusRuntime::spawn(fake, config);
        let mut rx = runtime.subscribe();
        std::thread::sleep(Duration::from_millis(650));
        while rx.try_recv().is_ok() {}
        runtime.turn_started("Nim-Aster".into(), false);
        std::thread::sleep(Duration::from_millis(100));
        assert!(!std::iter::from_fn(|| rx.try_recv().ok())
            .any(|e| matches!(e, TurnEvent::PlayerTurn { .. })));
        drop(runtime);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn ai_turn_delayed_title_owner_and_unmatched_monster() {
        let mut h = Harness::new();
        let now = Instant::now();
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        h.poll();
        h.drain();
        h.state.fact(
            Fact::Turn("Bébé Phorreur".into(), true),
            now,
            &h.fake,
            &h.tx,
            &h.shared,
        );
        assert!(!h
            .drain()
            .iter()
            .any(|e| matches!(e, TurnEvent::PlayerTurn { .. })));
        *h.fake.windows.lock() = vec![window(1, "Bébé Phorreur")];
        h.state
            .retry(now + Duration::from_secs(1), &h.fake, &h.tx, &h.shared);
        assert!(
            matches!(&h.drain()[..], [TurnEvent::PlayerTurn { window, .. }] if window.handle == WindowHandle(1))
        );
        h.state
            .retry(now + Duration::from_secs(2), &h.fake, &h.tx, &h.shared);
        assert!(h.drain().is_empty());
        *h.fake.windows.lock() = vec![window(1, "Nim-Aster")];
        h.turn("Nim-Aster", false);
        assert_eq!(h.drain().iter().filter(|e| matches!(e, TurnEvent::PlayerTurn { window, .. } if window.handle == WindowHandle(1))).count(), 1);
        h.turn("Unmatched monster", true);
        h.drain();
        h.state.retry(
            Instant::now() + Duration::from_secs(2),
            &h.fake,
            &h.tx,
            &h.shared,
        );
        assert!(!h
            .drain()
            .iter()
            .any(|e| matches!(e, TurnEvent::PlayerTurn { .. })));
    }
    #[test]
    fn ai_turn_matches_another_summon_without_a_name_list() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(7, "Arbre mouvant"));
        h.poll();
        h.drain();
        h.turn("Arbre mouvant", true);
        assert!(
            matches!(&h.drain()[..], [TurnEvent::PlayerTurn { window, .. }] if window.handle == WindowHandle(7))
        );
    }
    #[test]
    fn ai_turn_requires_current_title_not_cached_owner() {
        let mut h = Harness::new();
        h.fake.windows.lock().push(window(1, "Nim-Aster"));
        h.poll();
        h.drain();
        h.fact(Fact::Fight(true));
        *h.fake.windows.lock() = vec![window(1, "Bébé Phorreur")];
        h.poll();
        h.drain();
        h.turn("Nim-Aster", true);
        assert!(!h
            .drain()
            .iter()
            .any(|e| matches!(e, TurnEvent::PlayerTurn { .. })));
        h.state.retry(
            Instant::now() + Duration::from_secs(2),
            &h.fake,
            &h.tx,
            &h.shared,
        );
        assert!(!h
            .drain()
            .iter()
            .any(|e| matches!(e, TurnEvent::PlayerTurn { .. })));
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
        assert!(!h.state.turn_seen);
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
        *h.fake.foreground.lock() = Some("WakFocus Souffleur".into());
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
