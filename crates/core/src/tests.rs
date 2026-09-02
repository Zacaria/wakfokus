use super::platform::{FrameBuffer, Rect};
use super::rules;

fn frame_with_columns(width: u32, height: u32, colors: &[[u8; 3]]) -> FrameBuffer {
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    for (x, chunk_color) in colors.iter().enumerate() {
        for y in 0..height as usize {
            let idx = ((y * width as usize) + x.min(width as usize - 1)) * 4;
            pixels[idx] = chunk_color[2];
            pixels[idx + 1] = chunk_color[1];
            pixels[idx + 2] = chunk_color[0];
            pixels[idx + 3] = 255;
        }
    }
    FrameBuffer {
        width,
        height,
        pixels,
    }
}

fn frame_with_stride(
    width: u32,
    height: u32,
    colors: &[[u8; 3]],
    stride_pixels: usize,
) -> FrameBuffer {
    let stride_bytes = stride_pixels * 4;
    let mut pixels = vec![0u8; stride_bytes * height as usize];
    for (x, chunk_color) in colors.iter().enumerate() {
        for y in 0..height as usize {
            let idx = y * stride_bytes + x.min(stride_pixels - 1) * 4;
            pixels[idx] = chunk_color[2];
            pixels[idx + 1] = chunk_color[1];
            pixels[idx + 2] = chunk_color[0];
            pixels[idx + 3] = 255;
        }
    }
    FrameBuffer {
        width,
        height,
        pixels,
    }
}

#[test]
fn timeline_pass_rules_detect_highlight() {
    let frame = frame_with_columns(3, 60, &[[219, 177, 115], [59, 60, 48], [219, 177, 115]]);
    assert!(rules::matches_timeline_pass(&frame));
}

#[test]
fn timeline_pass_rules_respect_tolerance() {
    let frame = frame_with_columns(3, 60, &[[200, 150, 90], [65, 55, 45], [200, 150, 90]]);
    assert!(rules::matches_timeline_pass(&frame));
}

#[test]
fn timeline_pass_rules_handle_stride_padding() {
    let frame = frame_with_stride(3, 60, &[[219, 177, 115], [59, 60, 48], [219, 177, 115]], 6);
    assert!(rules::matches_timeline_pass(&frame));
}

#[test]
fn timeline_pass_rules_allow_partial_match_as_fallback() {
    // Hits are below strict thresholds (30 < 40) but above relaxed thresholds.
    let frame = frame_with_columns(3, 30, &[[219, 177, 115], [59, 60, 48], [0, 0, 0]]);
    assert!(rules::matches_timeline_pass(&frame));
}

#[test]
fn timeline_pass_rules_reject_when_insufficient_hits() {
    // Too few pixels for either rule; should stay false even with relaxed matching.
    let frame = frame_with_columns(2, 5, &[[219, 177, 115], [0, 0, 0]]);
    assert!(!rules::matches_timeline_pass(&frame));
}

#[test]
fn pass_template_matches_exact_capture() {
    let frame = frame_with_columns(3, 3, &[[10, 20, 30], [200, 210, 220], [10, 20, 30]]);
    let template = crate::config::PassTemplate::from_frame_with_size(&frame, 32).expect("template");
    assert!(rules::matches_pass_template(&frame, &template, 0.10));
}

#[test]
fn pass_template_rejects_different_capture() {
    let frame = frame_with_columns(3, 3, &[[10, 20, 30], [200, 210, 220], [10, 20, 30]]);
    let template = crate::config::PassTemplate::from_frame_with_size(&frame, 32).expect("template");
    let other = frame_with_columns(3, 3, &[[255, 255, 255], [255, 255, 255], [255, 255, 255]]);
    assert!(!rules::matches_pass_template(&other, &template, 0.10));
}

#[test]
fn boutique_rules_detect_menu() {
    let frame = frame_with_columns(
        4,
        40,
        &[[103, 93, 73], [0, 184, 188], [0, 63, 71], [234, 234, 234]],
    );
    assert!(rules::matches_boutique(&frame));
}

#[test]
fn pa_pm_region_within_bounds() {
    let rect = Rect {
        x: 0,
        y: 0,
        width: 800,
        height: 600,
    };
    let region = rules::pa_pm_region(&rect);
    assert!(region.x >= 0 && region.y >= 0);
    assert!(region.x + region.width <= rect.width);
    assert!(region.y + region.height <= rect.height);
}

#[test]
fn timeline_region_covers_the_live_combat_portrait_stack() {
    let rect = Rect {
        x: 0,
        y: 0,
        width: 3440,
        height: 1415,
    };
    let region = rules::timeline_region(&rect);

    assert!(region.x <= 3327);
    assert!(region.x + region.width >= 3416);
    assert!(region.y <= 1043);
    assert!(region.y + region.height >= 1227);
}

#[test]
fn player_name_region_covers_the_live_active_character_label() {
    let rect = Rect {
        x: 0,
        y: 0,
        width: 3440,
        height: 1415,
    };
    let region = rules::player_name_region(&rect);

    assert!(region.x <= 3228);
    assert!(region.x + region.width >= 3434);
    assert!(region.y <= 1260);
    assert!(region.y + region.height >= 1281);
}
