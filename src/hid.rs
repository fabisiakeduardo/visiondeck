use anyhow::{Context, Result, bail};
use image::{DynamicImage, imageops::FilterType};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread;
use std::time::Duration;
use tokio::sync::broadcast;
use tracing::{info, warn};

/// Open Stream Deck custom firmware (OSD1 v1 on ARX2902 / HSV293S)
pub const OSD_VID_PID_MARKER: &str = "0003:00001209:00000001";

/// Native panel geometry (480x854): native_x = v, native_y = 853 - u
pub const PANEL_W: u16 = 480;
pub const PANEL_H: u16 = 854;

/// Output Report ID 2: 1 byte Report ID + 2 bytes len LE (bit 15 = SYNC) + up to 1021 bytes payload
const OUT_REPORT_ID: u8 = 2;
const OUT_REPORT_SIZE: usize = 1024;
const OUT_MAX_PAYLOAD: usize = 1021;
const SYNC_FLAG: u16 = 0x8000;

/// OSD1 v1 Opcodes
const OP_CANVAS: u8 = 0x01;
const OP_BLIT: u8 = 0x02;
const OP_FILL: u8 = 0x03;
const OP_BRIGHT: u8 = 0x08;
const OP_BOOT: u8 = 0x0A;
const OP_VSYNC: u8 = 0x0C;
const OP_TRANSITION: u8 = 0x0E;

/// Safe offscreen SDRAM canvas for 60 FPS hardware VSYNC transitions
const OFFSCREEN_CANVAS: u32 = 0x0080_0000;

/// Exact physical side screen window (u=759, v=35, w=85, h=406 -> native x=35, y=10, w=406, h=85)
pub const SIDE_PHYS_W: u32 = 85;
pub const SIDE_PHYS_H: u32 = 406;
const SIDE_NATIVE_X: u16 = 35;
const SIDE_NATIVE_Y: u16 = 10;
const SIDE_NATIVE_W: u16 = 406;
const SIDE_NATIVE_H: u16 = 85;

/// Special cache keys inside image_hashes
const CACHE_KEY_SIDE_FULL: u8 = 200;

#[derive(Debug, Clone)]
pub enum DeviceEvent {
    Connected { path: String },
    Disconnected,
    KeyDown { visual_slot: u8 },
    KeyUp { visual_slot: u8 },
}

pub fn find_hidraw_path() -> Option<PathBuf> {
    let entries = std::fs::read_dir("/sys/class/hidraw").ok()?;
    for entry in entries.flatten() {
        let uevent_path = entry.path().join("device/uevent");
        if let Ok(content) = std::fs::read_to_string(&uevent_path) {
            if content.contains(OSD_VID_PID_MARKER) {
                if let Some(name) = entry.file_name().to_str() {
                    return Some(PathBuf::from(format!("/dev/{}", name)));
                }
            }
        }
    }
    None
}

/// Returns (native_x, native_y, phys_w, phys_h) for slots 0..17 from layout.json
fn slot_geometry(visual_slot: u8) -> Result<(u16, u16, u32, u32)> {
    match visual_slot {
        0..=14 => {
            let row = (visual_slot / 5) as u16;
            let col = (visual_slot % 5) as u16;
            let native_x = 38 + row * 149;
            let native_y = 730 - col * 148;
            Ok((native_x, native_y, 103, 103))
        }
        15 => Ok((35, 10, 85, 105)),
        16 => Ok((187, 12, 83, 105)),
        17 => Ok((336, 12, 83, 105)),
        _ => bail!("Invalid slot: {visual_slot}"),
    }
}

/// Transforms a physical (phys_w x phys_h) image into native panel RGB565 LE bytes
/// using native_x = v, native_y = 853 - u (90° CCW = rotate270).
fn encode_rgb565_native(img: &DynamicImage, phys_w: u32, phys_h: u32) -> Vec<u8> {
    let rotated = img
        .resize_exact(phys_w, phys_h, FilterType::Lanczos3)
        .rotate270()
        .into_rgb8();

    let raw = rotated.as_raw();
    let mut out = Vec::with_capacity((phys_w * phys_h * 2) as usize);
    for px in raw.chunks_exact(3) {
        let r5 = (px[0] as u16) >> 3;
        let g6 = (px[1] as u16) >> 2;
        let b5 = (px[2] as u16) >> 3;
        let rgb565: u16 = (r5 << 11) | (g6 << 5) | b5;
        out.extend_from_slice(&rgb565.to_le_bytes());
    }
    out
}

