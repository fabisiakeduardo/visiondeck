import sys, time; sys.path.insert(0, '.')
from PIL import Image, ImageDraw, ImageFont
from visiondeck.driver import Vision01
d = Vision01(); d.brightness(100)
f = ImageFont.truetype('/usr/share/fonts/TTF/DejaVuSans-Bold.ttf', 44)
for k, c in ((15,(220,30,30)), (16,(30,200,60)), (17,(40,80,230))):
    im = Image.new('RGB', (85, 85), c); ImageDraw.Draw(im).text((42, 42), str(k), fill='white', font=f, anchor='mm')
    d.set_image(k, im); print('enviado', k, flush=True)
print('aperte as teclas laterais (20s)', flush=True)
end = time.time() + 20
while time.time() < end:
    r = d.read(0.3)
    if r: print('EVENTO', r, flush=True)
