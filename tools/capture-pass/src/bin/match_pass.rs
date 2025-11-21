use anyhow::{Context, Result};
use image::{imageops::FilterType, DynamicImage, GenericImageView, RgbImage};
use std::path::Path;

fn main() -> Result<()> {
    let full_raw = load_image("knowledge/screen_turn_reference.jpg")?;
    let tpl_raw = load_image("knowledge/pass_region_reference.jpg")?;

    // Downscale to speed up matching.
    let full = resize_half(&full_raw).to_rgb8();
    let tpl = resize_half(&tpl_raw).to_rgb8();

    let (fw, fh) = full.dimensions();
    let (tw, th) = tpl.dimensions();
    println!("full: {}x{} tpl: {}x{}", fw, fh, tw, th);

    let (best_x, best_y, best_score) = find_best_match(&full, &tpl)?;
    println!(
        "best match at x={}, y={}, score={}",
        best_x, best_y, best_score
    );

    Ok(())
}

fn load_image<P: AsRef<Path>>(path: P) -> Result<DynamicImage> {
    image::open(path.as_ref()).with_context(|| format!("failed to open {:?}", path.as_ref()))
}

fn resize_half(img: &DynamicImage) -> DynamicImage {
    let (w, h) = img.dimensions();
    let nw = (w as f32 * 0.5).max(1.0) as u32;
    let nh = (h as f32 * 0.5).max(1.0) as u32;
    img.resize_exact(nw, nh, FilterType::Lanczos3)
}

fn find_best_match(full: &RgbImage, tpl: &RgbImage) -> Result<(u32, u32, u64)> {
    let (fw, fh) = full.dimensions();
    let (tw, th) = tpl.dimensions();
    if tw > fw || th > fh {
        return Err(anyhow::anyhow!("template larger than image"));
    }

    let mut best = (0, 0, u64::MAX);
    // Limit search to bottom-right quadrant to save time (where HUD lives).
    let x_start = (fw as f32 * 0.85) as u32;
    let x_end = ((fw as f32 * 0.93) as u32).min(fw.saturating_sub(tw));
    let y_start = (fh as f32 * 0.85) as u32;
    let y_end = ((fh as f32 * 0.93) as u32).min(fh.saturating_sub(th));
    println!(
        "search window: x {}..{}, y {}..{} (positions ~ {})",
        x_start,
        x_end,
        y_start,
        y_end,
        (x_end - x_start + 1) as u64 * (y_end - y_start + 1) as u64
    );

    for y in y_start..=y_end {
        for x in x_start..=x_end {
            let score = sad(full, tpl, x, y, tw, th);
            if score < best.2 {
                best = (x, y, score);
            }
        }
    }

    Ok(best)
}

fn sad(full: &RgbImage, tpl: &RgbImage, ox: u32, oy: u32, tw: u32, th: u32) -> u64 {
    let mut acc: u64 = 0;
    let full_stride = full.width() as usize * 3;
    let tpl_stride = tpl.width() as usize * 3;
    let fb = full.as_raw();
    let tb = tpl.as_raw();
    for ty in 0..th {
        let f_off = ((oy + ty) as usize * full_stride) + (ox as usize * 3);
        let t_off = (ty as usize * tpl_stride);
        for tx in 0..tw as usize {
            let fi = f_off + tx * 3;
            let ti = t_off + tx * 3;
            let a0 = fb[fi] as i32;
            let a1 = fb[fi + 1] as i32;
            let a2 = fb[fi + 2] as i32;
            let b0 = tb[ti] as i32;
            let b1 = tb[ti + 1] as i32;
            let b2 = tb[ti + 2] as i32;
            acc += (a0 - b0).unsigned_abs() as u64;
            acc += (a1 - b1).unsigned_abs() as u64;
            acc += (a2 - b2).unsigned_abs() as u64;
        }
    }
    acc
}
