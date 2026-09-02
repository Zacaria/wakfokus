use crate::config::PassTemplate;
use crate::platform::{CaptureRegion, FrameBuffer, Rect};

#[derive(Debug, Clone, Copy)]
pub struct ColorRule {
    pub color: [u8; 3],
    pub tolerance: u8,
    pub min_pixels: usize,
}

impl ColorRule {
    fn matches(&self, frame: &FrameBuffer) -> bool {
        self.hit_count(frame) >= self.min_pixels
    }

    fn hit_count(&self, frame: &FrameBuffer) -> usize {
        let mut count = 0usize;
        let width = frame.width as usize;
        let height = frame.height as usize;
        let data = frame.as_slice();
        if width == 0 || height == 0 || data.is_empty() {
            return 0;
        }
        let stride = frame.row_stride();

        for y in 0..height {
            let base_y = y * stride;
            for x in 0..width {
                let idx = base_y + x * 4;
                if idx + 2 >= data.len() {
                    break;
                }
                let b = data[idx];
                let g = data[idx + 1];
                let r = data[idx + 2];
                if is_color_match(r, g, b, self.color, self.tolerance) {
                    count += 1;
                }
            }
        }

        count
    }
}

fn is_color_match(r: u8, g: u8, b: u8, target: [u8; 3], tolerance: u8) -> bool {
    let t = tolerance as i16;
    (r as i16 - target[0] as i16).abs() <= t
        && (g as i16 - target[1] as i16).abs() <= t
        && (b as i16 - target[2] as i16).abs() <= t
}

const TIMELINE_PASS_RULES: &[ColorRule] = &[
    ColorRule {
        color: [219, 177, 115],
        tolerance: 35,
        min_pixels: 40,
    },
    ColorRule {
        color: [59, 60, 48],
        tolerance: 12,
        min_pixels: 30,
    },
];

const TIMELINE_OPPONENT_RULES: &[ColorRule] = &[ColorRule {
    color: [229, 117, 68],
    tolerance: 30,
    min_pixels: 50,
}];

const TIMELINE_ALLY_RULES: &[ColorRule] = &[ColorRule {
    color: [68, 155, 219],
    tolerance: 30,
    min_pixels: 50,
}];

const PA_PM_RULES: &[ColorRule] = &[
    ColorRule {
        color: [11, 145, 227],
        tolerance: 30,
        min_pixels: 20,
    },
    ColorRule {
        color: [32, 126, 5],
        tolerance: 30,
        min_pixels: 20,
    },
    ColorRule {
        color: [255, 255, 255],
        tolerance: 30,
        min_pixels: 20,
    },
];

const PA_PM_VELOCITE_RULES: &[ColorRule] = &[
    ColorRule {
        color: [6, 47, 75],
        tolerance: 7,
        min_pixels: 20,
    },
    ColorRule {
        color: [31, 59, 32],
        tolerance: 7,
        min_pixels: 20,
    },
    ColorRule {
        color: [63, 74, 78],
        tolerance: 7,
        min_pixels: 20,
    },
];

const BOUTIQUE_RULES: &[ColorRule] = &[
    ColorRule {
        color: [103, 93, 73],
        tolerance: 10,
        min_pixels: 20,
    },
    ColorRule {
        color: [0, 184, 188],
        tolerance: 10,
        min_pixels: 10,
    },
    ColorRule {
        color: [0, 63, 71],
        tolerance: 10,
        min_pixels: 10,
    },
    ColorRule {
        color: [234, 234, 234],
        tolerance: 10,
        min_pixels: 10,
    },
];

pub fn timeline_region(bounds: &Rect) -> CaptureRegion {
    let crop_height = (bounds.height() as f32 * 0.18).max(12.0) as i32;
    let crop_width = (bounds.width() as f32 * 0.035).max(12.0) as i32;
    let x_margin = (bounds.width() as f32 * 0.005) as i32;
    let x = (bounds.width() - crop_width - x_margin).max(0);
    let y = (bounds.height() as f32 * 0.72) as i32;
    CaptureRegion {
        x,
        y,
        width: crop_width,
        height: crop_height,
    }
}

pub fn player_name_region(bounds: &Rect) -> CaptureRegion {
    let crop_width = (bounds.width() as f32 * 0.065).max(32.0) as i32;
    let crop_height = (bounds.height() as f32 * 0.026).max(16.0) as i32;
    let x_margin = (bounds.width() as f32 * 0.002) as i32;
    let x = (bounds.width() - crop_width - x_margin).max(0);
    let y = (bounds.height() as f32 * 0.88) as i32;
    CaptureRegion {
        x,
        y,
        width: crop_width,
        height: crop_height,
    }
}

