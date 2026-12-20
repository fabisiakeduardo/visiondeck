use ab_glyph::{FontArc, PxScale};
use base64::Engine;
use image::{DynamicImage, ImageBuffer, Rgb, RgbImage, Rgba, RgbaImage, imageops::FilterType};
use imageproc::drawing::{draw_filled_rect_mut, draw_text_mut, text_size};
use imageproc::rect::Rect;
use std::sync::OnceLock;

use crate::config::KeyConfig;

static FONT: OnceLock<FontArc> = OnceLock::new();

pub fn get_font() -> &'static FontArc {
    FONT.get_or_init(|| {
        let candidates = [
            "/usr/share/fonts/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
        ];
        for p in candidates {
            if let Ok(bytes) = std::fs::read(p) {
                if let Ok(font) = FontArc::try_from_vec(bytes) {
                    return font;
                }
            }
        }
        panic!("Nenhuma fonte TTF encontrada no sistema");
    })
}

pub fn parse_hex_color(hex: &str, fallback: [u8; 3]) -> [u8; 3] {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return [r, g, b];
        }
    }
    fallback
}

/// Decodes a base64 data URI (PNG, JPEG, WebP, or SVG) into a DynamicImage
pub fn decode_data_url_image(data_url: &str, w: u32, h: u32) -> Option<DynamicImage> {
    let (meta, payload) = data_url.split_once(',')?;
    let bytes = if meta.contains("base64") {
        base64::engine::general_purpose::STANDARD
            .decode(payload.trim())
            .ok()?
    } else {
        payload.as_bytes().to_vec()
    };

    if meta.contains("svg") || bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") {
        render_svg(&bytes, w, h)
    } else {
        image::load_from_memory(&bytes).ok()
    }
}

pub fn render_svg(svg_bytes: &[u8], w: u32, h: u32) -> Option<DynamicImage> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(svg_bytes, &opt).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    let sz = tree.size();
    let sx = w as f32 / sz.width().max(1.0);
    let sy = h as f32 / sz.height().max(1.0);
    let scale = sx.min(sy);
    let tx = (w as f32 - sz.width() * scale) * 0.5;
    let ty = (h as f32 - sz.height() * scale) * 0.5;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let rgba = RgbaImage::from_raw(w, h, pixmap.take())?;
    Some(DynamicImage::ImageRgba8(rgba))
}

#[derive(Debug, Clone, Default)]
pub struct TileOverlay {
    pub value_text: Option<String>,
    pub sub_text: Option<String>,
    pub progress: Option<f32>,
    pub badge_color: Option<[u8; 3]>,
    pub plugin_image_data_url: Option<String>,
    pub plugin_title: Option<String>,
}

