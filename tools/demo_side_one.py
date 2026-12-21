import sys; sys.path.insert(0, '.')
from PIL import Image, ImageDraw, ImageFont
from visiondeck.driver import Vision01
d = Vision01(); d.brightness(100)
W, H = 85, 85 * 3
im = Image.new('RGB', (W, H))
px = im.load()
for y in range(H):                      # continuous vertical gradient
    for x in range(W):
        px[x, y] = (int(255 * y / H), int(120 + 100 * x / W), 255 - int(255 * y / H))
g = ImageDraw.Draw(im)
g.ellipse([5, 60, 80, 195], outline='white', width=4)       # circle crossing the 3 chunks
g.line([0, 0, W, H], fill='white', width=3)                  # continuous diagonal
f = ImageFont.truetype('/usr/share/fonts/TTF/DejaVuSans-Bold.ttf', 26)
g.text((W // 2, H // 2), 'VISION', fill='black', font=f, anchor='mm')
for i, k in enumerate((15, 16, 17)):
    d.set_image(k, im.crop((0, i * 85, W, (i + 1) * 85)))
print('single image sliced: top=15, middle=16, bottom=17')
