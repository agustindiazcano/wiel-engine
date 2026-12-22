#!/usr/bin/env python3
"""Image-pair comparison (stdlib only): compare.py a.png b.png [diff_out.png]
Prints JSON: mean abs error (0-255), RMSE, PSNR, % pixels with max-channel diff > 8 and > 24, mean luminance of each."""
import sys, json, math
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from sheet import read_png, write_png

def lum(r, g, b): return 0.2126 * r + 0.7152 * g + 0.0722 * b

def compare(pa, pb, out=None):
    wa, ha, ra = read_png(pa); wb, hb, rb = read_png(pb)
    assert (wa, ha) == (wb, hb), 'size mismatch'
    n = wa * ha; sad = 0; sse = 0; c8 = 0; c24 = 0; la = 0; lb = 0; rows = []
    for y in range(ha):
        a = ra[y]; b = rb[y]; row = bytearray(wa * 4)
        for x in range(wa):
            o = x * 4; d = [abs(a[o + k] - b[o + k]) for k in range(3)]
            sad += sum(d); sse += sum(v * v for v in d); m = max(d)
            if m > 8: c8 += 1
            if m > 24: c24 += 1
            la += lum(a[o], a[o + 1], a[o + 2]); lb += lum(b[o], b[o + 1], b[o + 2])
            v = min(255, m * 4); row[o] = v; row[o + 1] = v; row[o + 2] = v; row[o + 3] = 255
        rows.append(bytes(row))
    if out: write_png(out, wa, ha, rows)
    mse = sse / (3 * n)
    return {'a': pa, 'b': pb, 'mae': round(sad / (3 * n), 3), 'rmse': round(math.sqrt(mse), 3), 'psnr_db': round(10 * math.log10(255 * 255 / mse), 2) if mse > 0 else None,
            'pct_diff_gt8': round(100 * c8 / n, 2), 'pct_diff_gt24': round(100 * c24 / n, 2), 'mean_luma_a': round(la / n, 2), 'mean_luma_b': round(lb / n, 2)}

if __name__ == '__main__':
    print(json.dumps(compare(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else None)))
