import sys; sys.path.insert(0, '.')
from PIL import Image, ImageDraw, ImageFont
from visiondeck.driver import Vision01
gap = int(sys.argv[1]) if len(sys.argv) > 1 else 20
d = Vision01(); d.brightness(100)
W, H = 85, 85 * 3 + 2 * gap
im = Image.new('RGB', (W, H), (10, 10, 30)); g = ImageDraw.Draw(im)
g.line([0, 0, W, H], fill='white', width=3)                      # diagonal: straight if the gap is right
g.line([W, 0, 0, H], fill=(255, 200, 0), width=3)
for y in range(0, H, 20): g.line([0, y, 8, y], fill='white')    # ruler
f = ImageFont.truetype('/usr/share/fonts/TTF/DejaVuSans-Bold.ttf', 22)
g.text((W // 2, H // 2), f'gap {gap}', fill='white', font=f, anchor='mm')
for i, k in enumerate((15, 16, 17)):
    y0 = i * (85 + gap)
    d.set_image(k, im.crop((0, y0, W, y0 + 85)))
print('gap =', gap)