/// Region targeting the yellow pass icon under the timeline (bottom-left of the HUD).
/// This is intentionally small to avoid picking up timeline particles.
pub fn pass_region(bounds: &Rect) -> CaptureRegion {
    // Fixed-size box anchored near the tuned icon location (derived from 3456x2162 reference).
    // Shrunk to focus on the character icon and ignore the four arrows that can change colour.
    let crop = 36;
    let x = ((bounds.width() as f32 * 0.887) - (crop as f32 / 2.0)) as i32;
    let y = ((bounds.height() as f32 * 0.924) - (crop as f32 / 2.0)) as i32;
    let x = x.clamp(0, bounds.width() - crop);
    let y = y.clamp(0, bounds.height() - crop);
    CaptureRegion {
        x,
        y,
        width: crop,
        height: crop,
    }
}

pub fn pa_pm_region(bounds: &Rect) -> CaptureRegion {
    let crop_width = 100;
    let crop_height = 40;
    let x = (bounds.width() as f32 * 0.51) as i32;
    let y = (bounds.height() - crop_height - (bounds.height() as f32 * 0.05) as i32).max(0);
    CaptureRegion {
        x,
        y,
        width: crop_width,
        height: crop_height,
    }
}

pub fn boutique_region(bounds: &Rect) -> CaptureRegion {
    let crop_width = 100;
    let crop_height = 40;
    let x = (bounds.width() as f32 * 0.01) as i32;
    let y = (bounds.height() as f32 * 0.01) as i32;
    CaptureRegion {
        x,
        y,
        width: crop_width,
        height: crop_height,
    }
}

pub fn matches_timeline_pass(frame: &FrameBuffer) -> bool {
    matches_timeline_pass_with_rules(frame, TIMELINE_PASS_RULES)
}

pub fn matches_timeline_pass_with_colors(frame: &FrameBuffer, colors: Option<&[[u8; 3]]>) -> bool {
    let mut rules = TIMELINE_PASS_RULES.to_vec();
    if let Some(cols) = colors {
        if let Some(c0) = cols.get(0) {
            rules[0].color = *c0;
        }
        if let Some(c1) = cols.get(1) {
            rules[1].color = *c1;
        }
    }
    matches_timeline_pass_with_rules(frame, &rules)
}

pub fn matches_allies(frame: &FrameBuffer) -> bool {
    TIMELINE_ALLY_RULES.iter().any(|rule| rule.matches(frame))
}

pub fn matches_opponents(frame: &FrameBuffer) -> bool {
    TIMELINE_OPPONENT_RULES
        .iter()
        .any(|rule| rule.matches(frame))
}

pub fn matches_pa_pm(frame: &FrameBuffer) -> bool {
    PA_PM_RULES.iter().all(|rule| rule.matches(frame))
        || PA_PM_VELOCITE_RULES.iter().all(|rule| rule.matches(frame))
}

pub fn matches_boutique(frame: &FrameBuffer) -> bool {
    BOUTIQUE_RULES.iter().all(|rule| rule.matches(frame))
}

pub fn matches_pass_template(frame: &FrameBuffer, template: &PassTemplate, max_diff: f32) -> bool {
    let threshold = max_diff.max(0.0);
    match template.similarity(frame) {
        Some(score) => score <= threshold,
        None => false,
    }
}

pub fn pass_template_similarity(frame: &FrameBuffer, template: &PassTemplate) -> Option<f32> {
    template.similarity(frame)
}

fn matches_timeline_pass_with_rules(frame: &FrameBuffer, rules: &[ColorRule]) -> bool {
    if rules.is_empty() {
        return false;
    }

    let hits: Vec<usize> = rules.iter().map(|rule| rule.hit_count(frame)).collect();
    let strict = hits
        .iter()
        .zip(rules.iter())
        .all(|(count, rule)| *count >= rule.min_pixels);
    if strict {
        return true;
    }

    // Looser fallback: accept slightly under threshold when most pixels align with the target
    // colors. This helps when animation artifacts partially occlude the PASS icon.
    let area = (frame.width as usize)
        .saturating_mul(frame.height as usize)
        .max(1);
    let min_area_hits = ((area as f32) * 0.01).ceil() as usize; // require at least 1% of region
    hits[0] >= min_area_hits
        && hits
            .iter()
            .zip(rules.iter())
            .all(|(count, rule)| *count >= ((rule.min_pixels as f32) * 0.6).ceil() as usize)
}
