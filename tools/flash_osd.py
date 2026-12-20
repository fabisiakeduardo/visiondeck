#!/usr/bin/env python3
"""Flashes Open Stream Deck firmware (.bin) to HSV293S / Rise Mode Vision 01 (ARX2902)
using the built-in protected bootloader (HID EEEF:2929, 64-byte reports)."""
import glob, os, select, struct, sys, time

STOCK_MARKER = "0003:00000A00:00001001"
BOOT_MARKER  = "0003:0000EEEF:00002929"
OSD_MARKER   = "0003:00001209:00000001"

def find_hidraw(marker):
    for h in sorted(glob.glob("/sys/class/hidraw/hidraw*")):
        try:
            if marker in open(h + "/device/uevent").read():
                return "/dev/" + os.path.basename(h)
        except OSError:
            pass
    return None

def crc16_arc(data: bytes) -> int:
    crc = 0x0000
    for b in data:
        crc ^= b
        for _ in range(8):
            if crc & 1:
                crc = (crc >> 1) ^ 0xA001
            else:
                crc >>= 1
    return crc & 0xFFFF

def enter_bootloader():
    if find_hidraw(BOOT_MARKER):
        print("Dispositivo já está em modo bootloader (EEEF:2929)!")
        return
    stock = find_hidraw(STOCK_MARKER)
    if stock:
        print(f"Enviando CRT\\0\\0APPNEW para {stock}...")
        fd = os.open(stock, os.O_RDWR)
        pkt = b"\x00" + (b"CRT\x00\x00APPNEW").ljust(512, b"\x00")
        os.write(fd, pkt)
        os.close(fd)
        return
    osd = find_hidraw(OSD_MARKER)
    if osd:
        print(f"Enviando OSD1 BOOT para {osd}...")
        fd = os.open(osd, os.O_RDWR)
        payload = b"\x0AOSDBOOT!"
        hdr = bytes([2]) + struct.pack("<H", 0x8000 | len(payload))
        os.write(fd, (hdr + payload).ljust(1024, b"\x00"))
        os.close(fd)
        return
    sys.exit("Nenhum dispositivo Vision 01 / Bootloader / OSD encontrado!")

def transact(fd, pkt64: bytes, expected_cmd: int, timeout=5.0) -> bytes:
    assert len(pkt64) == 64
    # Linux hidraw requires a leading 0x00 Report ID byte for devices without numbered reports
    os.write(fd, b"\x00" + pkt64)
    end = time.time() + timeout
    while time.time() < end:
        r, _, _ = select.select([fd], [], [], 0.2)
        if r:
            resp = os.read(fd, 64)
            if len(resp) >= 4 and resp[3] == expected_cmd:
                return resp
    raise TimeoutError(f"Sem resposta do bootloader para comando 0x{expected_cmd:02X}")

def main():
    if len(sys.argv) < 2:
        sys.exit("Uso: flash_osd.py <caminho/para/AjazzAKP153R-v1.0.0.bin>")
    fw_path = sys.argv[1]
    raw = open(fw_path, "rb").read()
    # Pad to 4-byte word boundary with 0xFF
    if len(raw) % 4 != 0:
        raw += b"\xFF" * (4 - (len(raw) % 4))
    words = len(raw) // 4
    crc = crc16_arc(raw)
    print(f"Firmware: {fw_path} | {len(raw)} bytes ({words} words) | CRC16-ARC=0x{crc:04X}")

    enter_bootloader()

    print("Aguardando bootloader EEEF:2929...")
    boot_dev = None
    for _ in range(40):
        boot_dev = find_hidraw(BOOT_MARKER)
        if boot_dev:
            break
        time.sleep(0.25)
    if not boot_dev:
        sys.exit("Bootloader EEEF:2929 não apareceu. Tente fechar os 2 pads de boot ao plugar.")

    time.sleep(0.3)
    print(f"Bootloader encontrado em {boot_dev}! Abrindo...")
    fd = os.open(boot_dev, os.O_RDWR)

    try:
        # 1. D2: Erase region (aligned up to 512 bytes)
        erase_len = ((len(raw) + 511) // 512) * 512
        print(f"[1/4] Apagando {erase_len} bytes (D2)...")
        d2 = (b"\x00\x00\x00\xD2" + struct.pack("<II", 0, erase_len)).ljust(64, b"\x00")
        resp = transact(fd, d2, 0xD2, timeout=10.0)
        print("  D2 resp:", resp[:12].hex(" "))

        # 2. D1: Write 60-byte chunks (15 words per packet, padded with 0xFF)
        print(f"[2/4] Gravando {len(raw)} bytes (D1)...")
        total = len(raw)
        for off in range(0, total, 60):
            chunk = raw[off : off + 60].ljust(60, b"\xFF")
            off_le24 = struct.pack("<I", off)[:3]
            pkt = off_le24 + b"\xD1" + chunk
            transact(fd, pkt, 0xD1, timeout=5.0)
            if off % 6000 == 0 or off + 60 >= total:
                pct = min(100, int((off + len(chunk)) * 100 / total))
                print(f"  Progresso: {pct}% ({min(off+60, total)}/{total} B)", flush=True)

        # 3. D3: Verify CRC-16/ARC
        print(f"[3/4] Verificando CRC-16/ARC=0x{crc:04X} (D3)...")
        d3 = (b"\x00\x00\x00\xD3" + struct.pack("<II", words, crc)).ljust(64, b"\x00")
        resp = transact(fd, d3, 0xD3, timeout=10.0)
        print("  D3 resp:", resp[:16].hex(" "))

        # 4. AA 02: Jump to application
        print("[4/4] Finalizando (AA 02)...")
        aa = (b"\x00\x00\x00\xAA\x02").ljust(64, b"\x00")
        os.write(fd, b"\x00" + aa)
        print("SUCESSO! Agora desplugue e replugue o cabo USB do Vision 01!")
    finally:
        os.close(fd)

if __name__ == "__main__":
    main()
