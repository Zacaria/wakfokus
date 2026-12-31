use crate::config::DetectionConfig;
use crate::events::ScreenReading;
use crate::platform::{FrameBuffer, Platform, WindowHandle, WindowInfo};
use crate::rules;
use directories::BaseDirs;
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ScreenFact {
    Fight(bool),
    PassShown(WindowHandle),
    PassGone(WindowHandle),
    NameRead { text: String, window: WindowHandle },
}

type Reader = Box<dyn Fn(&FrameBuffer) -> Option<String> + Send>;
#[derive(Default)]
struct WindowState {
    reading: ScreenReading,
    last_scan: Option<Instant>,
    pending: Option<String>,
    count: u32,
    confirmed: Option<String>,
}
pub(crate) struct ScreenDetector {
    reader: Option<Reader>,
    windows: HashMap<WindowHandle, WindowState>,
    in_fight: bool,
    missing_scans: u8,
}
impl ScreenDetector {
    pub(crate) fn new() -> Self {
        let reader = load_reader();
        Self {
            reader,
            windows: HashMap::new(),
            in_fight: false,
            missing_scans: 0,
        }
    }
    #[cfg(test)]
    pub(crate) fn with_test_reader(
        reader: impl Fn(&FrameBuffer) -> Option<String> + Send + 'static,
    ) -> Self {
        Self {
            reader: Some(Box::new(reader)),
            windows: HashMap::new(),
            in_fight: false,
            missing_scans: 0,
        }
    }
    pub(crate) fn models_missing(&self) -> bool {
        self.reader.is_none()
    }
    pub(crate) fn reading(&self, window: WindowHandle) -> Option<ScreenReading> {
        self.windows.get(&window).map(|w| {
            let mut r = w.reading.clone();
            r.in_fight = self.in_fight;
            r
        })
    }
    pub(crate) fn scan(
        &mut self,
        platform: &dyn Platform,
        windows: &[WindowInfo],
        config: &DetectionConfig,
        now: Instant,
    ) -> Vec<ScreenFact> {
        self.windows
            .retain(|h, _| windows.iter().any(|w| w.handle == *h));
        let mut seen = Vec::new();
        for window in windows {
            let b = &window.bounds;
            let boutique =
                platform.capture_region(window.handle, rules::boutique_region(b).clamp(b));
            let pa = platform.capture_region(
                window.handle,
                config
                    .pa_pm_region
                    .unwrap_or_else(|| rules::pa_pm_region(b))
                    .clamp(b),
            );
            let fight = matches!((boutique, pa), (Ok(ref shop), Ok(ref points)) if !rules::matches_boutique(shop) && rules::matches_pa_pm(points))
                && platform
                    .capture_region(
                        window.handle,
                        config
                            .timeline_region
                            .unwrap_or_else(|| rules::timeline_region(b))
                            .clamp(b),
                    )
                    .is_ok_and(|f| rules::matches_allies(&f) || rules::matches_opponents(&f));
            if fight {
                seen.push(window);
            }
            self.windows.entry(window.handle).or_default();
        }
        if seen.is_empty() {
            if self.in_fight {
                self.missing_scans = self.missing_scans.saturating_add(1);
                if self.missing_scans >= 5 {
                    self.in_fight = false;
                    self.missing_scans = 0;
                    for state in self.windows.values_mut() {
                        *state = WindowState::default();
                    }
                    return vec![ScreenFact::Fight(false)];
                }
            }
            return vec![];
        }
        self.missing_scans = 0;
        let mut facts = Vec::new();
        if !self.in_fight {
            self.in_fight = true;
            facts.push(ScreenFact::Fight(true));
        }
        let mut budget = true;
        for window in seen {
            let b = &window.bounds;
            let entry = self.windows.get_mut(&window.handle).unwrap();
            if config.pass_detection_enabled {
                if let Ok(frame) = platform.capture_region(
                    window.handle,
                    config
                        .pass_region
                        .unwrap_or_else(|| rules::pass_region(b))
                        .clamp(b),
                ) {
                    let similarity = config
                        .pass_template
                        .as_ref()
                        .and_then(|t| t.similarity(&frame));
                    let visible = similarity.is_some_and(|s| s <= config.match_threshold);
                    entry.reading.pass_similarity = similarity;
                    if visible != entry.reading.pass_visible {
                        entry.reading.pass_visible = visible;
                        facts.push(if visible {
                            ScreenFact::PassShown(window.handle)
                        } else {
                            ScreenFact::PassGone(window.handle)
                        });
                    }
                }
            } else if entry.reading.pass_visible {
                entry.reading.pass_visible = false;
                entry.reading.pass_similarity = None;
                facts.push(ScreenFact::PassGone(window.handle));
            }
            let due = entry.last_scan.is_none_or(|t| {
                now.saturating_duration_since(t)
                    >= Duration::from_millis(config.ocr_sample_interval_ms.clamp(10, 10000))
            });
            if config.ocr_enabled && budget && due && self.reader.is_some() {
                budget = false;
                entry.last_scan = Some(now);
                let region = config
                    .player_name_region
                    .unwrap_or_else(|| rules::player_name_region(b))
                    .clamp(b);
                if let Some(text) = platform
                    .capture_region(window.handle, region)
                    .ok()
                    .and_then(|frame| self.reader.as_ref().unwrap()(&frame))
                {
                    let text = text.trim().to_owned();
                    entry.reading.name_read = (!text.is_empty()).then(|| text.clone());
                    if text.is_empty() {
                        entry.pending = None;
                        entry.count = 0;
                    } else {
                        if entry.pending.as_deref() == Some(&text) {
                            entry.count = entry.count.saturating_add(1);
                        } else {
                            entry.pending = Some(text.clone());
                            entry.count = 1;
                        }
                        if entry.count >= config.ocr_confirmations.max(1)
                            && entry.confirmed.as_deref() != Some(&text)
                        {
                            entry.confirmed = Some(text.clone());
                            facts.push(ScreenFact::NameRead {
                                text,
                                window: window.handle,
                            });
                        }
                    }
                }
            }
        }
        facts
    }
}
fn load_reader() -> Option<Reader> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .thread_name(|i| format!("wakfocus-ocr-{i}"))
        .build()
        .ok()?;
    let engine = pool.install(load_engine)?;
    Some(Box::new(move |frame| {
        let rgba = frame_to_rgba(frame);
        let source = ImageSource::from_bytes(&rgba, (frame.width, frame.height)).ok()?;
        pool.install(|| {
            let input = engine.prepare_input(source).ok()?;
            engine.get_text(&input).ok()
        })
    }))
}
fn load_engine() -> Option<OcrEngine> {
    let mut dirs = Vec::new();
    if let Ok(path) = std::env::var("OCRS_MODELS_DIR") {
        dirs.push(PathBuf::from(path));
    }
    if let Some(base) = BaseDirs::new() {
        dirs.push(base.home_dir().join(".cache/ocrs"));
        dirs.push(base.cache_dir().join("ocrs"));
    }
    for dir in dirs {
        if let (Ok(detection), Ok(recognition)) = (
            Model::load_file(dir.join("text-detection.rten")),
            Model::load_file(dir.join("text-recognition.rten")),
        ) {
            if let Ok(engine) = OcrEngine::new(OcrEngineParams {
                detection_model: Some(detection),
                recognition_model: Some(recognition),
                ..Default::default()
            }) {
                return Some(engine);
            }
        }
    }
    None
}
fn frame_to_rgba(frame: &FrameBuffer) -> Vec<u8> {
    let mut out = vec![0; frame.width as usize * frame.height as usize * 4];
    for y in 0..frame.height as usize {
        for x in 0..frame.width as usize {
            let i = y * frame.row_stride() + x * 4;
            let o = (y * frame.width as usize + x) * 4;
            if i + 3 < frame.pixels.len() {
                out[o..o + 4].copy_from_slice(&[
                    frame.pixels[i + 2],
                    frame.pixels[i + 1],
                    frame.pixels[i],
                    frame.pixels[i + 3],
                ]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{CaptureRegion, FrameBuffer, Rect};
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Fake(AtomicBool);
    impl Platform for Fake {
        fn name(&self) -> &'static str {
            "fake"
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
        fn capture_region(
            &self,
            _: WindowHandle,
            region: CaptureRegion,
        ) -> anyhow::Result<FrameBuffer> {
            if !self.0.load(Ordering::Relaxed) {
                anyhow::bail!("covered");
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
    }
    #[test]
    fn synthetic_template_confirms_name_edges_and_one_read_budget() {
        use std::sync::{atomic::AtomicUsize, Arc};
        let fake = Fake(AtomicBool::new(true));
        let window = |id| WindowInfo {
            handle: WindowHandle(id),
            title: "Nim-Aster - WAKFU".into(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1000,
                height: 1000,
            },
        };
        let windows = [window(1), window(2)];
        let mut config = DetectionConfig::default();
        config.pa_pm_region = Some(CaptureRegion {
            x: 2,
            y: 0,
            width: 10,
            height: 10,
        });
        config.timeline_region = Some(CaptureRegion {
            x: 3,
            y: 0,
            width: 10,
            height: 10,
        });
        config.pass_region = Some(CaptureRegion {
            x: 4,
            y: 0,
            width: 10,
            height: 10,
        });
        config.player_name_region = Some(CaptureRegion {
            x: 5,
            y: 0,
            width: 10,
            height: 10,
        });
        config.pass_template = crate::config::PassTemplate::from_frame_with_size(
            &fake
                .capture_region(WindowHandle(1), config.pass_region.unwrap())
                .unwrap(),
            12,
        );
        config.ocr_confirmations = 2;
        config.ocr_sample_interval_ms = 10;
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let mut detector = ScreenDetector {
            reader: Some(Box::new(move |_| {
                count.fetch_add(1, Ordering::Relaxed);
                Some("Fae-Lin".into())
            })),
            windows: HashMap::new(),
            in_fight: false,
            missing_scans: 0,
        };
        let now = Instant::now();
        let first = detector.scan(&fake, &windows, &config, now);
        assert_eq!(
            first,
            vec![
                ScreenFact::Fight(true),
                ScreenFact::PassShown(WindowHandle(1)),
                ScreenFact::PassShown(WindowHandle(2))
            ]
        );
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(
            detector.reading(WindowHandle(1)).unwrap().pass_similarity,
            Some(0.0)
        );
        let second = detector.scan(&fake, &windows, &config, now + Duration::from_millis(10));
        assert_eq!(
            second,
            vec![ScreenFact::NameRead {
                text: "Fae-Lin".into(),
                window: WindowHandle(1)
            }]
        );
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert_eq!(
            detector
                .reading(WindowHandle(1))
                .unwrap()
                .name_read
                .as_deref(),
            Some("Fae-Lin")
        );
        config.ocr_enabled = false;
        config.pass_detection_enabled = false;
        assert_eq!(
            detector.scan(&fake, &windows, &config, now + Duration::from_millis(20)),
            vec![
                ScreenFact::PassGone(WindowHandle(1)),
                ScreenFact::PassGone(WindowHandle(2))
            ]
        );
        assert!(detector
            .scan(&fake, &windows, &config, now + Duration::from_millis(30))
            .is_empty());
    }
    #[test]
    fn fight_ends_only_after_five_unreadable_scans() {
        let fake = Fake(AtomicBool::new(true));
        let window = WindowInfo {
            handle: WindowHandle(1),
            title: "Nim-Aster - WAKFU".into(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1000,
                height: 1000,
            },
        };
        let config = DetectionConfig {
            pa_pm_region: Some(CaptureRegion {
                x: 2,
                y: 0,
                width: 10,
                height: 10,
            }),
            timeline_region: Some(CaptureRegion {
                x: 3,
                y: 0,
                width: 10,
                height: 10,
            }),
            ocr_enabled: false,
            ..Default::default()
        };
        let mut detector = ScreenDetector::new();
        let now = Instant::now();
        assert_eq!(
            detector.scan(&fake, std::slice::from_ref(&window), &config, now),
            vec![ScreenFact::Fight(true)]
        );
        fake.0.store(false, Ordering::Relaxed);
        for _ in 0..4 {
            assert!(detector
                .scan(&fake, std::slice::from_ref(&window), &config, now)
                .is_empty());
        }
        assert_eq!(
            detector.scan(&fake, &[window], &config, now),
            vec![ScreenFact::Fight(false)]
        );
    }
}
