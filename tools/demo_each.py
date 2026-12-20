import sys, time; sys.path.insert(0, '.')
from PIL import Image, ImageDraw, ImageFont
from visiondeck.driver import Vision01
d = Vision01(); d.brightness(100)
cols = [(200,40,40),(40,160,60),(50,90,220),(200,150,20),(150,50,180)]
f = ImageFont.truetype('/usr/share/fonts/TTF/DejaVuSans-Bold.ttf', 44)
order = [9, 14] + [k for k in range(15) if k not in (9, 14)]
for k in order:
    im = Image.new('RGB', (85, 85), cols[k % 5]); ImageDraw.Draw(im).text((42, 42), str(k), fill='white', font=f, anchor='mm')
    d.set_image(k, im); d.flush(); time.sleep(0.15)
print('feito: STP apos cada tecla (9 e 14 primeiro)')
