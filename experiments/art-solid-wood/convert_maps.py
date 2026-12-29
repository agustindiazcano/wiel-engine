"""Convert deterministic PPM/PGM exports into lossless RGB/gray PNG maps."""
from pathlib import Path
import sys
from PIL import Image
for f in sorted(Path(sys.argv[1]).glob('*.p?m')):
    Image.open(f).save(f.with_suffix('.png'))
