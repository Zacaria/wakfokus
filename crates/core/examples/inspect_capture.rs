#![cfg(feature = "dump-captures")]

use image::ImageReader;
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args().nth(1).expect("usage: inspect_capture <PNG>");
    let img = ImageReader::open(&path)?.decode()?.to_rgba8();
    println!("{}: {}x{}", path, img.width(), img.height());

    let mut non_empty: Vec<(usize, Vec<[u8; 4]>)> = Vec::new();
    for (y, row) in img.rows().enumerate() {
        let vals: Vec<[u8; 4]> = row.map(|px| px.0).collect();
        if vals.iter().any(|p| p[3] != 0) {
            non_empty.push((y, vals));
        }
    }

    let show = 10;
    for (y, vals) in non_empty.iter().take(show) {
        println!("top row {y:03}: {:?}", vals);
    }
    if non_empty.len() > show {
        println!("...");
        for (y, vals) in non_empty.iter().rev().take(show).rev() {
            println!("bottom row {y:03}: {:?}", vals);
        }
    }

    let mut counts = vec![0usize; img.width() as usize];
    for row in img.rows() {
        for (idx, px) in row.enumerate() {
            if px.0[3] != 0 {
                counts[idx] += 1;
            }
        }
    }
    println!("non-zero counts per column: {counts:?}");

    Ok(())
}
