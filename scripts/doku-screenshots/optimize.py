"""Verkleinert die Screenshots in docs/bilder (1800 px Breite, 256 Farben)."""
import glob, os, sys
from PIL import Image
d = sys.argv[1] if len(sys.argv) > 1 else 'docs/bilder'
for f in sorted(glob.glob(os.path.join(d, '*.png'))):
    im = Image.open(f)
    if im.mode == 'P':
        continue  # schon optimiert
    im = im.convert('RGB'); w, h = im.size
    if w > 1800:
        im = im.resize((1800, round(h * 1800 / w)), Image.LANCZOS)
    im.quantize(colors=256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save(f, optimize=True)
