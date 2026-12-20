#!/usr/bin/env python3
"""Sonda do Vision 01 via hidraw. Protocolo = HIPÓTESE (família Mirabox/Ajazz 'CRT'), a validar.
Uso: probe.py listen | wake | light N | clear [key|all]"""
import os, sys, glob, select, time
def find():
    for h in glob.glob('/sys/class/hidraw/hidraw*'):
        if '0003:00000A00:00001001' in open(h+'/device/uevent').read():
            return '/dev/'+os.path.basename(h)
dev = find()
if not dev: sys.exit('Vision 01 não encontrado')
fd = os.open(dev, os.O_RDWR)
def send(cmd: bytes, *args: int):
    pkt = b'CRT\x00\x00' + cmd + bytes(args)   # sem report id: 512B
    os.write(fd, pkt.ljust(512, b'\x00'))
def listen(t=30):
    end = time.time()+t
    while time.time() < end:
        r,_,_ = select.select([fd],[],[],0.5)
        if r:
            d = os.read(fd, 512); print(d[:24].hex(' '))
a = sys.argv[1:] or ['listen']
if a[0]=='init': send(b'DIS'); time.sleep(.2); send(b'LIG\x00\x00',100); print('init sent; ouvindo 20s'); listen(20); sys.exit()
if a[0]=='wake': send(b'DIS'); listen(3)
elif a[0]=='light': send(b'LIG\x00\x00', int(a[1])); listen(2)
elif a[0]=='clear': send(b'CLE\x00\x00\x00', 0xFF if len(a)<2 or a[1]=='all' else int(a[1])); listen(2)
else: print('Pressione botões (30s)...'); listen()
