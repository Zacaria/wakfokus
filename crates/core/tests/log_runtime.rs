use parking_lot::Mutex;
use std::sync::Arc;
use std::time::Duration;
use wakfocus_core::{
    CaptureRegion, ConfigPaths, ConfigStore, FocusRuntime, FrameBuffer, Platform, Rect, TurnEvent,
    WindowHandle, WindowInfo,
};

#[derive(Default)]
struct Fake {
    windows: Mutex<Vec<WindowInfo>>,
    foreground: Mutex<Option<String>>,
    fail: Mutex<bool>,
    focused: Mutex<Vec<WindowHandle>>,
}
impl Platform for Fake {
    fn name(&self) -> &'static str {
        "fake"
    }
    fn foreground_identity(&self) -> anyhow::Result<Option<String>> {
        Ok(self.foreground.lock().clone())
    }
    fn enumerate_windows(&self) -> anyhow::Result<Vec<WindowInfo>> {
        if *self.fail.lock() {
            anyhow::bail!("enumeration failed")
        }
        Ok(self.windows.lock().clone())
    }
    fn capture_region(&self, _: WindowHandle, _: CaptureRegion) -> anyhow::Result<FrameBuffer> {
        anyhow::bail!("no capture expected")
    }
    fn focus_window(&self, handle: WindowHandle) -> anyhow::Result<()> {
        self.focused.lock().push(handle);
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
#[test]
fn facts_match_open_windows_even_when_other_app_is_foreground() {
    let fake = Arc::new(Fake::default());
    *fake.foreground.lock() = Some("Other".into());
    fake.windows.lock().push(window(1, "Nim-Aster"));
    let dir = std::env::temp_dir().join(format!("wakfocus-log-runtime-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = ConfigStore::load_with_paths(ConfigPaths {
        base_dir: dir.clone(),
        config_file: dir.join("config.json"),
        sounds_dir: dir.join("sounds"),
        custom_sound: dir.join("sound.wav"),
        legacy_properties: dir.join("config.properties"),
    })
    .unwrap();
    let runtime = FocusRuntime::spawn(fake.clone(), Arc::new(config));
    let mut events = runtime.subscribe();
    runtime.turn_started("nim aster".into(), false);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let event = loop {
        if let Ok(e) = events.try_recv() {
            if matches!(e, TurnEvent::PlayerTurn { .. }) {
                break e;
            }
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(
        matches!(event, TurnEvent::PlayerTurn { window, character_name, .. } if window.handle == WindowHandle(1) && character_name == "nim aster")
    );
    assert!(fake.focused.lock().is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}
