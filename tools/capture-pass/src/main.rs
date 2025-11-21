use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use wakfocus_core::platform::{CaptureRegion, Platform, WindowInfo};
use wakfocus_core::rules;

#[cfg(windows)]
type PlatformImpl = wakfocus_platform_win::WindowsPlatform;
#[cfg(target_os = "macos")]
type PlatformImpl = wakfocus_platform_mac::MacPlatform;

fn main() -> Result<()> {
    let platform = PlatformImpl::new();
    let windows = platform.enumerate_windows()?;
    let wakfu: Vec<WindowInfo> = windows
        .into_iter()
        .filter(|w| w.title.contains("WAKFU"))
        .collect();

    if wakfu.is_empty() {
        println!("No Wakfu windows found");
        return Ok(());
    }

    let out_dir = PathBuf::from("/tmp/wakfocus_pass_samples");
    fs::create_dir_all(&out_dir).ok();

    for info in wakfu {
        let region = pass_region(&info);
        let frame = platform
            .capture_region(info.handle, region)
            .with_context(|| format!("capture failed for {}", info.title))?;

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let path = out_dir.join(format!("pass-{}-{}.png", info.handle.0, timestamp));
        let expected = (frame.width as usize) * (frame.height as usize) * 4;
        let data = frame.as_slice();
        let row_stride = data
            .len()
            .checked_div(frame.height as usize)
            .unwrap_or(expected);
        if row_stride < frame.width as usize * 4 {
            println!(
                "Skipping {} (row_stride too small: {} for width {})",
                info.title, row_stride, frame.width
            );
            continue;
        }
        println!(
            "Buffer len={}, row_stride={} (expected {}), width={}, height={}",
            data.len(),
            row_stride,
            frame.width as usize * 4,
            frame.width,
            frame.height
        );
        let mut rgba = Vec::with_capacity(expected);
        for y in 0..frame.height as usize {
            let start = y * row_stride;
            let end = start + frame.width as usize * 4;
            if end > data.len() {
                break;
            }
            for px in data[start..end].chunks(4) {
                let b = px.get(0).copied().unwrap_or(0);
                let g = px.get(1).copied().unwrap_or(0);
                let r = px.get(2).copied().unwrap_or(0);
                let a = px.get(3).copied().unwrap_or(255);
                rgba.extend_from_slice(&[r, g, b, a]);
            }
        }
        image::save_buffer(
            &path,
            &rgba,
            frame.width,
            frame.height,
            image::ColorType::Rgba8,
        )?;
        println!(
            "Saved {}x{} pass region for '{}' at {}",
            frame.width,
            frame.height,
            info.title,
            path.display()
        );
    }

    Ok(())
}

fn pass_region(info: &WindowInfo) -> CaptureRegion {
    // Allow overrides for interactive tuning
    let base = rules::pass_region(&info.bounds);
    let dx = std::env::var("PASS_DX")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);
    let dy = std::env::var("PASS_DY")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);
    let w = std::env::var("PASS_W")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(base.width);
    let h = std::env::var("PASS_H")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(base.height);
    let region = CaptureRegion {
        x: base.x + dx,
        y: base.y + dy,
        width: w,
        height: h,
    };

    println!(
        "Sampling pass region at x={}, y={}, w={}, h={} for {}",
        region.x, region.y, region.width, region.height, info.title
    );

    region
}
