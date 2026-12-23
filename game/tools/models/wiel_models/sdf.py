"""Signed distance primitives. Every field maps an (N, 3) float array to N distances in meters.

Fields are plain callables, so models compose them with ordinary functions. Distances only need
to be accurate near the surface and must never overestimate by more than about 2x elsewhere,
because meshing skips blocks whose center is far from the surface.
"""

import numpy as np

_LATTICE = np.random.default_rng(7).random((32, 32, 32)).astype(np.float32)


def noise(p, freq=1.0, seed=0.0):
    """Smooth value noise in [-1, 1]. `freq` may be a scalar or a per-axis triple."""
    q = p * np.asarray(freq, np.float32) + np.float32(seed * 7.31 + 100.0)
    i = np.floor(q).astype(np.int32)
    f = q - i
    u = f * f * (3 - 2 * f)
    i0, i1 = i & 31, (i + 1) & 31
    x0, y0, z0 = i0.T
    x1, y1, z1 = i1.T
    ux, uy, uz = u.T
    a = _LATTICE[x0, y0, z0] * (1 - ux) + _LATTICE[x1, y0, z0] * ux
    b = _LATTICE[x0, y1, z0] * (1 - ux) + _LATTICE[x1, y1, z0] * ux
    c = _LATTICE[x0, y0, z1] * (1 - ux) + _LATTICE[x1, y0, z1] * ux
    d = _LATTICE[x0, y1, z1] * (1 - ux) + _LATTICE[x1, y1, z1] * ux
    return ((a * (1 - uy) + b * uy) * (1 - uz) + (c * (1 - uy) + d * uy) * uz) * 2 - 1


def fbm(p, freq=1.0, octaves=3, seed=0.0):
    total, amp, norm = 0.0, 1.0, 0.0
    freq = np.asarray(freq, np.float32)
    for k in range(octaves):
        total = total + noise(p, freq * 2.03**k, seed + k) * amp
        norm += amp
        amp *= 0.5
    return total / norm


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def bump(x, center, width):
    return np.exp(-(((x - center) / width) ** 2))


def smin(a, b, k):
    if k <= 0:
        return np.minimum(a, b)
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.minimum(a, b) - h * h * k * 0.25


def smax(a, b, k):
    return -smin(-a, -b, k)


def rotation(rx=0.0, ry=0.0, rz=0.0):
    """Rotation matrix applying X, then Y, then Z (radians)."""
    cx, sx, cy, sy, cz, sz = np.cos(rx), np.sin(rx), np.cos(ry), np.sin(ry), np.cos(rz), np.sin(rz)
    mx = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
    my = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
    mz = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    return (mz @ my @ mx).astype(np.float32)


def _local(p, c, rot):
    q = p - np.asarray(c, np.float32)
    if rot is None:
        return q
    return q @ (rot if isinstance(rot, np.ndarray) else rotation(*rot))


def ellipsoid(c, r, rot=None):
    r = np.asarray(r, np.float32)

    def f(p):
        q = _local(p, c, rot)
        k0 = np.linalg.norm(q / r, axis=1)
        k1 = np.linalg.norm(q / (r * r), axis=1)
        return np.where(k0 < 1e-4, -r.min(), k0 * (k0 - 1) / np.maximum(k1, 1e-6))

    return f


def box(c, size, radius=0.004, rot=None):
    """Rounded box; `size` is the full outer extent."""
    h = np.asarray(size, np.float32) * 0.5 - radius

    def f(p):
        q = np.abs(_local(p, c, rot)) - h
        return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(axis=1), 0) - radius

    return f


def cylinder(a, b, r, radius=0.002):
    """Capped cylinder from `a` to `b` with rounded edges."""
    a, b = np.asarray(a, np.float32), np.asarray(b, np.float32)
    length = np.linalg.norm(b - a)
    axis = (b - a) / length

    def f(p):
        q = p - (a + b) * 0.5
        y = q @ axis
        rad = np.linalg.norm(q - y[:, None] * axis, axis=1)
        dx, dy = rad - (r - radius), np.abs(y) - (length * 0.5 - radius)
        return np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) + np.minimum(np.maximum(dx, dy), 0) - radius

    return f


