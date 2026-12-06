"""Verkleinert Screenshots (Standard: docs/bilder, 1800 px Breite; optional Breite als 2. Argument), 256 Farben."""
import glob, os, sys
from PIL import Image
d = sys.argv[1] if len(sys.argv) > 1 else 'docs/bilder'
W = int(sys.argv[2]) if len(sys.argv) > 2 else 1800
for f in sorted(glob.glob(os.path.join(d, '*.png'))):
    im = Image.open(f)
    if im.mode == 'P':
        continue  # schon optimiert
    im = im.convert('RGB'); w, h = im.size
    if w > W:
        im = im.resize((W, round(h * W / w)), Image.LANCZOS)
    im.quantize(colors=256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save(f, optimize=True)
