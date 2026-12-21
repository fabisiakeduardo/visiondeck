# VisionDeck

High-performance open-source controller in **Rust + React** for the **Rise Mode Vision 01** (`0a00:1001`, Mirabox `293s v1` platform), built by reverse-engineering the USB HID protocol — with an experience inspired by the Elgato Stream Deck and extra native features for Linux.

## Features

- **Native Rust HID Driver (`src/hid.rs`)**
  - Direct communication via `/dev/hidraw*` (USB 2.0 High-Speed, 512-byte reports) with hotplug auto-reconnect, per-key hash cache and an **Input Priority Guard** (`850ms`) for responsive clicks without contention with widget redraws.
  - Full support for the **15 main keys (`85×85` JPEG)**, the **3 side slots (`80×80`)** and the **full-screen `854×480` BGR888 background command (`CRT\0\0LOG`)** that permanently removes the factory "RISE MODE" logo and the white borders behind the keys.
- **Elgato Stream Deck-style Deck Studio (`ui/`)**
  - **Hardware-style device canvas** (matte bezel, status LED, key hover/press/drag feedback), a live **Agents dashboard** with a "Running now" panel, notification feed and the real-time side-screen preview, plus coherent dark/light themes and reduced-motion support.
  - **Full drag-and-drop:** drag native actions, widgets and plugin actions from the right sidebar straight onto the deck tiles; drag keys onto each other to swap places.
  - **Nested folders** with an automatic `← BACK` button, **full pagination** and **profiles** with automatic switching per active window on GNOME Wayland (`/org/gnome/Shell/Extensions/Windows`).
  - **Built-in library of 28 SVG vector icons** + support for custom PNG/JPG/SVG.
- **Elgato Stream Deck SDK compatibility (`src/sd_sdk.rs`)**
  - Official Stream Deck SDK WebSocket server at `ws://127.0.0.1:57112`.
  - **HTML Property Inspector embedded in an `<iframe>`** with automatic bootstrap (`connectElgatoStreamDeckSocket`), reliable `sendToPlugin` / `sendToPropertyInspector` routing and settings persistence in `~/.local/share/visiondeck/plugin_settings.json` (legacy `~/.config` location is migrated automatically).
  - **Per-state `setTitle`/`setImage`/`setState`**, global settings broadcast, `showOk`/`showAlert`, `openUrl`, `switchToProfile` (applied to VisionDeck profiles), `systemDidWakeUp` after suspend/resume, and queued messages with on-demand relaunch for plugins that are down.
  - **Supervised plugin lifecycle**: crash detection and cleanup (no zombie processes), idempotent launch, clean uninstall (SIGTERM → SIGKILL), and `willAppear`/`willDisappear` deduplication across page/folder switches.
  - **Integrated OpenAction / OpenDeck marketplace** (`src/store.rs`) with 200+ open, DRM-free `.streamDeckPlugin` plugins installable in one click, direct catalogue `download_url` support and a Linux-aware release-asset picker.
- **Full Side Screen — Live Agent & Notification Tray**
  - Turns the right screen into a continuous, gap-free strip showing a clock, CPU/RAM, agent cards (**Orca**, **OpenBot**, **T3 Code** — live sessions, threads and activity) and a **RUNNING strip with the programs actually open on your PC** (Spotify, Discord, browsers, editors, Steam, terminals…), detected via `sysinfo` and exposed as `running_apps` in `/api/state`.
  - **Real desktop notification capture**: observes `org.freedesktop.Notifications.Notify` on the session D-Bus (GNOME Shell keeps owning the notification server), deduplicates, maps per-app accent colors and pushes the tray to the device automatically. Toggle with `capture_desktop_notifications` in the config (default on; requires `dbus-monitor`).
  - Manual notifications via HTTP API:
    ```bash
    curl -X POST http://127.0.0.1:57111/api/tray/notify \
      -H 'Content-Type: application/json' \
      -d '{"source":"ORCA","title":"Build OK","body":"Deploy completed","color":"#10B981"}'
    ```
- **LAN Multi-PC Bridge (`src/bridge.rs`)**
  - Control **2 or more PCs simultaneously** from a single Vision 01 by running the same binary in agent mode on the other PC:
    ```bash
    visiondeckd --agent ws://<HOST-IP>:57111/ws/bridge --name "PC-2" --token <TOKEN>
    ```

## Installation (Linux)

```bash
# 1. Install the udev rule for root-free access to 0a00:1001
./install-udev.sh

# 2. Build the web interface
cd ui && npm install && npm run build && cd ..

# 3. Build the Rust daemon
cargo build --release

# 4. Run (or install as a systemd --user service)
./target/release/visiondeckd
```

Open the panel at **`http://127.0.0.1:57111`**.

## Reverse Engineering & Firmware

The complete HID protocol documentation (`CRT\0\0DIS`, `LIG`, `CLE`, `BAT`, `STP`, `LOG`, `HAN`, `CONNECT`), the visual↔hardware mapping and the technical analysis of custom firmware are in [`docs/FIRMWARE.md`](docs/FIRMWARE.md) and [`docs/FINDINGS.md`](docs/FINDINGS.md).