/// Renders a polished Stream Deck-grade button tile (85x85 main / 80x80 side)
pub fn render_key_tile(key: &KeyConfig, overlay: Option<&TileOverlay>) -> DynamicImage {
    let size: u32 = if key.slot >= 15 { 80 } else { 85 };
    let bg = parse_hex_color(&key.bg_color, [18, 22, 34]);
    let fg = parse_hex_color(&key.fg_color, [248, 250, 252]);
    let accent = overlay
        .and_then(|o| o.badge_color)
        .unwrap_or_else(|| parse_hex_color(&key.accent_color, [99, 102, 241]));

    // Empty/unconfigured slot: pure dark matte so it blends seamlessly with the 854x480 background
    let is_empty = key.label.is_empty()
        && key.sublabel.is_empty()
        && key.icon_name.is_none()
        && key.icon_data_url.is_none()
        && overlay.is_none();
    if is_empty {
        return DynamicImage::ImageRgb8(ImageBuffer::from_pixel(size, size, Rgb([9, 12, 20])));
    }

    // Smooth dark glass gradient with subtle rounded-corner vignette
    let mut img: RgbImage = ImageBuffer::new(size, size);
    let sf = size as f32;
    for y in 0..size {
        let ty = y as f32 / sf;
        for x in 0..size {
            let edge = x == 0 || y == 0 || x == size - 1 || y == size - 1;
            if edge {
                // Subtle hairline border tinted with accent
                img.put_pixel(
                    x,
                    y,
                    Rgb([
                        ((bg[0] as u16 * 3 + accent[0] as u16) / 4) as u8,
                        ((bg[1] as u16 * 3 + accent[1] as u16) / 4) as u8,
                        ((bg[2] as u16 * 3 + accent[2] as u16) / 4) as u8,
                    ]),
                );
            } else {
                let top_glow = (1.0 - ty).powi(2) * 0.14;
                let r = (bg[0] as f32 * (1.0 - ty * 0.22) + accent[0] as f32 * top_glow).clamp(0.0, 255.0) as u8;
                let g = (bg[1] as f32 * (1.0 - ty * 0.22) + accent[1] as f32 * top_glow).clamp(0.0, 255.0) as u8;
                let b = (bg[2] as f32 * (1.0 - ty * 0.22) + accent[2] as f32 * top_glow).clamp(0.0, 255.0) as u8;
                img.put_pixel(x, y, Rgb([r, g, b]));
            }
        }
    }

    // 1. Stream Deck plugin image OR uploaded custom image
    let custom_img_url = overlay
        .and_then(|o| o.plugin_image_data_url.as_deref())
        .or(key.icon_data_url.as_deref());

    if let Some(url) = custom_img_url {
        if let Some(decoded) = decode_data_url_image(url, size, size) {
            let rgba = decoded.resize_exact(size, size, FilterType::Lanczos3).into_rgba8();
            blend_rgba_at(&mut img, &rgba, 0, 0);
            let title = overlay
                .and_then(|o| o.plugin_title.as_deref())
                .filter(|s| !s.is_empty())
                .unwrap_or(&key.label);
            if !title.is_empty() && overlay.and_then(|o| o.plugin_image_data_url.as_ref()).is_some() {
                draw_centered_text(&mut img, title, (size - 17) as i32, 12.0, fg);
            }
            return DynamicImage::ImageRgb8(img);
        }
    }

    // Remote Multi-PC top pill
    if key.target != "local" && !key.target.is_empty() {
        draw_filled_rect_mut(&mut img, Rect::at(2, 2).of_size(size - 4, 13), Rgb([6, 182, 212]));
        draw_centered_text(&mut img, &key.target.to_uppercase(), 3, 10.0, [9, 12, 20]);
    }

    // 2. Live Widget rendering (Clock, CPU, RAM, Temp, Volume, Docker, Multi-PC)
    if let Some(ov) = overlay {
        if let Some(val) = &ov.value_text {
            let label = &key.label;
            if !label.is_empty() {
                draw_centered_text(&mut img, label, 9, 11.0, accent);
            }
            let val_scale = if val.len() <= 4 {
                23.0
            } else if val.len() <= 6 {
                18.0
            } else {
                13.5
            };
            draw_centered_text(&mut img, val, 28, val_scale, fg);

            if let Some(sub) = &ov.sub_text {
                if !sub.is_empty() {
                    draw_centered_text(&mut img, sub, 53, 10.5, [170, 185, 205]);
                }
            }

            if let Some(pct) = ov.progress {
                let bar_w = size - 18;
                let fill_w = ((bar_w as f32) * pct.clamp(0.0, 1.0)) as u32;
                let bar_y = (size - 13) as i32;
                draw_filled_rect_mut(&mut img, Rect::at(9, bar_y).of_size(bar_w, 5), Rgb([32, 39, 58]));
                if fill_w > 0 {
                    draw_filled_rect_mut(&mut img, Rect::at(9, bar_y).of_size(fill_w, 5), Rgb(accent));
                }
            }
            return DynamicImage::ImageRgb8(img);
        }
    }

    // 3. Built-in crisp SVG vector icon + clean label
    let title = overlay
        .and_then(|o| o.plugin_title.as_deref())
        .filter(|s| !s.is_empty())
        .unwrap_or(&key.label);

    if let Some(icon_name) = key.icon_name.as_deref().filter(|s| !s.is_empty()) {
        let hex = format!("#{:02X}{:02X}{:02X}", accent[0], accent[1], accent[2]);
        if let Some(svg) = crate::icons::icon_svg(icon_name, &hex) {
            let icon_sz = if title.is_empty() { 44 } else { 36 };
            if let Some(icon_img) = render_svg(svg.as_bytes(), icon_sz, icon_sz) {
                let rgba = icon_img.into_rgba8();
                let ox = (size - icon_sz) / 2;
                let oy = if title.is_empty() { (size - icon_sz) / 2 } else { 15 };
                blend_rgba_at(&mut img, &rgba, ox, oy);
            }
        }
        if !title.is_empty() {
            let scale = if title.len() <= 7 { 12.0 } else { 10.5 };
            draw_centered_text(&mut img, title, (size - 21) as i32, scale, fg);
        }
        return DynamicImage::ImageRgb8(img);
    }

    // 4. Text-only button fallback
    if !title.is_empty() {
        let scale = if title.len() <= 5 { 18.0 } else if title.len() <= 8 { 14.0 } else { 11.5 };
        let y = if key.sublabel.is_empty() { (size as i32 / 2) - 8 } else { 26 };
        draw_centered_text(&mut img, title, y, scale, fg);
    }
    if !key.sublabel.is_empty() {
        draw_centered_text(&mut img, &key.sublabel, 50, 10.5, accent);
    }

    DynamicImage::ImageRgb8(img)
}

