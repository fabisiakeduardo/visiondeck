#!/usr/bin/env python3
import os,glob,select,time,sys
dev=[ '/dev/'+os.path.basename(h) for h in glob.glob('/sys/class/hidraw/hidraw*') if '0003:00000A00:00001001' in open(h+'/device/uevent').read()][0]
fd=os.open(dev,os.O_RDWR|os.O_NONBLOCK)
def rd(t=0.4):
    end=time.time()+t
    while time.time()<end:
        r,_,_=select.select([fd],[],[],0.1)
        if r:
            try: print('  <-',os.read(fd,512)[:32].hex(' '),flush=True)
            except BlockingIOError: pass
def tx(name,b,n=512):
    print('->',name,flush=True)
    try: os.write(fd,b.ljust(n,b'\0'))
    except OSError as e: print('  err',e)
    rd()
C=b'CRT\0\0'
for n in (512,513):
    pre=b'\0' if n==513 else b''
    tx(f'DIS/{n}',pre+C+b'DIS',n)
    tx(f'LIG50/{n}',pre+C+b'LIG\0\0'+bytes([50]),n)
    tx(f'LIG100/{n}',pre+C+b'LIG\0\0'+bytes([100]),n)
    tx(f'CLE all/{n}',pre+C+b'CLE\0\0\0'+bytes([0xff]),n)
    tx(f'STP/{n}',pre+C+b'STP',n)
    tx(f'HAN/{n}',pre+C+b'HAN',n)
print('listening for key events 15s...',flush=True); rd(15)
