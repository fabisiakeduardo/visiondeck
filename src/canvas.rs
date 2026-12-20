use image::{DynamicImage, ImageBuffer, Rgb, RgbImage, imageops::FilterType};

/// Total logical canvas spanning 6 columns (5 main + 1 side) x 3 rows with bezel compensation
const TILE_W: u32 = 85;
const TILE_H: u32 = 85;
const GAP_X: u32 = 18;
const GAP_Y: u32 = 18;
const TOTAL_W: u32 = 6 * TILE_W + 5 * GAP_X; // 600
const TOTAL_H: u32 = 3 * TILE_H + 2 * GAP_Y; // 291

/// Slices a full spanning image into 18 tiles (0..14 main 5x3, 15..17 side 1x3)
pub fn slice_spanning_image(img: &DynamicImage) -> Vec<(u8, DynamicImage)> {
    let resized = img.resize_exact(TOTAL_W, TOTAL_H, FilterType::Lanczos3);
    let mut out = Vec::with_capacity(18);

    // Main 5x3 grid (slots 0..14)
    for row in 0..3u32 {
        for col in 0..5u32 {
            let slot = (row * 5 + col) as u8;
            let x = col * (TILE_W + GAP_X);
            let y = row * (TILE_H + GAP_Y);
            out.push((slot, resized.crop_imm(x, y, TILE_W, TILE_H)));
        }
    }

    // Side display column (col 5 -> slots 15, 16, 17)
    for row in 0..3u32 {
        let slot = 15 + row as u8;
        let x = 5 * (TILE_W + GAP_X);
        let y = row * (TILE_H + GAP_Y);
        out.push((slot, resized.crop_imm(x, y, TILE_W, TILE_H)));
    }

    out
}

/// Generates a procedural animated shader frame spanning the entire deck
pub fn render_shader_frame(preset: &str, t: f32) -> DynamicImage {
    // Render at half resolution for speed, then scale up cleanly
    let w = 200u32;
    let h = 97u32;
    let mut img: RgbImage = ImageBuffer::new(w, h);

    match preset {
        "aurora" => {
            for y in 0..h {
                let ny = y as f32 / h as f32;
                for x in 0..w {
                    let nx = x as f32 / w as f32;
                    let wave1 = ((nx * 4.5 + t * 1.4).sin() + (ny * 3.0 - t * 0.9).cos()) * 0.5;
                    let wave2 = ((nx * 2.5 - ny * 4.0 + t * 1.1).sin()) * 0.5;
                    let band = (wave1 + wave2 + 1.0) * 0.5;
                    let r = ((band * 110.0) + (1.0 - ny) * 40.0).clamp(0.0, 255.0) as u8;
                    let g = ((band * 220.0 + 30.0) * (0.4 + 0.6 * (nx + t * 0.3).sin().abs())).clamp(0.0, 255.0) as u8;
                    let b = ((180.0 + wave2 * 140.0)).clamp(0.0, 255.0) as u8;
                    img.put_pixel(x, y, Rgb([r, g, b]));
                }
            }
        }
        "plasma" => {
            for y in 0..h {
                let ny = y as f32 / h as f32 * 6.0;
                for x in 0..w {
                    let nx = x as f32 / w as f32 * 10.0;
                    let v = (nx + t * 2.0).sin()
                        + (ny + t * 1.5).sin()
                        + ((nx + ny + t * 1.8) * 0.7).sin()
                        + (((nx - 5.0).powi(2) + (ny - 3.0).powi(2)).sqrt() - t * 2.5).sin();
                    let r = (((v * 1.2).sin() * 0.5 + 0.5) * 255.0) as u8;
                    let g = (((v * 1.2 + 2.09).sin() * 0.5 + 0.5) * 255.0) as u8;
                    let b = (((v * 1.2 + 4.18).sin() * 0.5 + 0.5) * 255.0) as u8;
                    img.put_pixel(x, y, Rgb([r, g, b]));
                }
            }
        }
        "matrix" => {
            for y in 0..h {
                let ny = y as f32 / h as f32;
                for x in 0..w {
                    let col = x / 6;
                    let speed = 0.6 + ((col * 37) % 10) as f32 * 0.14;
                    let offset = ((col * 91) % 100) as f32 / 100.0;
                    let head = (t * speed + offset).fract();
                    let dist = (head - ny).rem_euclid(1.0);
                    let intensity = if dist < 0.04 {
                        1.0
                    } else if dist < 0.45 {
                        (1.0 - dist / 0.45).powf(2.0) * 0.85
                    } else {
                        0.03
                    };
                    let in_stripe = (x % 6) < 4;
                    let m = if in_stripe { intensity } else { 0.02 };
                    let r = if dist < 0.04 && in_stripe { 180 } else { (m * 20.0) as u8 };
                    let g = (m * 255.0) as u8;
                    let b = (m * 60.0) as u8;
                    img.put_pixel(x, y, Rgb([r, g, b]));
                }
            }
        }
        _ => {
            for y in 0..h {
                for x in 0..w {
                    img.put_pixel(x, y, Rgb([15, 20, 32]));
                }
            }
        }
    }

    DynamicImage::ImageRgb8(img)
}
