use ab_glyph::{FontArc, PxScale};
use base64::Engine;
use image::{DynamicImage, ImageBuffer, Rgb, RgbImage, Rgba, RgbaImage, imageops::FilterType};
use imageproc::drawing::{draw_filled_rect_mut, draw_text_mut, text_size};
use imageproc::rect::Rect;
use std::sync::OnceLock;

use crate::config::KeyConfig;

static FONT: OnceLock<FontArc> = OnceLock::new();
static USVG_FONTDB: OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> = OnceLock::new();

fn get_usvg_fontdb() -> std::sync::Arc<resvg::usvg::fontdb::Database> {
    USVG_FONTDB
        .get_or_init(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            std::sync::Arc::new(db)
        })
        .clone()
}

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

/// Decodes a data URI (base64 OR percent-encoded SVG/PNG/JPEG/WebP) into a DynamicImage
pub fn decode_data_url_image(data_url: &str, w: u32, h: u32) -> Option<DynamicImage> {
    let (meta, payload) = data_url.split_once(',')?;
    let bytes = if meta.contains("base64") {
        let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
        base64::engine::general_purpose::STANDARD
            .decode(cleaned)
            .ok()?
    } else {
        percent_decode(payload)
    };

    if meta.contains("svg") || bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") {
        render_svg(&bytes, w, h)
    } else {
        image::load_from_memory(&bytes).ok()
    }
}

fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

pub fn render_svg(svg_bytes: &[u8], w: u32, h: u32) -> Option<DynamicImage> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb = get_usvg_fontdb();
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

