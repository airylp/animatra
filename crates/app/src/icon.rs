//! The icon, drawn by the program itself: a clapperboard with a play triangle.

use image::{ExtendedColorType, ImageEncoder, RgbaImage, codecs::png::PngEncoder};
use std::{fs, path::Path};

/// Distance to a rounded box; negative inside.
fn round_box(x: f32, y: f32, [cx, cy, w, h]: [f32; 4], r: f32) -> f32 {
    let (dx, dy) = ((x - cx).abs() - w / 2.0 + r, (y - cy).abs() - h / 2.0 + r);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

/// Color at a point of the unit square.
fn color(x: f32, y: f32) -> Option<[f32; 3]> {
    if round_box(x, y, [0.5, 0.5, 0.94, 0.94], 0.21) > 0.0 {
        return None;
    }
    let (night, cream, orange) = ([0.13, 0.13, 0.19], [0.97, 0.94, 0.88], [0.93, 0.36, 0.2]);
    let stripes = |x: f32, y: f32, k: f32| if ((x + y * k) / 0.17).rem_euclid(1.0) < 0.5 { cream } else { orange };
    // The upper stick is open, turning around its left end.
    let (s, c) = 0.2f32.sin_cos();
    let (px, py) = (x - 0.2, y - 0.4);
    let (tx, ty) = (px * c - py * s, px * s + py * c);
    if round_box(tx, ty, [0.3, -0.07, 0.62, 0.1], 0.02) < 0.0 {
        return Some(stripes(tx, ty, 0.6));
    }
    if round_box(x, y, [0.5, 0.45, 0.62, 0.1], 0.02) < 0.0 {
        return Some(stripes(x, y, -0.6));
    }
    if round_box(x, y, [0.5, 0.66, 0.62, 0.34], 0.05) < 0.0 {
        let play = x > 0.43 && (y - 0.675).abs() < (0.61 - x) * 0.6;
        return Some(if play { orange } else { cream });
    }
    Some(night)
}

pub fn draw(size: u32) -> RgbaImage {
    const N: u32 = 5;
    RgbaImage::from_fn(size, size, |px, py| {
        let (mut sum, mut a) = ([0.0; 3], 0.0);
        for i in 0..N * N {
            let at = |p: u32, i: u32| (p as f32 + (i as f32 + 0.5) / N as f32) / size as f32;
            if let Some(c) = color(at(px, i % N), at(py, i / N)) {
                a += 1.0;
                (0..3).for_each(|k| sum[k] += c[k]);
            }
        }
        let v = |s: f32| (s / f32::max(a, 1.0) * 255.0) as u8;
        image::Rgba([v(sum[0]), v(sum[1]), v(sum[2]), (a / (N * N) as f32 * 255.0) as u8])
    })
}

fn png(size: u32) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    PngEncoder::new(&mut out).write_image(&draw(size), size, size, ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Files with the names that `iconutil` expects on macOS; Linux uses them too.
pub fn iconset(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for s in [16, 32, 128, 256, 512] {
        fs::write(dir.join(format!("icon_{s}x{s}.png")), png(s)?).map_err(|e| e.to_string())?;
        fs::write(dir.join(format!("icon_{s}x{s}@2x.png")), png(s * 2)?).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn ico(path: &Path) -> Result<(), String> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let images = sizes.iter().map(|&s| png(s)).collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len() as u32;
    for (s, i) in sizes.iter().zip(&images) {
        // 256 is written as 0.
        out.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((i.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        at += i.len() as u32;
    }
    images.iter().for_each(|i| out.extend(i));
    fs::write(path, out).map_err(|e| e.to_string())
}
