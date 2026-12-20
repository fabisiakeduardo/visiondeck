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

/// Renders a crisp, iconic, pure-black (#000000) 85x406 Orca/OpenBot Agent Dock matching
/// the exact physical side screen window (u=759, v=35, w=85, h=406).
/// Uses anti-aliased vector SVG bot avatars + big bold notification badges (zero tiny unreadable text!).
pub fn render_side_tray(
    items: &[TrayNotification],
    cpu_pct: f32,
    ram_pct: f32,
    _gpu_pct: Option<f32>,
    orca_running: bool,
    openbot_running: bool,
) -> DynamicImage {
    let w = crate::hid::SIDE_PHYS_W;
    let h = crate::hid::SIDE_PHYS_H;
    let mut img: RgbImage = ImageBuffer::from_pixel(w, h, Rgb([0, 0, 0]));

    let now = chrono::Local::now();
    let clock = now.format("%H:%M").to_string();
    let sec = now.format("%S").to_string().parse::<f32>().unwrap_or(0.0);
    let sec_w = ((sec / 59.0) * 65.0).round().max(3.0);

    // Count unread/recent items per agent bucket
    let orca_count = items
        .iter()
        .filter(|i| i.source.to_uppercase().contains("ORCA"))
        .count();
    let openbot_count = items
        .iter()
        .filter(|i| i.source.to_uppercase().contains("OPENBOT") || i.source.to_uppercase().contains("BOT"))
        .count();
    let other_count = items.len().saturating_sub(orca_count + openbot_count);

    let badge_svg = |cy: i32, count: usize, active: bool| -> String {
        if count > 0 {
            let txt = if count > 99 { "99+".to_string() } else { count.to_string() };
            let bw = if txt.len() >= 3 { 36 } else if txt.len() == 2 { 30 } else { 22 };
            let bx = 76 - bw;
            let by = cy + 12;
            format!(
                r##"<rect x="{bx}" y="{by}" width="{bw}" height="21" rx="10.5" fill="#6D28D9" stroke="#000000" stroke-width="2.5"/>
                <text x="{tx}" y="{ty}" text-anchor="middle" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="13" fill="#FFFFFF">{txt}</text>"##,
                tx = bx + bw / 2,
                ty = by + 15
            )
        } else if active {
            format!(
                r##"<circle cx="67" cy="{}" r="6.5" fill="#10B981" stroke="#000000" stroke-width="2.5"/>"##,
                cy + 20
            )
        } else {
            String::new()
        }
    };

    let b1 = badge_svg(82, orca_count, orca_running);
    let b2 = badge_svg(164, openbot_count, openbot_running);
    let b3 = badge_svg(246, other_count, true);

    let cpu_i = cpu_pct.round().clamp(0.0, 99.0) as u32;
    let ram_i = ram_pct.round().clamp(0.0, 99.0) as u32;

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="85" height="406" viewBox="0 0 85 406">
  <rect width="85" height="406" fill="#000000"/>

  <!-- Big crisp clock -->
  <text x="42.5" y="29" text-anchor="middle" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="24" fill="#FFFFFF">{clock}</text>
  <rect x="10" y="37" width="65" height="2.5" rx="1.25" fill="#1F2430"/>
  <rect x="10" y="37" width="{sec_w}" height="2.5" rx="1.25" fill="#38BDF8"/>

  <!-- Agent 1: Orange Rounded-Square Bot (Orca) -->
  <g>
    <rect x="14" y="54" width="56" height="56" rx="17" fill="#F59E0B"/>
    <rect x="16" y="56" width="52" height="52" rx="15" fill="none" stroke="#FCD34D" stroke-opacity="0.35" stroke-width="2"/>
    <line x1="27" y1="77" x2="36" y2="81" stroke="#FFFFFF" stroke-width="3.6" stroke-linecap="round"/>
    <line x1="57" y1="77" x2="48" y2="81" stroke="#FFFFFF" stroke-width="3.6" stroke-linecap="round"/>
    {b1}
  </g>

  <!-- Agent 2: Coral-Red Soft-Triangle Bot (OpenBot) -->
  <g>
    <path d="M42.5 135 C47 135 69 175 69 183 C69 191 60 193 42.5 193 C25 193 16 191 16 183 C16 175 38 135 42.5 135 Z" fill="#EF4444"/>
    <rect x="33" y="166" width="5.5" height="12" rx="2.75" fill="#FFFFFF"/>
    <rect x="46" y="170" width="6.5" height="5" rx="2.5" fill="#FFFFFF"/>
    {b2}
  </g>

  <!-- Agent 3: Mint-Teal Rounded-Square Bot (System / Feed) -->
  <g>
    <rect x="14" y="218" width="56" height="56" rx="16" fill="#2DD4BF"/>
    <rect x="16" y="220" width="52" height="52" rx="14" fill="none" stroke="#99F6E4" stroke-opacity="0.35" stroke-width="2"/>
    <rect x="28" y="238" width="5.5" height="13" rx="2.75" fill="#FFFFFF"/>
    <rect x="44" y="241" width="5.5" height="10" rx="2.75" transform="rotate(-14 46 246)" fill="#FFFFFF"/>
    {b3}
  </g>

  <!-- Subtle divider -->
  <line x1="14" y1="304" x2="71" y2="304" stroke="#222632" stroke-width="1.5"/>

  <!-- Big, super-readable CPU & RAM stats -->
  <circle cx="15" cy="332" r="4.5" fill="#10B981"/>
  <text x="25" y="338" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="16" fill="#F8FAFC">{cpu_i}%</text>
  <text x="72" y="337" text-anchor="end" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="700" font-size="11" fill="#737B8C">CPU</text>

  <circle cx="15" cy="368" r="4.5" fill="#A855F7"/>
  <text x="25" y="374" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="16" fill="#F8FAFC">{ram_i}%</text>
  <text x="72" y="373" text-anchor="end" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="700" font-size="11" fill="#737B8C">RAM</text>
</svg>"##
    );

    if let Some(rendered) = render_svg(svg.as_bytes(), w, h) {
        let rgba = rendered.into_rgba8();
        blend_rgba_at(&mut img, &rgba, 0, 0);
    }

    DynamicImage::ImageRgb8(img)
}