/// Renders a full-bleed 103x103 Stream Deck tile on pure black (#000000) so edges
/// blend invisibly into the physical keycap window — only crisp icon/text or the plugin's exact render!
pub fn render_key_tile(key: &KeyConfig, overlay: Option<&TileOverlay>) -> DynamicImage {
    let size: u32 = if key.slot >= 15 { 85 } else { 103 };
    let fg = parse_hex_color(&key.fg_color, [248, 250, 252]);
    let accent = overlay
        .and_then(|o| o.badge_color)
        .unwrap_or_else(|| parse_hex_color(&key.accent_color, [99, 102, 241]));

    // Pure black canvas so keycap bezels disappear seamlessly
    let mut img: RgbImage = ImageBuffer::from_pixel(size, size, Rgb([0, 0, 0]));

    // 1. Stream Deck plugin exact render OR uploaded custom image (100% faithful, zero box/border!)
    let custom_img_url = overlay
        .and_then(|o| o.plugin_image_data_url.as_deref())
        .or(key.icon_data_url.as_deref());

    if let Some(url) = custom_img_url {
        if let Some(decoded) = decode_data_url_image(url, size, size) {
            let rgba = decoded.resize_exact(size, size, FilterType::Lanczos3).into_rgba8();
            blend_rgba_at(&mut img, &rgba, 0, 0);
            if let Some(title) = overlay.and_then(|o| o.plugin_title.as_deref()).filter(|s| !s.is_empty()) {
                draw_centered_text(&mut img, title, (size - 20) as i32, 13.5, fg);
            }
            return DynamicImage::ImageRgb8(img);
        }
    }

    // Empty/unconfigured slot: pure black
    let is_empty = key.label.is_empty()
        && key.sublabel.is_empty()
        && key.icon_name.is_none()
        && overlay.is_none();
    if is_empty {
        return DynamicImage::ImageRgb8(img);
    }

    // Remote Multi-PC top pill
    if key.target != "local" && !key.target.is_empty() {
        draw_filled_rect_mut(&mut img, Rect::at(4, 3).of_size(size - 8, 15), Rgb([6, 182, 212]));
        draw_centered_text(&mut img, &key.target.to_uppercase(), 4, 11.0, [9, 12, 20]);
    }

    // 2. Live Widget rendering (Clock, CPU, RAM, Temp, Volume, Docker, Multi-PC)
    if let Some(ov) = overlay {
        if let Some(val) = &ov.value_text {
            let label = &key.label;
            if !label.is_empty() {
                draw_centered_text(&mut img, label, 10, 12.5, accent);
            }
            let val_scale = if val.len() <= 4 {
                28.0
            } else if val.len() <= 6 {
                22.0
            } else {
                16.0
            };
            draw_centered_text(&mut img, val, 34, val_scale, fg);

            if let Some(sub) = &ov.sub_text {
                if !sub.is_empty() {
                    draw_centered_text(&mut img, sub, 66, 12.0, [170, 185, 205]);
                }
            }

            if let Some(pct) = ov.progress {
                let bar_w = size - 20;
                let fill_w = ((bar_w as f32) * pct.clamp(0.0, 1.0)) as u32;
                let bar_y = (size - 15) as i32;
                draw_filled_rect_mut(&mut img, Rect::at(10, bar_y).of_size(bar_w, 6), Rgb([32, 39, 58]));
                if fill_w > 0 {
                    draw_filled_rect_mut(&mut img, Rect::at(10, bar_y).of_size(fill_w, 6), Rgb(accent));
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
            let icon_sz = if title.is_empty() { 54 } else { 44 };
            if let Some(icon_img) = render_svg(svg.as_bytes(), icon_sz, icon_sz) {
                let rgba = icon_img.into_rgba8();
                let ox = (size - icon_sz) / 2;
                let oy = if title.is_empty() { (size - icon_sz) / 2 } else { 18 };
                blend_rgba_at(&mut img, &rgba, ox, oy);
            }
        }
        if !title.is_empty() {
            let scale = if title.len() <= 7 { 14.0 } else { 12.0 };
            draw_centered_text(&mut img, title, (size - 24) as i32, scale, fg);
        }
        return DynamicImage::ImageRgb8(img);
    }

    // 4. Text-only button fallback
    if !title.is_empty() {
        let scale = if title.len() <= 5 { 22.0 } else if title.len() <= 8 { 16.5 } else { 13.5 };
        let y = if key.sublabel.is_empty() { (size as i32 / 2) - 10 } else { 32 };
        draw_centered_text(&mut img, title, y, scale, fg);
    }
    if !key.sublabel.is_empty() {
        draw_centered_text(&mut img, &key.sublabel, 62, 12.5, accent);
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

/// Applies a tactile pressed-down scale (~90% inset) + crisp glowing accent ring on #000000
pub fn apply_press_effect(tile: &DynamicImage, accent_hex: &str) -> DynamicImage {
    let w = tile.width();
    let h = tile.height();
    let accent = parse_hex_color(accent_hex, [99, 102, 241]);
    let inset = 6u32;
    let inner_w = w.saturating_sub(inset * 2).max(1);
    let inner_h = h.saturating_sub(inset * 2).max(1);
    let shrunk = tile
        .resize_exact(inner_w, inner_h, FilterType::Triangle)
        .into_rgb8();

    let mut out: RgbImage = ImageBuffer::from_pixel(w, h, Rgb([0, 0, 0]));
    // Subtle outer glow frame (2px)
    let glow = Rgb([
        ((accent[0] as u16 * 3 + 255) / 4) as u8,
        ((accent[1] as u16 * 3 + 255) / 4) as u8,
        ((accent[2] as u16 * 3 + 255) / 4) as u8,
    ]);
    draw_filled_rect_mut(&mut out, Rect::at(0, 0).of_size(w, 2), glow);
    draw_filled_rect_mut(&mut out, Rect::at(0, (h - 2) as i32).of_size(w, 2), glow);
    draw_filled_rect_mut(&mut out, Rect::at(0, 0).of_size(2, h), glow);
    draw_filled_rect_mut(&mut out, Rect::at((w - 2) as i32, 0).of_size(2, h), glow);

    for (x, y, px) in shrunk.enumerate_pixels() {
        out.put_pixel(x + inset, y + inset, *px);
    }
    DynamicImage::ImageRgb8(out)
}

/// Renders a sleek, pure-black (#000000) OLED-style 85x406 vertical Agent & Notification Screen
/// matching the exact physical side screen window (u=759, v=35, w=85, h=406).
pub fn render_side_tray(
    items: &[TrayNotification],
    cpu_pct: f32,
    ram_pct: f32,
    gpu_pct: Option<f32>,
    orca_running: bool,
    openbot_running: bool,
) -> DynamicImage {
    let w = crate::hid::SIDE_PHYS_W;
    let h = crate::hid::SIDE_PHYS_H;
    // Pure #000000 OLED black — blends seamlessly into the physical bezel!
    let mut img: RgbImage = ImageBuffer::from_pixel(w, h, Rgb([0, 0, 0]));
    let font = get_font();

    // 1. Minimalist Clock + Ultra-thin 1px seconds progress hairline + Date
    let now = chrono::Local::now();
    let clock = now.format("%H:%M").to_string();
    draw_centered_text(&mut img, &clock, 6, 27.0, [250, 250, 252]);

    let sec = now.format("%S").to_string().parse::<f32>().unwrap_or(0.0);
    let sec_w = ((sec / 59.0) * (w - 16) as f32).round().max(2.0) as u32;
    draw_filled_rect_mut(&mut img, Rect::at(8, 36).of_size(w - 16, 1), Rgb([28, 32, 44]));
    draw_filled_rect_mut(&mut img, Rect::at(8, 36).of_size(sec_w, 1), Rgb([56, 189, 248]));

    let date_s = now.format("%d %b").to_string().to_uppercase();
    draw_centered_text(&mut img, &date_s, 41, 10.5, [115, 125, 145]);

    // 2. LIVE AGENTS — sleek pure-black rows with glowing status dots (no chunky boxes!)
    draw_filled_rect_mut(&mut img, Rect::at(6, 59).of_size(w - 12, 1), Rgb([24, 28, 38]));
    draw_text_mut(&mut img, Rgb([100, 112, 138]), 7, 64, PxScale::from(9.5), font, "AGENTES");

    let agents: [(&str, bool, [u8; 3]); 2] = [
        ("ORCA", orca_running, [16, 185, 129]),
        ("OPENBOT", openbot_running || items.iter().any(|i| i.source.eq_ignore_ascii_case("OPENBOT")), [6, 182, 212]),
    ];

    let mut ay = 80i32;
    for (name, active, col) in agents {
        let dot_col = if active { Rgb(col) } else { Rgb([60, 66, 82]) };
        // Crisp 6x6 status dot
        draw_filled_rect_mut(&mut img, Rect::at(7, ay + 4).of_size(6, 6), dot_col);
        draw_text_mut(
            &mut img,
            if active { Rgb([240, 244, 252]) } else { Rgb([100, 110, 130]) },
            17,
            ay,
            PxScale::from(11.5),
            font,
            name,
        );
        let st = if active { "ON" } else { "--" };
        draw_text_mut(
            &mut img,
            if active { Rgb(col) } else { Rgb([60, 66, 82]) },
            64,
            ay + 1,
            PxScale::from(9.5),
            font,
            st,
        );
        ay += 19;
    }

    // 3. FEED / NOTIFICAÇÕES — pure black, subtle hairlines + glowing left accent pill
    draw_filled_rect_mut(&mut img, Rect::at(6, 122).of_size(w - 12, 1), Rgb([24, 28, 38]));
    draw_text_mut(&mut img, Rgb([100, 112, 138]), 7, 127, PxScale::from(9.5), font, "FEED");

    let mut y = 144i32;
    for item in items.iter().take(4) {
        if y + 48 > 356 {
            break;
        }
        let acc = parse_hex_color(&item.color, [99, 102, 241]);
        // Sleek 2px glowing vertical accent bar on pure black
        draw_filled_rect_mut(&mut img, Rect::at(5, y + 2).of_size(2, 40), Rgb(acc));

        let hdr: String = format!("{} {}", item.source.to_uppercase(), item.time)
            .chars()
            .take(11)
            .collect();
        draw_text_mut(&mut img, Rgb(acc), 11, y, PxScale::from(9.0), font, &hdr);

        let title: String = item.title.chars().take(10).collect();
        draw_text_mut(&mut img, Rgb([242, 245, 250]), 11, y + 13, PxScale::from(11.5), font, &title);

        let body: String = item.body.chars().take(11).collect();
        draw_text_mut(&mut img, Rgb([128, 138, 158]), 11, y + 29, PxScale::from(9.5), font, &body);

        // Subtle 1px hairline separator
        draw_filled_rect_mut(&mut img, Rect::at(10, y + 46).of_size(w - 16, 1), Rgb([18, 21, 30]));
        y += 51;
    }

    // 4. Bottom Micro Telemetry Bars on pure black (CPU / RAM / GPU)
    draw_filled_rect_mut(&mut img, Rect::at(6, 354).of_size(w - 12, 1), Rgb([24, 28, 38]));
    let metrics: [(&str, f32, [u8; 3]); 3] = [
        ("CPU", cpu_pct, [16, 185, 129]),
        ("RAM", ram_pct, [168, 85, 247]),
        ("GPU", gpu_pct.unwrap_or(0.0), [56, 189, 248]),
    ];
    let mut my = 360i32;
    for (lbl, pct, col) in metrics {
        draw_text_mut(&mut img, Rgb([110, 120, 140]), 6, my, PxScale::from(9.0), font, lbl);
        let bar_x = 30i32;
        let bar_w = 34u32;
        let fill_w = ((pct.clamp(0.0, 100.0) / 100.0) * bar_w as f32).round() as u32;
        draw_filled_rect_mut(&mut img, Rect::at(bar_x, my + 4).of_size(bar_w, 3), Rgb([24, 28, 38]));
        if fill_w > 0 {
            draw_filled_rect_mut(&mut img, Rect::at(bar_x, my + 4).of_size(fill_w, 3), Rgb(col));
        }
        let ptxt = format!("{:>2.0}", pct.clamp(0.0, 99.0));
        draw_text_mut(&mut img, Rgb(col), 68, my, PxScale::from(9.0), font, &ptxt);
        my += 15;
    }

    DynamicImage::ImageRgb8(img)
}
