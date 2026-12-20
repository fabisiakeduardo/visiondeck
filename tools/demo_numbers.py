import sys, time; sys.path.insert(0, '.')
from PIL import Image, ImageDraw, ImageFont
from visiondeck.driver import Vision01
d = Vision01(); d.brightness(100)
cols = [(200,40,40),(40,160,60),(50,90,220),(200,150,20),(150,50,180)]
try: f = ImageFont.truetype('/usr/share/fonts/TTF/DejaVuSans-Bold.ttf', 44)
except Exception: f = ImageFont.load_default()
for k in range(15):
    im = Image.new('RGB', (85, 85), cols[k % 5]); ImageDraw.Draw(im).text((42, 42), str(k), fill='white', font=f, anchor='mm')
    d.set_image(k, im)
d.flush(); print('imagens enviadas (0..14). APERTE AS TECLAS agora (25s)...', flush=True)
end = time.time() + 25
while time.time() < end:
    r = d.read(0.3)
    if r: print('EVENTO', r, flush=True)