struct HidInner {
    file: Option<File>,
    path: Option<String>,
    image_hashes: HashMap<u8, u64>,
}

#[derive(Clone)]
pub struct VisionDevice {
    inner: Arc<Mutex<HidInner>>,
    connected: Arc<AtomicBool>,
    brightness: Arc<AtomicU8>,
    events_tx: broadcast::Sender<DeviceEvent>,
}

impl VisionDevice {
    pub fn new() -> Self {
        let (events_tx, _) = broadcast::channel(128);
        Self {
            inner: Arc::new(Mutex::new(HidInner {
                file: None,
                path: None,
                image_hashes: HashMap::new(),
            })),
            connected: Arc::new(AtomicBool::new(false)),
            brightness: Arc::new(AtomicU8::new(100)),
            events_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DeviceEvent> {
        self.events_tx.subscribe()
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn brightness_value(&self) -> u8 {
        self.brightness.load(Ordering::Relaxed)
    }

    pub fn device_path(&self) -> Option<String> {
        self.inner.lock().path.clone()
    }

    /// Background hotplug + Input Report ID 1 (19 bytes) key bitmask reader
    pub fn start_background_loop(&self) {
        let dev = self.clone();
        thread::spawn(move || {
            let mut read_file: Option<File> = None;
            let mut buf = [0u8; 64];
            let mut prev_mask: u16 = 0;

            loop {
                if !dev.is_connected() {
                    if let Some(path) = find_hidraw_path() {
                        match dev.open_path(&path) {
                            Ok(()) => {
                                match OpenOptions::new()
                                    .read(true)
                                    .custom_flags(0x800) // O_NONBLOCK
                                    .open(&path)
                                {
                                    Ok(rf) => {
                                        read_file = Some(rf);
                                        prev_mask = 0;
                                        info!("Vision 01 (OSD1 v1) connected at {}", path.display());
                                        let _ = dev.events_tx.send(DeviceEvent::Connected {
                                            path: path.display().to_string(),
                                        });
                                    }
                                    Err(e) => {
                                        warn!("Failed to open hidraw reader: {e}");
                                        dev.mark_disconnected();
                                    }
                                }
                            }
                            Err(e) => {
                                warn!("Failed to open Vision 01 ({}): {e}", path.display());
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(600));
                    continue;
                }

                // Drain all queued Input Report ID 1 events with zero contention
                if let Some(rf) = read_file.as_mut() {
                    loop {
                        match rf.read(&mut buf) {
                            Ok(n) if n >= 9 && buf[0] == 1 => {
                                let mask = u16::from_le_bytes([buf[1], buf[2]]) & 0x7FFF;
                                let changed = prev_mask ^ mask;
                                if changed != 0 {
                                    for bit in 0..15u8 {
                                        let flag = 1u16 << bit;
                                        if (changed & flag) != 0 {
                                            if (mask & flag) != 0 {
                                                let _ = dev.events_tx.send(DeviceEvent::KeyDown {
                                                    visual_slot: bit,
                                                });
                                            } else {
                                                let _ = dev.events_tx.send(DeviceEvent::KeyUp {
                                                    visual_slot: bit,
                                                });
                                            }
                                        }
                                    }
                                    prev_mask = mask;
                                }
                            }
                            Ok(_) => break,
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(e) => {
                                warn!("Vision 01 (OSD1) disconnected (read err): {e}");
                                read_file = None;
                                prev_mask = 0;
                                dev.mark_disconnected();
                                let _ = dev.events_tx.send(DeviceEvent::Disconnected);
                                break;
                            }
                        }
                    }
                }

                thread::sleep(Duration::from_millis(2));
            }
        });
    }

    fn open_path(&self, path: &PathBuf) -> Result<()> {
        let file = OpenOptions::new()
            .write(true)
            .open(path)
            .with_context(|| format!("Opening {}", path.display()))?;

        {
            let mut guard = self.inner.lock();
            guard.file = Some(file);
            guard.path = Some(path.display().to_string());
            guard.image_hashes.clear();
        }
        self.connected.store(true, Ordering::Relaxed);

        // Select canvas 0, clear entire 480x854 panel to pure black, and set brightness
        let br = self.brightness.load(Ordering::Relaxed).clamp(0, 100);
        let mut cmd = Vec::with_capacity(20);
        cmd.push(OP_CANVAS);
        cmd.extend_from_slice(&0u32.to_le_bytes());
        cmd.push(OP_FILL);
        cmd.extend_from_slice(&0u16.to_le_bytes());
        cmd.extend_from_slice(&0u16.to_le_bytes());
        cmd.extend_from_slice(&PANEL_W.to_le_bytes());
        cmd.extend_from_slice(&PANEL_H.to_le_bytes());
        cmd.extend_from_slice(&0u16.to_le_bytes()); // #000000
        cmd.push(OP_BRIGHT);
        cmd.push(br);

        let mut guard = self.inner.lock();
        if let Some(f) = guard.file.as_mut() {
            Self::send_stream_locked(f, &cmd)?;
        }
        Ok(())
    }

    fn mark_disconnected(&self) {
        self.connected.store(false, Ordering::Relaxed);
        let mut guard = self.inner.lock();
        guard.file = None;
        guard.path = None;
        guard.image_hashes.clear();
    }

    /// Streams an arbitrary OSD1 command payload across 1024-byte Output Report ID 2 packets,
    /// setting SYNC (bit 15) on the first report so parser state is always clean.
    fn send_stream_locked(file: &mut File, stream: &[u8]) -> Result<()> {
        let mut pkt = [0u8; OUT_REPORT_SIZE];
        let mut first = true;
        for chunk in stream.chunks(OUT_MAX_PAYLOAD) {
            pkt.fill(0);
            pkt[0] = OUT_REPORT_ID;
            let len_field = (chunk.len() as u16) | if first { SYNC_FLAG } else { 0 };
            let lf = len_field.to_le_bytes();
            pkt[1] = lf[0];
            pkt[2] = lf[1];
            pkt[3..3 + chunk.len()].copy_from_slice(chunk);
            file.write_all(&pkt)?;
            first = false;
        }
        Ok(())
    }

    pub fn set_brightness(&self, percent: u8) -> Result<()> {
        let pct = percent.clamp(0, 100);
        self.brightness.store(pct, Ordering::Relaxed);
        if !self.is_connected() {
            return Ok(());
        }
        let mut guard = self.inner.lock();
        if let Some(f) = guard.file.as_mut() {
            Self::send_stream_locked(f, &[OP_BRIGHT, pct])?;
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn wake(&self) -> Result<()> {
        let br = self.brightness.load(Ordering::Relaxed);
        self.set_brightness(br.max(10))
    }

    #[allow(dead_code)]
    pub fn sleep(&self) -> Result<()> {
        if !self.is_connected() {
            return Ok(());
        }
        let mut guard = self.inner.lock();
        if let Some(f) = guard.file.as_mut() {
            Self::send_stream_locked(f, &[OP_BRIGHT, 0])?;
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn keepalive(&self) -> Result<()> {
        // OSD1 firmware needs no keepalive packet
        Ok(())
    }

    #[allow(dead_code)]
    pub fn clear_all(&self) -> Result<()> {
        if !self.is_connected() {
            return Ok(());
        }
        let mut guard = self.inner.lock();
        guard.image_hashes.clear();
        if let Some(f) = guard.file.as_mut() {
            let mut cmd = Vec::with_capacity(12);
            cmd.push(OP_VSYNC);
            cmd.push(OP_FILL);
            cmd.extend_from_slice(&0u16.to_le_bytes());
            cmd.extend_from_slice(&0u16.to_le_bytes());
            cmd.extend_from_slice(&PANEL_W.to_le_bytes());
            cmd.extend_from_slice(&PANEL_H.to_le_bytes());
            cmd.extend_from_slice(&0u16.to_le_bytes());
            Self::send_stream_locked(f, &cmd)?;
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn clear_slot(&self, visual_slot: u8) -> Result<()> {
        if !self.is_connected() {
            return Ok(());
        }
        let (nx, ny, pw, ph) = slot_geometry(visual_slot)?;
        let mut guard = self.inner.lock();
        guard.image_hashes.remove(&visual_slot);
        if let Some(f) = guard.file.as_mut() {
            let mut cmd = Vec::with_capacity(11);
            cmd.push(OP_FILL);
            cmd.extend_from_slice(&nx.to_le_bytes());
            cmd.extend_from_slice(&ny.to_le_bytes());
            cmd.extend_from_slice(&(ph as u16).to_le_bytes()); // native w = phys h
            cmd.extend_from_slice(&(pw as u16).to_le_bytes()); // native h = phys w
            cmd.extend_from_slice(&0u16.to_le_bytes());
            Self::send_stream_locked(f, &cmd)?;
        }
        Ok(())
    }

    /// Reboots the Vision 01 into the protected EEEF:2929 bootloader for firmware updates.
    pub fn enter_bootloader(&self) -> Result<()> {
        if !self.is_connected() {
            bail!("Vision 01 disconnected");
        }
        let mut guard = self.inner.lock();
        if let Some(f) = guard.file.as_mut() {
            let mut cmd = Vec::with_capacity(9);
            cmd.push(OP_BOOT);
            cmd.extend_from_slice(b"OSDBOOT!");
            Self::send_stream_locked(f, &cmd)?;
        }
        Ok(())
    }

    /// Hardware 60 FPS VSYNC wave transition (OP_TRANSITION 0x0E) radiating from origin_slot!
    /// Draws the entire new page into offscreen SDRAM canvas 0x800000 and runs the BTE ripple on the SoC.
    pub fn transition_to_page(
        &self,
        slots: &[(u8, DynamicImage)],
        side: Option<&DynamicImage>,
        origin_slot: Option<u8>,
        wave_effect: bool,
        duration_ms: u16,
    ) -> Result<()> {
        if !self.is_connected() {
            return Ok(());
        }

        // Pre-encode all RGB565 buffers outside the HID lock
        let mut encoded_slots: Vec<(u8, u16, u16, u16, u16, Vec<u8>, u64)> =
            Vec::with_capacity(slots.len());
        for (slot, img) in slots {
            if let Ok((nx, ny, pw, ph)) = slot_geometry(*slot) {
                let rgb = encode_rgb565_native(img, pw, ph);
                let hash = fnv1a64(&rgb);
                encoded_slots.push((*slot, nx, ny, ph as u16, pw as u16, rgb, hash));
            }
        }
        let encoded_side = side.map(|img| {
            let rgb = encode_rgb565_native(img, SIDE_PHYS_W, SIDE_PHYS_H);
            let hash = fnv1a64(&rgb);
            (rgb, hash)
        });

        let (ox, oy) = origin_slot
            .and_then(|s| slot_geometry(s).ok())
            .map(|(nx, ny, pw, ph)| (nx + (ph as u16) / 2, ny + (pw as u16) / 2))
            .unwrap_or((PANEL_W / 2, PANEL_H / 2));

        let mut cmd = Vec::with_capacity(380_000);
        // 1. Switch to offscreen SDRAM canvas and clear to #000000
        cmd.push(OP_CANVAS);
        cmd.extend_from_slice(&OFFSCREEN_CANVAS.to_le_bytes());
        cmd.push(OP_FILL);
        cmd.extend_from_slice(&0u16.to_le_bytes());
        cmd.extend_from_slice(&0u16.to_le_bytes());
        cmd.extend_from_slice(&PANEL_W.to_le_bytes());
        cmd.extend_from_slice(&PANEL_H.to_le_bytes());
        cmd.extend_from_slice(&0u16.to_le_bytes());

        // 2. Blit every slot into offscreen canvas
        for (_, nx, ny, nw, nh, rgb, _) in &encoded_slots {
            cmd.push(OP_BLIT);
            cmd.extend_from_slice(&nx.to_le_bytes());
            cmd.extend_from_slice(&ny.to_le_bytes());
            cmd.extend_from_slice(&nw.to_le_bytes());
            cmd.extend_from_slice(&nh.to_le_bytes());
            cmd.extend_from_slice(rgb);
        }
        if let Some((side_rgb, _)) = &encoded_side {
            cmd.push(OP_BLIT);
            cmd.extend_from_slice(&SIDE_NATIVE_X.to_le_bytes());
            cmd.extend_from_slice(&SIDE_NATIVE_Y.to_le_bytes());
            cmd.extend_from_slice(&SIDE_NATIVE_W.to_le_bytes());
            cmd.extend_from_slice(&SIDE_NATIVE_H.to_le_bytes());
            cmd.extend_from_slice(side_rgb);
        }

        // 3. Switch back to canvas 0 and fire hardware 60 FPS BTE TRANSITION!
        cmd.push(OP_CANVAS);
        cmd.extend_from_slice(&0u32.to_le_bytes());
        cmd.push(OP_TRANSITION);
        cmd.extend_from_slice(&OFFSCREEN_CANVAS.to_le_bytes());
        cmd.push(if wave_effect { 1 } else { 0 });
        cmd.extend_from_slice(&duration_ms.clamp(80, 900).to_le_bytes());
        cmd.extend_from_slice(&ox.to_le_bytes());
        cmd.extend_from_slice(&oy.to_le_bytes());

        // 4. Touch up full 85x406 side screen so gap strips between side1/side2/side3 stay seamless
        if let Some((side_rgb, _)) = &encoded_side {
            cmd.push(OP_BLIT);
            cmd.extend_from_slice(&SIDE_NATIVE_X.to_le_bytes());
            cmd.extend_from_slice(&SIDE_NATIVE_Y.to_le_bytes());
            cmd.extend_from_slice(&SIDE_NATIVE_W.to_le_bytes());
            cmd.extend_from_slice(&SIDE_NATIVE_H.to_le_bytes());
            cmd.extend_from_slice(side_rgb);
        }

        let mut guard = self.inner.lock();
        let file = guard.file.as_mut().context("Vision 01 disconnected")?;
        Self::send_stream_locked(file, &cmd)?;

        for (slot, _, _, _, _, _, hash) in encoded_slots {
            guard.image_hashes.insert(slot, hash);
        }
        if let Some((_, hash)) = encoded_side {
            guard.image_hashes.insert(CACHE_KEY_SIDE_FULL, hash);
        }
        Ok(())
    }

    pub fn invalidate_cache(&self) {
        self.inner.lock().image_hashes.clear();
    }

    /// Blits a full-bleed 103x103 key (slots 0..14) or individual side widget (slots 15..17)
    /// directly to SDRAM via SPI+DMA (~5.5ms per key!).
    pub fn queue_slot_image(&self, visual_slot: u8, img: &DynamicImage) -> Result<Option<usize>> {
        if !self.is_connected() {
            return Ok(None);
        }
        let (nx, ny, pw, ph) = slot_geometry(visual_slot)?;
        let rgb565 = encode_rgb565_native(img, pw, ph);
        let hash = fnv1a64(&rgb565);

        let mut guard = self.inner.lock();
        if guard.image_hashes.get(&visual_slot) == Some(&hash) {
            return Ok(None);
        }
        let file = guard.file.as_mut().context("Vision 01 disconnected")?;

        let nw = ph as u16; // native width = physical height
        let nh = pw as u16; // native height = physical width

        let mut cmd = Vec::with_capacity(9 + rgb565.len());
        cmd.push(OP_BLIT);
        cmd.extend_from_slice(&nx.to_le_bytes());
        cmd.extend_from_slice(&ny.to_le_bytes());
        cmd.extend_from_slice(&nw.to_le_bytes());
        cmd.extend_from_slice(&nh.to_le_bytes());
        cmd.extend_from_slice(&rgb565);

        Self::send_stream_locked(file, &cmd)?;
        tracing::debug!(target: "blit", "key slot={visual_slot} bytes={}", rgb565.len());
        guard.image_hashes.insert(visual_slot, hash);
        Ok(Some(rgb565.len()))
    }

    /// Blits the seamless 85x406 right-hand side display directly to SDRAM (~18ms, zero flash wear!).
    pub fn set_side_screen_image(&self, img: &DynamicImage) -> Result<Option<usize>> {
        if !self.is_connected() {
            return Ok(None);
        }
        let rgb565 = encode_rgb565_native(img, SIDE_PHYS_W, SIDE_PHYS_H);
        let hash = fnv1a64(&rgb565);

        let mut guard = self.inner.lock();
        if guard.image_hashes.get(&CACHE_KEY_SIDE_FULL) == Some(&hash) {
            return Ok(None);
        }
        let file = guard.file.as_mut().context("Vision 01 disconnected")?;

        let mut cmd = Vec::with_capacity(9 + rgb565.len());
        cmd.push(OP_BLIT);
        cmd.extend_from_slice(&SIDE_NATIVE_X.to_le_bytes());
        cmd.extend_from_slice(&SIDE_NATIVE_Y.to_le_bytes());
        cmd.extend_from_slice(&SIDE_NATIVE_W.to_le_bytes());
        cmd.extend_from_slice(&SIDE_NATIVE_H.to_le_bytes());
        cmd.extend_from_slice(&rgb565);

        Self::send_stream_locked(file, &cmd)?;
        tracing::debug!(target: "blit", "side bytes={}", rgb565.len());
        guard.image_hashes.insert(CACHE_KEY_SIDE_FULL, hash);
        Ok(Some(rgb565.len()))
    }

    #[allow(dead_code)]
    pub fn commit(&self) -> Result<()> {
        Ok(())
    }

    /// Benchmarks USB HID + SPI DMA channel speed to offscreen SDRAM canvas 0x800000 (non-destructive!)
    pub fn benchmark_channel(&self) -> Result<(f64, f64)> {
        if !self.is_connected() {
            bail!("Vision 01 disconnected");
        }
        // Send 10 full 103x103 key blits (212,180 bytes) to offscreen canvas 0x800000
        let payload = vec![0x5Au8; 103 * 103 * 2];
        let mut cmd = Vec::with_capacity(14 + payload.len());
        cmd.push(OP_CANVAS);
        cmd.extend_from_slice(&OFFSCREEN_CANVAS.to_le_bytes());
        cmd.push(OP_BLIT);
        cmd.extend_from_slice(&38u16.to_le_bytes());
        cmd.extend_from_slice(&730u16.to_le_bytes());
        cmd.extend_from_slice(&103u16.to_le_bytes());
        cmd.extend_from_slice(&103u16.to_le_bytes());
        cmd.extend_from_slice(&payload);
        cmd.push(OP_CANVAS);
        cmd.extend_from_slice(&0u32.to_le_bytes());

        let mut guard = self.inner.lock();
        let file = guard.file.as_mut().context("Vision 01 disconnected")?;
        let start = std::time::Instant::now();
        let iters = 12usize;
        for _ in 0..iters {
            Self::send_stream_locked(file, &cmd)?;
        }
        let elapsed = start.elapsed().as_secs_f64().max(0.001);
        let total_bytes = (payload.len() * iters) as f64;
        let mb_per_sec = (total_bytes / (1024.0 * 1024.0)) / elapsed;
        let key_fps = (iters as f64) / elapsed;
        Ok((mb_per_sec, key_fps))
    }

    /// Blits a full 854x480 physical image to canvas 0 in SDRAM (zero flash wear!).
    pub fn set_fullscreen_background(&self, img: &DynamicImage) -> Result<()> {
        if !self.is_connected() {
            bail!("Vision 01 disconnected");
        }
        let rgb565 = encode_rgb565_native(img, 854, 480);
        let mut guard = self.inner.lock();
        let file = guard.file.as_mut().context("Vision 01 disconnected")?;

        let mut cmd = Vec::with_capacity(10 + rgb565.len());
        cmd.push(OP_VSYNC);
        cmd.push(OP_BLIT);
        cmd.extend_from_slice(&0u16.to_le_bytes());
        cmd.extend_from_slice(&0u16.to_le_bytes());
        cmd.extend_from_slice(&PANEL_W.to_le_bytes());
        cmd.extend_from_slice(&PANEL_H.to_le_bytes());
        cmd.extend_from_slice(&rgb565);

        Self::send_stream_locked(file, &cmd)?;
        guard.image_hashes.clear();
        Ok(())
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
