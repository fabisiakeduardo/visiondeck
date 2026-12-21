import sys; sys.path.insert(0, '.')
from PIL import Image, ImageDraw, ImageFont
from visiondeck.driver import Vision01
d = Vision01(); d.brightness(100)
f = ImageFont.truetype('/usr/share/fonts/TTF/DejaVuSans-Bold.ttf', 18)
for k in (15, 16, 17):
    im = Image.new('RGB', (85, 85), (0, 0, 0)); g = ImageDraw.Draw(im)
    g.rectangle([0, 0, 84, 84], outline=(255, 255, 255), width=2)          # white border
    g.rectangle([0, 0, 12, 12], fill=(255, 0, 0))                           # top-left corner red
    g.rectangle([72, 0, 84, 12], fill=(0, 255, 0))                          # top-right green
    g.rectangle([0, 72, 12, 84], fill=(0, 0, 255))                          # bottom-left blue
    g.rectangle([72, 72, 84, 84], fill=(255, 255, 0))                       # bottom-right yellow
    g.line([0, 0, 84, 84], fill=(120, 120, 120)); g.line([84, 0, 0, 84], fill=(120, 120, 120))
    g.text((42, 42), str(k), fill='white', font=f, anchor='mm')
    d.set_image(k, im)
print('grid sent to 15,16,17')
