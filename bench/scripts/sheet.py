#!/usr/bin/env python3
"""Contact sheet: sheet.py out.png in1.png in2.png ... (cols=3). Pure stdlib."""
import zlib, struct, sys
def read_png(p):
    d = open(p, 'rb').read(); i = 8; idat = b''; w = h = 0
    while i < len(d):
        l = struct.unpack('>I', d[i:i+4])[0]; t = d[i+4:i+8]; b = d[i+8:i+8+l]; i += 12 + l
        if t == b'IHDR': w, h = struct.unpack('>II', b[:8])
        if t == b'IDAT': idat += b
    raw = zlib.decompress(idat); bpp = 4; stride = w * bpp; rows = []; prev = bytearray(stride)
    pos = 0
    for y in range(h):
        f = raw[pos]; line = bytearray(raw[pos+1:pos+1+stride]); pos += 1 + stride
        for x in range(stride):
            a = line[x-bpp] if x >= bpp else 0; b = prev[x]; c = prev[x-bpp] if x >= bpp else 0
            if f == 1: line[x] = (line[x] + a) & 255
            elif f == 2: line[x] = (line[x] + b) & 255
            elif f == 3: line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                pr = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                line[x] = (line[x] + pr) & 255
        rows.append(bytes(line)); prev = line
    return w, h, rows
def write_png(p, w, h, rows):
    raw = b''.join(b'\0' + r for r in rows)
    def ch(t, b): c = struct.pack('>I', len(b)) + t + b; return c + struct.pack('>I', zlib.crc32(t + b) & 0xffffffff)
    open(p, 'wb').write(b'\x89PNG\r\n\x1a\n' + ch(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)) + ch(b'IDAT', zlib.compress(raw)) + ch(b'IEND', b''))
if __name__ == "__main__":
    out, fs = sys.argv[1], sys.argv[2:]
    ims = [read_png(f) for f in fs]; w, h = ims[0][:2]; cols = 3; rows = (len(ims) + cols - 1) // cols
    o = [b''] * (h * rows)
    for k, (iw, ih, r) in enumerate(ims):
        for y in range(h): o[(k // cols) * h + y] += r[y]
    for k in range(len(ims), rows * cols):
        for y in range(h): o[(k // cols) * h + y] += b'\0' * (w * 4)
    write_png(out, w * cols, h * rows, o)