fn draw_centered_text(img: &mut RgbImage, text: &str, y: i32, size_px: f32, color: [u8; 3]) {
    let font = get_font();
    let scale = PxScale::from(size_px);
    let (tw, _th) = text_size(scale, font, text);
    let x = ((img.width() as i32) - (tw as i32)) / 2;
    draw_text_mut(img, Rgb(color), x.max(3), y, scale, font, text);
}

fn blend_rgba_at(dst: &mut RgbImage, src: &RgbaImage, ox: u32, oy: u32) {
    let (dw, dh) = dst.dimensions();
    for (x, y, Rgba([sr, sg, sb, sa])) in src.enumerate_pixels() {
        if *sa == 0 {
            continue;
        }
        let tx = ox + x;
        let ty = oy + y;
        if tx >= dw || ty >= dh {
            continue;
        }
        let p = dst.get_pixel_mut(tx, ty);
        let a = *sa as f32 / 255.0;
        let inv = 1.0 - a;
        p[0] = (*sr as f32 * a + p[0] as f32 * inv) as u8;
        p[1] = (*sg as f32 * a + p[1] as f32 * inv) as u8;
        p[2] = (*sb as f32 * a + p[2] as f32 * inv) as u8;
    }
}

pub fn image_to_png_data_url(img: &DynamicImage) -> String {
    let mut buf = Vec::new();
    let _ = img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png);
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(buf)
    )
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TrayNotification {
    pub source: String,
    pub title: String,
    pub body: String,
    pub time: String,
    pub color: String,
}

/// Renders a seamless full-height 164x480 vertical Notification & Agent Tray onto the
/// right-hand strip of the 854x480 LCD framebuffer (zero gaps, replaces 3-square layout!).
pub fn render_full_side_tray(items: &[TrayNotification], cpu_pct: f32, ram_pct: f32) -> DynamicImage {
    let mut full: RgbImage = ImageBuffer::from_pixel(854, 480, Rgb([9, 12, 20]));
    let x0 = 692i32;
    let w = 156u32;

    draw_filled_rect_mut(&mut full, Rect::at(x0, 0).of_size(w, 480), Rgb([12, 16, 27]));
    draw_filled_rect_mut(&mut full, Rect::at(x0, 0).of_size(w, 4), Rgb([99, 102, 241]));

    let now = chrono::Local::now();
    let clock = now.format("%H:%M").to_string();
    let font = get_font();
    draw_text_mut(&mut full, Rgb([248, 250, 252]), x0 + 16, 14, PxScale::from(34.0), font, &clock);
    let date_s = now.format("%d/%m %a").to_string().to_uppercase();
    draw_text_mut(&mut full, Rgb([148, 163, 184]), x0 + 18, 52, PxScale::from(13.0), font, &date_s);

    let stats = format!("CPU {:.0}%  RAM {:.0}%", cpu_pct, ram_pct);
    draw_filled_rect_mut(&mut full, Rect::at(x0 + 8, 74).of_size(w - 16, 22), Rgb([20, 27, 45]));
    draw_text_mut(&mut full, Rgb([56, 189, 248]), x0 + 14, 78, PxScale::from(12.0), font, &stats);

    draw_text_mut(&mut full, Rgb([129, 140, 248]), x0 + 12, 106, PxScale::from(12.5), font, "AGENTES & TRAY");
    draw_filled_rect_mut(&mut full, Rect::at(x0 + 10, 124).of_size(w - 20, 1), Rgb([38, 48, 72]));

    let mut y = 134i32;
    for item in items.iter().take(4) {
        let acc = parse_hex_color(&item.color, [99, 102, 241]);
        draw_filled_rect_mut(&mut full, Rect::at(x0 + 8, y).of_size(w - 16, 76), Rgb([19, 25, 42]));
        draw_filled_rect_mut(&mut full, Rect::at(x0 + 8, y).of_size(4, 76), Rgb(acc));

        let hdr: String = format!("{}  {}", item.source.to_uppercase(), item.time)
            .chars()
            .take(18)
            .collect();
        draw_text_mut(&mut full, Rgb(acc), x0 + 18, y + 7, PxScale::from(11.0), font, &hdr);

        let title: String = item.title.chars().take(15).collect();
        draw_text_mut(&mut full, Rgb([248, 250, 252]), x0 + 18, y + 25, PxScale::from(14.5), font, &title);

        let body: String = item.body.chars().take(18).collect();
        draw_text_mut(&mut full, Rgb([165, 180, 203]), x0 + 18, y + 48, PxScale::from(12.0), font, &body);

        y += 84;
    }

    DynamicImage::ImageRgb8(full)
}
