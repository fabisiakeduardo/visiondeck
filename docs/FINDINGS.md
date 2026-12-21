# Findings (2026-12-20)

## Hardware
- USB 0a00:1001, mfr "355", product "35549", USB2 HS. 1 HID interface (class 03), vendor usage page 0xFFA0.
- 512B in (EP 0x82) and 512B out (EP 0x01) reports, no Report ID. No keyboard endpoint: events only via the vendor report.
- hidraw accessible via udev (70-risemode-vision01.rules, GROUP=wheel + uaccess).

## Live test
- `CRT\0\0<cmd>` packets (512B) are accepted: the screens react (they went blank). Which command causes what: NOT YET CONFIRMED.
- No key response/event read so far (not even with the screen active). Probably a missing handshake/init or a different input format.

## Official software (Downloads, Windows .exe + macOS .pkg v4.0)
- "StreamDock" base (Mirabox/HotSpotek) with Rise Mode branding: Qt5 + QCefView, .streamDockProfile profiles.
- Windows: Advanced Installer 15.2 (payload not extractable by 7-Zip; use the mac .pkg, same binaries).
- HID transport = `libSDLibrary.1.0.25.dylib` (Win: SDLibrary1.dll). Classes: SDDevice (openHidDevice, feature/input reports, reads firmware version, "HOTSPOTEK"), SDGeneralDevice, SDGeneralWriteThread. Rise = RiseProvider / RiseCustomSupportDevices in the main binary.
- Windows ships `FirmwareUpgradeTool.exe`. Firmware feed: cdn1.key123.vip/StreamDock/firmware/firmware-version-check.json (only MBox-N1 and VSDK1Pro; NOTHING for Vision 01 there). .img format.
- Tools: re/tools/7z/7zz (7-Zip 25.01), strings in re/strings-*.txt (git-ignored).

## Next steps
1. Disassemble libSDLibrary (x86_64 slice) with Ghidra: SDDevice::openHidDevice, writeData, read thread -> init, input format, image sending.
2. Find the upgrade flow in FirmwareUpgradeTool.exe and on the mac (.img format, transport).
3. Read/dump firmware only if the upgrade protocol allows it; never flash without backup/recovery.

## VALIDATED on the device (2026-12-20, 17:16)
- Reference: 4ndv/mirajazz + opendeck-akp153 list RMV01 (0a00:1001) as protocol v1, 512B packets. Fixed serial 355499441494 matches.
- Writing: raw 512B to hidraw (no report id prefix). ~2ms pause between packets (without it, keys 9 and 14 went black).
- Init: `CRT\0\0DIS` + `CRT\0\0LIG\0\0\0\0`. Brightness: `LIG\0\0<0-100>`. Clear: `CLE\0\0\0<key+1|0xFF>`. Commit: `STP`. Sleep: `HAN`. Keepalive: `CONNECT`.
- Image: `BAT\0\0<len_hi><len_lo><key+1>` + 85x85 JPEG (rot 90 clockwise + H+V mirror) in 512B blocks, then `STP`. WORKS.
- Visual layout (key index): row0: 12 9 6 3 0 | row1: 13 10 7 4 1 | row2: 14 11 8 5 2 (col-major, right→left).
- Input: 512B packet starting with `ACK`; byte[9]=key code (1-based), byte[10] always 0 (press event only, no release).
- IMPORTANT: send `STP` after EACH image (BAT). With 15 images + 1 STP at the end, keys 9 and 14 stayed black (buffer). Validated: with STP per key, all 15 work.
- Intermittent USB enumeration: kernel logs `error -71` (cable/port). Fixed by switching port/cable.
