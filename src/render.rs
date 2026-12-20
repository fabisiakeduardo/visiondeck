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

/// Escapa texto para SVG (evita quebra/inyeção via notificações ou nomes de agentes).
fn svg_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Aceita apenas cores hex válidas (#RGB, #RRGGBB, #RRGGBBAA) para dentro do SVG.
fn svg_color(s: &str, fallback: &str) -> String {
    let t = s.trim();
    let ok = t.starts_with('#')
        && (t.len() == 4 || t.len() == 7 || t.len() == 9)
        && t[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok { t.to_string() } else { fallback.to_string() }
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max && max > 0 {
        out.pop();
        out.push('…');
    }
    out
}

/// Renders a live, customizable, pure-black (#000000) 85x406 Agent & Notification Dock
/// showing ONLY active agents/tasks (processo rodando, notificação recente ou pin manual)
/// with custom shapes/colors, live badge counts, notifications and CPU/RAM footer.
pub fn render_side_tray(
    side_cfg: &crate::config::SideScreenConfig,
    items: &[TrayNotification],
    cpu_pct: f32,
    ram_pct: f32,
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

    let mut parts = String::with_capacity(4096);
    parts.push_str(r##"<svg xmlns="http://www.w3.org/2000/svg" width="85" height="406" viewBox="0 0 85 406"><rect width="85" height="406" fill="#000000"/>"##);

    let mut cur_y = 8i32;

    if side_cfg.show_clock {
        parts.push_str(&format!(
            r##"<text x="42.5" y="{}" text-anchor="middle" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="24" fill="#FFFFFF">{clock}</text>
            <rect x="10" y="{}" width="65" height="2.5" rx="1.25" fill="#1F2430"/>
            <rect x="10" y="{}" width="{sec_w:.1}" height="2.5" rx="1.25" fill="#38BDF8"/>"##,
            cur_y + 21,
            cur_y + 29,
            cur_y + 29
        ));
        cur_y += 44;
    }

    let stats_h = if side_cfg.show_stats { 78 } else { 6 };
    let bottom_limit = h as i32 - stats_h;
    let has_notif = side_cfg.show_notifications && !items.is_empty();
    let notif_reserve = if has_notif { 58 } else { 0 };

    // Only ACTIVE agents/tasks get an avatar!
    let mut active_agents: Vec<(&crate::config::SideAgent, u32)> = Vec::new();
    if side_cfg.show_agents {
        let is_tasks_agent = |a: &crate::config::SideAgent| {
            a.id.eq_ignore_ascii_case("tasks") || a.name.eq_ignore_ascii_case("tasks")
        };
        for ag in &side_cfg.agents {
            let is_tasks = is_tasks_agent(ag);
            let notif_hits = if is_tasks {
                // Tasks genéricas = notificações que não pertencem a nenhum agente específico
                // (ex.: source TASKS ou uma fonte desconhecida). Notificação ORCA não duplica em Tasks.
                items
                    .iter()
                    .filter(|i| {
                        !side_cfg.agents.iter().any(|o| {
                            !is_tasks_agent(o)
                                && (i.source.eq_ignore_ascii_case(&o.id)
                                    || i.source.eq_ignore_ascii_case(&o.name))
                        })
                    })
                    .count() as u32
            } else {
                items
                    .iter()
                    .filter(|i| {
                        i.source.eq_ignore_ascii_case(&ag.id)
                            || i.source.eq_ignore_ascii_case(&ag.name)
                    })
                    .count() as u32
            };
            let live_active = ag.active
                || (ag.id.eq_ignore_ascii_case("orca") && orca_running)
                || (ag.id.eq_ignore_ascii_case("openbot") && openbot_running)
                || notif_hits > 0;
            let total_badge = ag.badge_count.saturating_add(notif_hits);
            if live_active {
                active_agents.push((ag, total_badge));
            }
        }

        let avail = (bottom_limit - cur_y - notif_reserve).max(0);
        let max_agents = (((avail + 7) / 62).clamp(0, 5)) as usize;
        let shown = active_agents.len().min(max_agents);
        for &(ag, count) in active_agents.iter().take(shown) {
            let col = svg_color(&ag.color, "#F59E0B");
            let y0 = cur_y;
            let shape_svg = match ag.shape.as_str() {
                "triangle" => format!(
                    r##"<path d="M42.5 {} C47 {} 68 {} 68 {} C68 {} 59 {} 42.5 {} C26 {} 17 {} 17 {} C17 {} 38 {} 42.5 {} Z" fill="{col}"/>
                    <rect x="33" y="{}" width="5" height="11" rx="2.5" fill="#FFFFFF"/>
                    <rect x="46" y="{}" width="6" height="5" rx="2.5" fill="#FFFFFF"/>"##,
                    y0 + 2, y0 + 2, y0 + 40, y0 + 47, y0 + 54, y0 + 55, y0 + 55,
                    y0 + 55, y0 + 54, y0 + 47, y0 + 40, y0 + 2, y0 + 2,
                    y0 + 30, y0 + 34
                ),
                "circle" => format!(
                    r##"<circle cx="42.5" cy="{}" r="26" fill="{col}"/>
                    <circle cx="34" cy="{}" r="3.2" fill="#FFFFFF"/>
                    <circle cx="51" cy="{}" r="3.2" fill="#FFFFFF"/>"##,
                    y0 + 28, y0 + 26, y0 + 26
                ),
                _ => format!(
                    r##"<rect x="15" y="{y0}" width="55" height="55" rx="16" fill="{col}"/>
                    <line x1="28" y1="{}" x2="37" y2="{}" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round"/>
                    <line x1="57" y1="{}" x2="48" y2="{}" stroke="#FFFFFF" stroke-width="3.4" stroke-linecap="round"/>"##,
                    y0 + 22, y0 + 26, y0 + 22, y0 + 26
                ),
            };
            parts.push_str(&shape_svg);

            if count > 0 {
                let txt = if count > 99 { "99+".to_string() } else { count.to_string() };
                let bw = if txt.len() >= 3 { 36 } else if txt.len() == 2 { 30 } else { 22 };
                let bx = 76 - bw;
                let by = y0 + 36;
                parts.push_str(&format!(
                    r##"<rect x="{bx}" y="{by}" width="{bw}" height="21" rx="10.5" fill="#6D28D9" stroke="#000000" stroke-width="2.5"/>
                    <text x="{}" y="{}" text-anchor="middle" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="13" fill="#FFFFFF">{txt}</text>"##,
                    bx + bw / 2,
                    by + 15
                ));
            } else {
                parts.push_str(&format!(
                    r##"<circle cx="67" cy="{}" r="6" fill="#10B981" stroke="#000000" stroke-width="2.5"/>"##,
                    y0 + 46
                ));
            }

            cur_y += 62;
        }

        if active_agents.is_empty() {
            parts.push_str(&format!(
                r##"<text x="42.5" y="{}" text-anchor="middle" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="700" font-size="11" fill="#475569">OCIOSO</text>"##,
                cur_y + 16
            ));
            cur_y += 28;
        } else if active_agents.len() > shown {
            parts.push_str(&format!(
                r##"<text x="42.5" y="{}" text-anchor="middle" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="10" fill="#64748B">+{} ativos</text>"##,
                cur_y - 2,
                active_agents.len() - shown
            ));
        }
    }

    // Latest live notification card (readable source + title + body + total count)
    if has_notif {
        if let Some(latest) = items.first() {
            let ny = (cur_y + 2).min(bottom_limit - 50).max(0);
            let acc = svg_color(&latest.color, "#06B6D4");
            let more = items.len();
            let src = svg_escape(&truncate_chars(&latest.source.to_uppercase(), if more > 1 { 6 } else { 9 }));
            let title = svg_escape(&truncate_chars(&latest.title, 11));
            let body = svg_escape(&truncate_chars(&latest.body, 12));
            parts.push_str(&format!(
                r##"<rect x="4" y="{ny}" width="77" height="48" rx="10" fill="#141722" stroke="{acc}" stroke-width="1.5"/>
                <text x="11" y="{}" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="9.5" fill="{acc}">{src}</text>
                <text x="11" y="{}" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="700" font-size="12" fill="#FFFFFF">{title}</text>
                <text x="11" y="{}" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="500" font-size="9.5" fill="#94A3B8">{body}</text>"##,
                ny + 13,
                ny + 27,
                ny + 40
            ));
            if more > 1 {
                parts.push_str(&format!(
                    r##"<rect x="61" y="{}" width="17" height="14" rx="7" fill="{acc}"/>
                    <text x="69.5" y="{}" text-anchor="middle" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="9" fill="#000000">{}</text>"##,
                    ny + 3,
                    ny + 13,
                    more.min(99)
                ));
            }
        }
    }

    // Big readable CPU & RAM footer
    if side_cfg.show_stats {
        let cpu_i = cpu_pct.round().clamp(0.0, 99.0) as u32;
        let ram_i = ram_pct.round().clamp(0.0, 99.0) as u32;
        parts.push_str(&format!(
            r##"<line x1="12" y1="334" x2="73" y2="334" stroke="#222632" stroke-width="1.5"/>
            <circle cx="11" cy="354" r="4" fill="#10B981"/>
            <text x="19" y="359" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="15" fill="#F8FAFC">{cpu_i}%</text>
            <text x="78" y="358" text-anchor="end" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="700" font-size="9" fill="#737B8C">CPU</text>
            <circle cx="11" cy="384" r="4" fill="#A855F7"/>
            <text x="19" y="389" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="800" font-size="15" fill="#F8FAFC">{ram_i}%</text>
            <text x="78" y="388" text-anchor="end" font-family="Noto Sans, DejaVu Sans, sans-serif" font-weight="700" font-size="9" fill="#737B8C">RAM</text>"##
        ));
    }

    parts.push_str("</svg>");

    if let Some(rendered) = render_svg(parts.as_bytes(), w, h) {
        let rgba = rendered.into_rgba8();
        blend_rgba_at(&mut img, &rgba, 0, 0);
    }

    DynamicImage::ImageRgb8(img)
}
