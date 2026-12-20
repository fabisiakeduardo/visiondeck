import os,glob,time,select
dev=[ '/dev/'+os.path.basename(h) for h in glob.glob('/sys/class/hidraw/hidraw*') if '0003:00000A00:00001001' in open(h+'/device/uevent').read()][0]
fd=os.open(dev,os.O_RDWR|os.O_NONBLOCK)
C=b'CRT\0\0'
steps=[('1 DIS',C+b'DIS'),('2 LIG 100',C+b'LIG\0\0'+bytes([100])),('3 CLE all',C+b'CLE\0\0\0'+bytes([0xff])),('4 LIG 10',C+b'LIG\0\0'+bytes([10])),('5 LIG 100',C+b'LIG\0\0'+bytes([100])),('6 STP',C+b'STP'),('7 HAN',C+b'HAN'),('8 DIS',C+b'DIS')]
for name,p in steps:
    print(time.strftime('%X'),'PASSO',name,flush=True)
    os.write(fd,p.ljust(512,b'\0'))
    end=time.time()+5
    while time.time()<end:
        if select.select([fd],[],[],0.1)[0]:
            try: print('  <-',os.read(fd,512)[:32].hex(' '),flush=True)
            except BlockingIOError: pass