def tube(points, k=0.0, flat=None):
    """Polyline of round cones: `points` is a list of (x, y, z, radius)."""
    pts = np.asarray(points, np.float32)

    def f(p):
        out = None
        for s, e in zip(pts[:-1], pts[1:]):
            ab = e[:3] - s[:3]
            t = np.clip((p - s[:3]) @ ab / max(float(ab @ ab), 1e-12), 0, 1)
            d = np.linalg.norm(p - s[:3] - t[:, None] * ab, axis=1) - (s[3] + (e[3] - s[3]) * t)
            out = d if out is None else smin(out, d, k)
        return out

    return f


def strap(points, width, thick, side):
    """Flat webbing following a polyline; `side` is the direction of its width."""
    side = np.asarray(side, np.float32)
    side = side / np.linalg.norm(side)
    pts = np.asarray(points, np.float32)
    core = tube([(*q, thick * 0.5) for q in pts])

    def f(p):
        # Collapsing the width axis turns the round core into a ribbon.
        w = np.zeros(len(p), np.float32)
        best = np.full(len(p), np.inf, np.float32)
        for s, e in zip(pts[:-1], pts[1:]):
            ab = e - s
            t = np.clip((p - s) @ ab / max(float(ab @ ab), 1e-12), 0, 1)
            q = p - s - t[:, None] * ab
            d = np.linalg.norm(q, axis=1)
            near = d < best
            best = np.where(near, d, best)
            w = np.where(near, q @ side, w)
        return core(p - np.clip(w, -width * 0.5, width * 0.5)[:, None] * side)

    return f


def rings(table, cap=0.01, power=2.0):
    """Vertical loft: rows of (y, cx, cz, rx, rz) interpolated with a monotone cubic."""
    from scipy.interpolate import PchipInterpolator

    t = np.asarray(sorted(table), np.float64)
    curve = PchipInterpolator(t[:, 0], t[:, 1:])
    lo, hi = t[0, 0], t[-1, 0]

    def f(p):
        y = p[:, 1]
        cx, cz, rx, rz = curve(np.clip(y, lo, hi)).astype(np.float32).T
        x, z = p[:, 0] - cx, p[:, 2] - cz
        q = (np.abs(x / rx) ** power + np.abs(z / rz) ** power) ** (1 / power)
        r = np.hypot(x, z)
        side = np.where(q > 0.2, r * (1 - 1 / np.maximum(q, 0.2)), -np.minimum(rx, rz) * 0.8)
        return smax(side, np.maximum(lo - y, y - hi), cap)

    return f


def union(*fields, k=0.0):
    def f(p):
        out = fields[0](p)
        for g in fields[1:]:
            out = smin(out, g(p), k)
        return out

    return f


def subtract(a, b, k=0.0):
    return lambda p: smax(a(p), -b(p), k)


def intersect(a, b, k=0.0):
    return lambda p: smax(a(p), b(p), k)


def shell(f, thickness):
    return lambda p: np.abs(f(p)) - thickness * 0.5


def displace(f, amount):
    """Offsets the surface by `amount(p)`, evaluated only near the surface."""

    def g(p):
        d = f(p)
        near = np.abs(d) < 0.08
        if near.any():
            d = d.astype(np.float32, copy=True)
            d[near] -= amount(p[near])
        return d

    return g


def warp(f, transform):
    return lambda p: f(transform(p))


def mirror(f):
    """Symmetric copy across the X = 0 plane (model the +X side)."""

    def g(p):
        q = p.copy()
        q[:, 0] = np.abs(q[:, 0])
        return f(q)

    return g


def flip(f):
    return lambda p: f(p * np.array([-1, 1, 1], np.float32))


def moved(f, offset, rot=None):
    return lambda p: f(_local(p, offset, rot))
