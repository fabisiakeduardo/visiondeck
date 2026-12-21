# Reverse Engineering: Rise Mode Vision 01 (`0a00:1001`)

## Hardware Identification
- **USB VID:PID:** `0a00:1001` (`355` / `35549`, fixed serial `355499441494`, USB 2.0 High-Speed 480 Mbps)
- **Platform:** **Mirabox / HotSpotek 293s family (protocol v1)**
- **Physical display:** Single **854×480** LCD panel behind the 15 physical keys + right side window.
- **HID Interface:** Usage Page `0xFFA0`, Usage `0x01`, **512-byte** Interrupt IN (`ep_82`) and OUT (`ep_01`) reports, no Report ID.

## Full Protocol (`CRT\x00\x00...`, 512-byte packets)
All commands are sent as 512-byte HID OUT packets (zero-padded):

| Command | Header Bytes | Function |
|---|---|---|
| Wake | `CRT\0\0DIS` | Wakes the screen |
| Brightness | `CRT\0\0LIG\0\0<0..100>` | Adjusts backlight brightness |
| Clear | `CRT\0\0CLE\0\0\0<hw+1 \| 0xFF>` | Clears a key or the whole screen |
| Commit | `CRT\0\0STP` | Applies the buffer to the display (**required after every `BAT` on v1!**) |
| Sleep | `CRT\0\0HAN` | Puts the LCD into standby |
| Keepalive | `CRT\0\0CONNECT` | Keeps the connection alive |
| Key Image | `CRT\0\0BAT\0\0<len_hi><len_lo><hw+1>` | Sends JPEG (`85×85` on keys 0..14; `80×80` on side slots 15..17; 90° rotation + H/V mirror) in 512B blocks + `STP` |
| Full-Screen Background / Logo | `CRT\0\0LOG<u32_be_len>\x01` | Sends raw **854×480 BGR888** bitmap rotated 90° in 512B blocks + `STP` — replaces the entire "RISE MODE" background, including the gaps in the side screen! |

## Visual → Hardware Mapping
- **Row 0 (left→right):** slots `0..4` → `hw = 12, 9, 6, 3, 0`
- **Row 1 (left→right):** slots `5..9` → `hw = 13, 10, 7, 4, 1`
- **Row 2 (left→right):** slots `10..14` → `hw = 14, 11, 8, 5, 2`
- **Side Screen (top→bottom, display only):** slots `15, 16, 17` → `hw = 15, 16, 17`
- **Key Events (HID IN 512B):** `ACK` prefix, `byte[9]` = `hw + 1` (1..15). Protocol v1 reports press only (no release).

## Firmware Modification vs Multi-PC
1. The official Mirabox feed (`cdn1.key123.vip`) **does not publish** firmware binaries for the Vision 01 (`293s v1`), only for newer models (`MBox-N1`, `VSDK1Pro`).
2. Without a physical flash dump (via SWD/UART/SPI programmer) or a factory recovery image, flashing custom firmware carries a high risk of an **irreversible brick**.
3. The goal of **controlling 2+ PCs at the same time** was solved in a superior, risk-free way via the **VisionDeck Multi-PC Bridge** (`visiondeckd --agent ws://<ip>:57111/ws/bridge`): a single Vision 01 controls PC 1, PC 2, etc. simultaneously over the local network, mixing keys and live telemetry from multiple PCs on the same page!
