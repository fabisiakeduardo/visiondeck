"""Driver minimo do Rise Mode Vision 01 (0a00:1001), protocolo 'v1' (pacotes de 512B).
Referencia do formato: mirajazz/opendeck-akp153 (RMV01). Aqui reimplementado e validado no aparelho."""
import os, glob, io, time, select
from PIL import Image

VID_PID = '0003:00000A00:00001001'
PKT = 512
CRT = b'CRT\x00\x00'

def find_hidraw():
    for h in glob.glob('/sys/class/hidraw/hidraw*'):
        try:
            if VID_PID in open(h + '/device/uevent').read():
                return '/dev/' + os.path.basename(h)
        except OSError:
            pass
    raise RuntimeError('Vision 01 nao encontrado')

class Vision01:
    KEYS = 15
    IMG = (85, 85)

    def __init__(self, path=None, delay=0.002):
        self.delay = delay
        self.fd = os.open(path or find_hidraw(), os.O_RDWR)
        self.send(b'DIS')
        self.send(b'LIG\x00\x00\x00\x00')

    def close(self): os.close(self.fd)

    def _write(self, data: bytes):
        os.write(self.fd, data.ljust(PKT, b'\x00'))
        time.sleep(self.delay)   # evita perda de pacotes (interrupt, bInterval=1)

    def send(self, cmd: bytes):
        self._write(CRT + cmd)

    def brightness(self, pct: int):
        self.send(b'LIG\x00\x00' + bytes([max(0, min(100, pct))]))

    def clear(self, key=None):
        self.send(b'CLE\x00\x00\x00' + bytes([0xFF if key is None else key + 1]))

    def flush(self):
        self.send(b'STP')

    def sleep(self):
        self.send(b'HAN')

    def keepalive(self):
        self.send(b'CONNECT')

    @staticmethod
    def encode(img: Image.Image) -> bytes:
        im = img.convert('RGB').resize(Vision01.IMG, Image.LANCZOS)
        im = im.rotate(-90, expand=True)           # Rot90 (horario)
        im = im.transpose(Image.FLIP_LEFT_RIGHT).transpose(Image.FLIP_TOP_BOTTOM)  # Mirror both
        buf = io.BytesIO(); im.save(buf, 'JPEG', quality=90)
        return buf.getvalue()

    def set_image(self, key: int, img: Image.Image, commit: bool = True):
        """Este aparelho descarta imagens se varias forem enviadas antes do STP:
        por padrao faz commit (STP) apos cada tecla."""
        jpg = self.encode(img)
        self.send(b'BAT\x00\x00' + bytes([len(jpg) >> 8, len(jpg) & 0xFF, key + 1]))
        for i in range(0, len(jpg), PKT):
            self._write(jpg[i:i + PKT])
        if commit:
            self.flush()
            time.sleep(0.05)

    def read(self, timeout=0.5):
        """Retorna (codigo_tecla, estado) ou None."""
        if not select.select([self.fd], [], [], timeout)[0]:
            return None
        d = os.read(self.fd, PKT)
        if d[:3] != b'ACK':
            return ('raw', d[:16].hex(' '))
        return (d[9], d[10])
