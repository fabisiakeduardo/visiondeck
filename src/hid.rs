use anyhow::{Context, Result, bail};
use image::{DynamicImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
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

pub const VID_PID_MARKER: &str = "0003:00000A00:00001001";
pub const PKT_SIZE: usize = 512;
pub const CRT_PREFIX: &[u8] = b"CRT\x00\x00";

/// Visual slot (0..14 row-major 5x3, 15..17 side screen top->bottom) -> hardware key index (0..17)
pub const VISUAL_TO_HW: [u8; 18] = [
    12, 9, 6, 3, 0,   // row 0 (left -> right)
    13, 10, 7, 4, 1,  // row 1
    14, 11, 8, 5, 2,  // row 2
    15, 16, 17,       // side display (top -> bottom)
];

/// Hardware key index (0..17) -> visual slot (0..17)
pub fn hw_to_visual(hw: u8) -> Option<u8> {
    VISUAL_TO_HW.iter().position(|&h| h == hw).map(|p| p as u8)
}

#[derive(Debug, Clone)]
pub enum DeviceEvent {
    Connected { path: String },
    Disconnected,
    KeyPress { visual_slot: u8, hw_key: u8 },
}

pub fn find_hidraw_path() -> Option<PathBuf> {
    let entries = std::fs::read_dir("/sys/class/hidraw").ok()?;
    for entry in entries.flatten() {
        let uevent_path = entry.path().join("device/uevent");
        if let Ok(content) = std::fs::read_to_string(&uevent_path) {
            if content.contains(VID_PID_MARKER) {
                if let Some(name) = entry.file_name().to_str() {
                    return Some(PathBuf::from(format!("/dev/{}", name)));
                }
            }
        }
    }
    None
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

    /// Starts background hotplug + key reader loop
    pub fn start_background_loop(&self) {
        let dev = self.clone();
        thread::spawn(move || {
            let mut read_file: Option<File> = None;
            let mut buf = [0u8; PKT_SIZE];
            let mut keepalive_counter = 0u32;

            loop {
                if !dev.is_connected() {
                    if let Some(path) = find_hidraw_path() {
                        match dev.open_path(&path) {
                            Ok(()) => {
                                // Open separate non-blocking handle for reading input reports
                                match OpenOptions::new()
                                    .read(true)
                                    .custom_flags(0x800) // O_NONBLOCK
                                    .open(&path)
                                {
                                    Ok(rf) => {
                                        read_file = Some(rf);
                                        info!("Vision 01 conectado em {}", path.display());
                                        let _ = dev.events_tx.send(DeviceEvent::Connected {
                                            path: path.display().to_string(),
                                        });
                                    }
                                    Err(e) => {
                                        warn!("Falha ao abrir reader hidraw: {e}");
                                        dev.mark_disconnected();
                                    }
                                }
                            }
                            Err(e) => {
                                warn!("Falha ao abrir Vision 01 ({}): {e}", path.display());
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(800));
                    continue;
                }

                // Check if device still exists & poll input
                if let Some(rf) = read_file.as_mut() {
                    match rf.read(&mut buf) {
                        Ok(n) if n >= 11 => {
                            if &buf[0..3] == b"ACK" {
                                let key_code = buf[9];
                                if key_code >= 1 && key_code <= 18 {
                                    let hw = key_code - 1;
                                    if let Some(visual_slot) = hw_to_visual(hw) {
                                        let _ = dev.events_tx.send(DeviceEvent::KeyPress {
                                            visual_slot,
                                            hw_key: hw,
                                        });
                                    }
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            // Normal idle poll
                        }
                        Err(e) => {
                            warn!("Vision 01 desconectado (read err): {e}");
                            read_file = None;
                            dev.mark_disconnected();
                            let _ = dev.events_tx.send(DeviceEvent::Disconnected);
                            continue;
                        }
                    }
                }

                keepalive_counter += 1;
                if keepalive_counter >= 250 {
                    // ~5s heartbeat
                    keepalive_counter = 0;
                    if let Err(e) = dev.keepalive() {
                        warn!("Keepalive falhou, marcando desconectado: {e}");
                        read_file = None;
                        dev.mark_disconnected();
                        let _ = dev.events_tx.send(DeviceEvent::Disconnected);
                        continue;
                    }
                }

                thread::sleep(Duration::from_millis(20));
            }
        });
    }

    fn open_path(&self, path: &PathBuf) -> Result<()> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .with_context(|| format!("Abrindo {}", path.display()))?;

        {
            let mut guard = self.inner.lock();
            guard.file = Some(file);
            guard.path = Some(path.display().to_string());
            guard.image_hashes.clear();
        }
        self.connected.store(true, Ordering::Relaxed);

        // Initialize sequence
        self.send_crt(b"DIS")?;
        self.send_crt(b"LIG\x00\x00\x00\x00")?;
        let br = self.brightness.load(Ordering::Relaxed);
        self.set_brightness(br)?;
        Ok(())
    }

    fn mark_disconnected(&self) {
        self.connected.store(false, Ordering::Relaxed);
        let mut guard = self.inner.lock();
        guard.file = None;
        guard.path = None;
        guard.image_hashes.clear();
    }

    fn write_packet_locked(file: &mut File, data: &[u8], pacing_us: u64) -> Result<()> {
        let mut pkt = [0u8; PKT_SIZE];
        let n = data.len().min(PKT_SIZE);
        pkt[..n].copy_from_slice(&data[..n]);
        file.write_all(&pkt)?;
        if pacing_us > 0 {
            thread::sleep(Duration::from_micros(pacing_us));
        }
        Ok(())
    }

    pub fn send_crt(&self, cmd: &[u8]) -> Result<()> {
        let mut guard = self.inner.lock();
        let file = guard.file.as_mut().context("Vision 01 desconectado")?;
        let mut buf = Vec::with_capacity(CRT_PREFIX.len() + cmd.len());
        buf.extend_from_slice(CRT_PREFIX);
        buf.extend_from_slice(cmd);
        Self::write_packet_locked(file, &buf, 2000)
    }

    pub fn set_brightness(&self, percent: u8) -> Result<()> {
        let pct = percent.clamp(0, 100);
        self.brightness.store(pct, Ordering::Relaxed);
        if !self.is_connected() {
            return Ok(());
        }
        self.send_crt(&[b'L', b'I', b'G', 0, 0, pct])
    }

    pub fn wake(&self) -> Result<()> {
        self.send_crt(b"DIS")
    }

    pub fn sleep(&self) -> Result<()> {
        self.send_crt(b"HAN")
    }

    pub fn keepalive(&self) -> Result<()> {
        self.send_crt(b"CONNECT")
    }

    pub fn clear_all(&self) -> Result<()> {
        {
            let mut guard = self.inner.lock();
            guard.image_hashes.clear();
        }
        self.send_crt(&[b'C', b'L', b'E', 0, 0, 0, 0xFF])?;
        self.send_crt(b"STP")
    }

    pub fn clear_slot(&self, visual_slot: u8) -> Result<()> {
        if visual_slot as usize >= VISUAL_TO_HW.len() {
            bail!("Slot inválido: {visual_slot}");
        }
        let hw = VISUAL_TO_HW[visual_slot as usize];
        {
            let mut guard = self.inner.lock();
            guard.image_hashes.remove(&visual_slot);
        }
        self.send_crt(&[b'C', b'L', b'E', 0, 0, 0, hw + 1])?;
        self.send_crt(b"STP")
    }

    pub fn invalidate_cache(&self) {
        self.inner.lock().image_hashes.clear();
    }

    pub fn encode_slot_jpeg(visual_slot: u8, img: &DynamicImage) -> Result<Vec<u8>> {
        let (w, h) = if visual_slot >= 15 { (80, 80) } else { (85, 85) };
        let resized = img
            .resize_exact(w, h, FilterType::Lanczos3)
            .rotate90()
            .fliph()
            .flipv()
            .into_rgb8();

        let mut jpg = Vec::with_capacity(4096);
        let mut enc = JpegEncoder::new_with_quality(&mut jpg, 88);
        enc.encode(resized.as_raw(), w, h, image::ExtendedColorType::Rgb8)?;
        Ok(jpg)
    }

    /// Sends an image to a visual slot (0..17), skipping if unchanged.
    /// Commits with STP after each image to prevent buffer drops on 293s v1 firmware.
    pub fn set_slot_image(&self, visual_slot: u8, img: &DynamicImage) -> Result<bool> {
        if !self.is_connected() {
            return Ok(false);
        }
        if visual_slot as usize >= VISUAL_TO_HW.len() {
            bail!("Slot inválido: {visual_slot}");
        }
        let jpg = Self::encode_slot_jpeg(visual_slot, img)?;
        let hash = fnv1a64(&jpg);

        let mut guard = self.inner.lock();
        if guard.image_hashes.get(&visual_slot) == Some(&hash) {
            return Ok(false);
        }

        let hw = VISUAL_TO_HW[visual_slot as usize];
        let file = guard.file.as_mut().context("Vision 01 desconectado")?;

        let len = jpg.len();
        let header = [
            b'C', b'R', b'T', 0, 0, b'B', b'A', b'T', 0, 0,
            ((len >> 8) & 0xFF) as u8,
            (len & 0xFF) as u8,
            hw + 1,
        ];
        Self::write_packet_locked(file, &header, 2000)?;

        for chunk in jpg.chunks(PKT_SIZE) {
            Self::write_packet_locked(file, chunk, 1800)?;
        }

        // Per-key commit required by Vision 01 v1 firmware
        Self::write_packet_locked(file, b"CRT\x00\x00STP", 12000)?;

        guard.image_hashes.insert(visual_slot, hash);
        Ok(true)
    }

    /// Sets the full 854x480 background/boot wallpaper using CRT\0\0LOG (BGR888 raw, rotated 90°).
    /// This replaces the stock "RISE MODE" background including the side screen!
    pub fn set_fullscreen_background(&self, img: &DynamicImage) -> Result<()> {
        if !self.is_connected() {
            bail!("Vision 01 desconectado");
        }
        let rgb = img
            .resize_exact(854, 480, FilterType::Lanczos3)
            .rotate90()
            .into_rgb8();

        // Convert RGB888 -> BGR888
        let raw_rgb = rgb.as_raw();
        let mut bgr = Vec::with_capacity(raw_rgb.len());
        for px in raw_rgb.chunks_exact(3) {
            bgr.push(px[2]);
            bgr.push(px[1]);
            bgr.push(px[0]);
        }

        let len = bgr.len() as u32;
        let mut guard = self.inner.lock();
        let file = guard.file.as_mut().context("Vision 01 desconectado")?;

        let header = [
            b'C', b'R', b'T', 0, 0, b'L', b'O', b'G',
            ((len >> 24) & 0xFF) as u8,
            ((len >> 16) & 0xFF) as u8,
            ((len >> 8) & 0xFF) as u8,
            (len & 0xFF) as u8,
            0x01,
        ];
        Self::write_packet_locked(file, &header, 5000)?;

        for chunk in bgr.chunks(PKT_SIZE) {
            Self::write_packet_locked(file, chunk, 250)?;
        }

        Self::write_packet_locked(file, b"CRT\x00\x00STP", 50000)?;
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
