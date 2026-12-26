"""Hornea el atlas del HUD: letras de Rajdhani SemiBold (OFL) e iconos, como campo de distancia.

    python tools/font/bake.py Rajdhani-SemiBold.ttf

Escribe `assets/font/hud.sdf` (1 byte por texel) y `src/hud/glyphs.rs` (medidas).
La fuente se baja de https://github.com/google/fonts/tree/main/ofl/rajdhani
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt

ROOT = Path(__file__).resolve().parents[2]
CAP = 28          # alto de una mayuscula, en texels
SPREAD = 5        # distancia que guarda el campo a cada lado, en texels
OVER = 8          # sobremuestreo
WIDTH = 512
ICON = 40         # lado de un icono, en texels
ROUND = 28        # radio de las celdas redondas

ICONS = ["Play", "Gear", "Map", "Pencil", "Flask", "Restart", "Exit", "Skull", "Speaker",
         "Image", "Check", "Warning", "Chip", "Sun", "Home", "Folder", "Shield", "Heart"]


def field(mask):
    """Mascara grande -> campo de distancia chico, 128 en el borde."""
    inside = distance_transform_edt(mask)
    outside = distance_transform_edt(~mask)
    d = (inside - outside) / OVER
    h, w = d.shape
    d = d.reshape(h // OVER, OVER, w // OVER, OVER).mean(axis=(1, 3))
    return np.clip(np.round((d / SPREAD * 0.5 + 0.5) * 255), 0, 255).astype(np.uint8)


def icon(name):
    pad, n = SPREAD * OVER, ICON * OVER
    size = n + pad * 2
    im = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(im)
    p = lambda x, y: (pad + x * n, pad + y * n)
    box = lambda x0, y0, x1, y1: [p(x0, y0), p(x1, y1)]
    poly = lambda pts, f=255: d.polygon([p(*q) for q in pts], fill=f)
    rect = lambda x0, y0, x1, y1, f=255, r=0.0: d.rounded_rectangle(box(x0, y0, x1, y1), radius=r * n, fill=f)
    disc = lambda x, y, r, f=255: d.ellipse(box(x - r, y - r, x + r, y + r), fill=f)
    line = lambda pts, w, f=255: d.line([p(*q) for q in pts], fill=f, width=int(w * n), joint="curve")
    around = lambda r, a: (0.5 + r * math.cos(a), 0.5 + r * math.sin(a))
    if name == "Play":
        poly([(0.22, 0.10), (0.88, 0.50), (0.22, 0.90)])
    elif name == "Gear":
        for k in range(8):
            a = k * math.tau / 8
            poly([around(0.30, a - 0.34), around(0.48, a - 0.19), around(0.48, a + 0.19), around(0.30, a + 0.34)])
        disc(0.5, 0.5, 0.36)
        disc(0.5, 0.5, 0.16, 0)
    elif name == "Map":
        poly([(0.05, 0.20), (0.33, 0.08), (0.33, 0.80), (0.05, 0.92)])
        poly([(0.38, 0.08), (0.62, 0.20), (0.62, 0.92), (0.38, 0.80)])
        poly([(0.67, 0.20), (0.95, 0.08), (0.95, 0.80), (0.67, 0.92)])
    elif name == "Pencil":
        poly([(0.08, 0.92), (0.14, 0.66), (0.34, 0.86)])
        poly([(0.19, 0.61), (0.64, 0.16), (0.84, 0.36), (0.39, 0.81)])
        poly([(0.69, 0.11), (0.76, 0.04), (0.96, 0.24), (0.89, 0.31)])
    elif name == "Flask":
        poly([(0.38, 0.12), (0.62, 0.12), (0.62, 0.40), (0.90, 0.88), (0.84, 0.95), (0.16, 0.95), (0.10, 0.88), (0.38, 0.40)])
        rect(0.30, 0.05, 0.70, 0.14)
        poly([(0.46, 0.18), (0.54, 0.18), (0.54, 0.44), (0.64, 0.61), (0.36, 0.61), (0.46, 0.44)], 0)
    elif name == "Restart":
        d.arc(box(0.12, 0.12, 0.88, 0.88), -20, 270, fill=255, width=int(0.14 * n))
        poly([(0.46, -0.02), (0.46, 0.40), (0.76, 0.19)])
    elif name == "Exit":
        rect(0.08, 0.06, 0.56, 0.94)
        rect(0.20, 0.18, 0.60, 0.82, 0)
        rect(0.36, 0.43, 0.72, 0.57)
        poly([(0.66, 0.26), (0.95, 0.50), (0.66, 0.74)])
    elif name == "Skull":
        disc(0.5, 0.42, 0.38)
        rect(0.28, 0.66, 0.72, 0.94, r=0.05)
        disc(0.35, 0.46, 0.105, 0)
        disc(0.65, 0.46, 0.105, 0)
        poly([(0.5, 0.56), (0.56, 0.68), (0.44, 0.68)], 0)
        for x in (0.40, 0.56):
            rect(x, 0.80, x + 0.04, 0.96, 0)
    elif name == "Speaker":
        poly([(0.05, 0.35), (0.22, 0.35), (0.48, 0.12), (0.48, 0.88), (0.22, 0.65), (0.05, 0.65)])
        d.arc(box(0.30, 0.26, 0.74, 0.74), -48, 48, fill=255, width=int(0.09 * n))
        d.arc(box(0.24, 0.08, 0.96, 0.92), -48, 48, fill=255, width=int(0.09 * n))
    elif name == "Image":
        rect(0.04, 0.12, 0.96, 0.88, r=0.08)
        rect(0.13, 0.21, 0.87, 0.79, 0, r=0.03)
        disc(0.32, 0.37, 0.085)
        poly([(0.17, 0.75), (0.40, 0.52), (0.52, 0.62), (0.67, 0.42), (0.83, 0.62), (0.83, 0.75)])
    elif name == "Check":
        line([(0.10, 0.54), (0.38, 0.82), (0.90, 0.20)], 0.16)
    elif name == "Warning":
        poly([(0.50, 0.04), (0.98, 0.92), (0.02, 0.92)])
        poly([(0.44, 0.34), (0.56, 0.34), (0.54, 0.64), (0.46, 0.64)], 0)
        disc(0.5, 0.76, 0.06, 0)
    elif name == "Chip":
        rect(0.20, 0.20, 0.80, 0.80, r=0.05)
        rect(0.34, 0.34, 0.66, 0.66, 0, r=0.03)
        for k in (0.30, 0.46, 0.62):
            for b in ((k, 0.04, k + 0.08, 0.22), (k, 0.78, k + 0.08, 0.96), (0.04, k, 0.22, k + 0.08), (0.78, k, 0.96, k + 0.08)):
                rect(*b)
    elif name == "Sun":
        disc(0.5, 0.5, 0.22)
        for k in range(8):
            a = k * math.tau / 8
            line([around(0.32, a), around(0.47, a)], 0.09)
    elif name == "Home":
        poly([(0.50, 0.06), (0.98, 0.50), (0.02, 0.50)])
        rect(0.16, 0.46, 0.84, 0.92)
        rect(0.41, 0.60, 0.59, 0.94, 0)
    elif name == "Folder":
        rect(0.05, 0.16, 0.46, 0.50, r=0.05)
        rect(0.05, 0.27, 0.95, 0.86, r=0.05)
    elif name == "Shield":
        poly([(0.50, 0.04), (0.90, 0.18), (0.88, 0.54), (0.74, 0.78), (0.50, 0.96), (0.26, 0.78), (0.12, 0.54), (0.10, 0.18)])
    elif name == "Heart":
        disc(0.29, 0.34, 0.235)
        disc(0.71, 0.34, 0.235)
        poly([(0.085, 0.45), (0.50, 0.93), (0.915, 0.45), (0.71, 0.30), (0.50, 0.36), (0.29, 0.30)])
    return field(np.array(im) > 127)


def circle(ring):
    """Un cuarto de disco o de aro: el centro cae en la esquina de arriba a la izquierda."""
    n = ROUND + SPREAD + 1
    y, x = np.mgrid[0:n, 0:n] + 0.0
    r = np.hypot(x, y)
    d = ROUND - r
    if ring:
        d = np.minimum(d, r - ROUND * (1 - RING))
    return np.clip(np.round((d / SPREAD * 0.5 + 0.5) * 255), 0, 255).astype(np.uint8)


RING = 0.20       # ancho del aro sobre su radio


def main():
    path = sys.argv[1]
    probe = ImageFont.truetype(path, 1000)
    x0, y0, x1, y1 = probe.getbbox("H", anchor="ls")
    em = CAP * OVER * 1000 / (y1 - y0)
    font = ImageFont.truetype(path, em)
    cells, metrics = [], []
    for code in range(32, 127):
        ch = chr(code)
        x0, y0, x1, y1 = font.getbbox(ch, anchor="ls")
        advance = font.getlength(ch) / (CAP * OVER)
        if ch == " ":
            metrics.append((None, 0, 0, 0, 0, advance))
            continue
        # Bordes en multiplos del sobremuestreo
        left = math.floor(x0 / OVER) - SPREAD
        top = math.floor(y0 / OVER) - SPREAD
        w = math.ceil(x1 / OVER) + SPREAD - left
        h = math.ceil(y1 / OVER) + SPREAD - top
        im = Image.new("L", (w * OVER, h * OVER), 0)
        ImageDraw.Draw(im).text((-left * OVER, -top * OVER), ch, fill=255, font=font, anchor="ls")
        cells.append(field(np.array(im) > 127))
        metrics.append((len(cells) - 1, left / CAP, top / CAP + 1.0, w / CAP, h / CAP, advance))
    icons = []
    for name in ICONS:
        cells.append(icon(name))
        icons.append(len(cells) - 1)
    cells.append(circle(False))
    disc_cell = len(cells) - 1
    cells.append(circle(True))
    ring_cell = len(cells) - 1
    cells.append(np.full((6, 6), 255, np.uint8))
    solid_cell = len(cells) - 1
    # La celda de las sombras la escribe el motor en el segundo canal
    cells.append(np.zeros((34, 34), np.uint8))
    soft_cell = len(cells) - 1

    order = sorted(range(len(cells)), key=lambda k: -cells[k].shape[0])
    at, x, y, row = {}, 1, 1, 0
    for k in order:
        h, w = cells[k].shape
        if x + w + 1 > WIDTH:
            x, y, row = 1, y + row + 1, 0
        at[k] = (x, y)
        x, row = x + w + 1, max(row, h)
    height = (y + row + 1 + 3) // 4 * 4
    atlas = np.zeros((height, WIDTH), np.uint8)
    for k, (x, y) in at.items():
        h, w = cells[k].shape
        atlas[y:y + h, x:x + w] = cells[k]
    (ROOT / "assets/font").mkdir(parents=True, exist_ok=True)
    (ROOT / "src/hud").mkdir(parents=True, exist_ok=True)
    (ROOT / "assets/font/hud.sdf").write_bytes(atlas.tobytes())

    def rect(k):
        (x, y), (h, w) = at[k], cells[k].shape
        return f"[{x}, {y}, {w}, {h}]"

    f = lambda v: f"{v:.4f}"
    out = ["//! Written by `tools/font/bake.py`. Do not edit by hand.", "use super::Glyph;", "",
           f"pub const WIDTH: u32 = {WIDTH};", f"pub const HEIGHT: u32 = {height};",
           "/// Radius of `DISC` and `RING`, and margin of the icons, in texels.",
           f"pub const ROUND: f32 = {ROUND}.0;", f"pub const SPREAD: f32 = {SPREAD}.0;",
           "/// Width of the ring over its radius.", f"pub const RING_WIDTH: f32 = {RING:.2f};",
           f"pub const DISC: [u16; 4] = {rect(disc_cell)};", f"pub const RING: [u16; 4] = {rect(ring_cell)};",
           f"pub const SOLID: [u16; 4] = {rect(solid_cell)};", f"pub const SOFT: [u16; 4] = {rect(soft_cell)};", "",
           "/// From the space to `~`. Measured in heights of a capital, from its top.",
           "pub const GLYPHS: [Glyph; 95] = ["]
    for code, (k, l, t, w, h, adv) in zip(range(32, 127), metrics):
        r = rect(k) if k is not None else "[0, 0, 0, 0]"
        out.append(f"    Glyph {{ cell: {r}, at: [{f(l)}, {f(t)}], size: [{f(w)}, {f(h)}], advance: {f(adv)} }}, // {chr(code)}")
    out += ["];", "", "/// Drawings of the atlas.", "#[derive(Copy, Clone, Debug, PartialEq, Eq)]", "pub enum Icon {"]
    out += [f"    {n}," for n in ICONS]
    out += ["}", "", "impl Icon {", "    pub(super) const fn cell(self) -> [u16; 4] {", "        match self {"]
    out += [f"            Self::{n} => {rect(k)}," for n, k in zip(ICONS, icons)]
    out += ["        }", "    }", "}", ""]
    (ROOT / "src/hud/glyphs.rs").write_text("\n".join(out), encoding="utf-8", newline="\n")
    widths = [metrics[ord(c) - 32][5] for c in "RESUME GAME GRAPHICS SETTINGS SELECT MAP 0123456789"]
    print("atlas", WIDTH, height, "avance medio", sum(widths) / len(widths))
    if len(sys.argv) > 2:
        Image.fromarray(atlas).save(sys.argv[2])


main()
