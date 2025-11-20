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
