"""Static props. Footprints match the colliders in `src/game/world.rs`."""

import numpy as np

from .marine import srgb
from .mesh import Layer, Part, lathe
from .sdf import (
    box, bump, cylinder, displace, ellipsoid, fbm, noise, rings, rotation, smax, smin, smoothstep, tube, union,
)


class Prop:
    """Single-part model; `name` is the engine `MeshId`."""

    def __init__(self, name, layers, scale=(1, 1, 1), stl_tris=30_000, stl_cells=380):
        self._name, self._layers, self._scale = name, layers, scale
        self.STL_TRIS, self.STL_CELLS = stl_tris, stl_cells

    def parts(self):
        return [Part(self._name, self._layers(), grounded=True, scale=self._scale)]


def _mix(a, b, t):
    t = np.clip(t, 0, 1)[:, None]
    return a * (1 - t) + b * t


# ------------------------------------------------------------------------------------ barrel


def _barrel():
    """200 L steel drum in unit size (radius 0.5, height 1): rolled hoops, seamed chimes, bungs."""

    def drum(p):
        r, y = np.hypot(p[:, 0], p[:, 2]), p[:, 1]
        hoop = 0.026 * (bump(y, -0.165, 0.022) + bump(y, 0.165, 0.022))
        wall = smax(r - 0.474 - hoop, np.abs(y) - 0.474, 0.006)
        chime = np.hypot(np.maximum(np.abs(r - 0.482) - 0.007, 0), np.maximum(np.abs(np.abs(y) - 0.478) - 0.012, 0)) - 0.010
        seam = np.maximum(np.maximum(np.abs(p[:, 0]) - 0.008, np.abs(y) - 0.47), np.maximum(r - 0.4785 - hoop, 0.44 - r))
        lid = 0.006 * bump(r, 0.40, 0.014) * (np.abs(y) > 0.4)
        return smin(smin(wall - lid, chime, 0.006), np.where(p[:, 2] < 0, seam, 1.0), 0.006)

    dents = [((0.36, 0.02, 0.33), 0.17, 0.050), ((-0.47, -0.31, 0.10), 0.12, 0.034), ((0.10, 0.33, -0.48), 0.11, 0.028), ((-0.30, 0.42, 0.38), 0.09, 0.022)]

    def dent(p):
        return -sum(depth * np.exp(-(np.linalg.norm(p - np.array(c, np.float32), axis=1) / w) ** 2) for c, w, depth in dents) + 0.003 * fbm(p, 5, 2, 3.0)

    def paint(p, n):
        r, y = np.hypot(p[:, 0], p[:, 2]), p[:, 1]
        c = np.full((len(p), 3), 0.92, np.float32) * (1 + 0.10 * fbm(p, 3, 2, 1.0))[:, None]
        edge = bump(np.abs(y), 0.485, 0.028) + 0.7 * (bump(y, -0.165, 0.020) + bump(y, 0.165, 0.020)) * smoothstep(0.485, 0.497, r)
        rust = smoothstep(0.35, 0.75, 0.55 * edge + 0.9 * fbm(p, (7, 3, 7), 4, 5.0) + 0.45 * smoothstep(-0.15, -0.50, y))
        return _mix(c, srgb(0.55, 0.36, 0.24), rust * 0.9)

    bungs = union(
        cylinder((0.27, 0.46, 0.05), (0.27, 0.496, 0.05), 0.066, 0.006), cylinder((0.27, 0.48, 0.05), (0.27, 0.510, 0.05), 0.040, 0.005),
        cylinder((-0.28, 0.46, -0.06), (-0.28, 0.492, -0.06), 0.040, 0.005), box((-0.28, 0.494, -0.06), (0.046, 0.016, 0.013), 0.003, (0, 0.5, 0)))
    def topology():
        half = [(0.380, 0.480), (0.400, 0.486), (0.420, 0.480), (0.468, 0.476), (0.474, 0.494), (0.482, 0.500), (0.492, 0.498), (0.499, 0.488), (0.498, 0.470), (0.489, 0.458), (0.475, 0.450)]
        side = [(0.474, 0.33), (0.4745, 0.215)] + [(0.474 + 0.026 * np.exp(-(((y - 0.165) / 0.022) ** 2)), y) for y in (0.197, 0.180, 0.165, 0.150, 0.133)] + [(0.4745, 0.115), (0.474, 0.0)]
        top = half + side
        v, t = lathe([(r, -y) for r, y in top[:-1]] + top[::-1], 36)
        radial = v * (1, 0, 1)
        radial = radial / np.maximum(np.linalg.norm(radial, axis=1, keepdims=True), 1e-6)
        return (v + radial * (dent(v) * (np.hypot(v[:, 0], v[:, 2]) > 0.43))[:, None]).astype(np.float32), t

    return [
        Layer(displace(drum, dent), (-0.51,) * 3, (0.51,) * 3, "paint.drum", paint, 2700, 0.0060, topology=topology),
        Layer(bungs, (-0.33, 0.44, -0.11), (0.35, 0.52, 0.13), "gunmetal", (0.45, 0.45, 0.46), 260, 0.0040),
    ]


# ------------------------------------------------------------------------------------- crate


def _crate():
    """Field supply crate: sawn planks, battens, steel corners and rope handles. 1.40 x 1.20 m."""
    rng = np.random.default_rng(11)
    planks, battens, steel, ropes = [], [], [], []
    for side in range(4):
        yaw = side * np.pi / 2
        c, s = np.cos(yaw), np.sin(yaw)
        turn = lambda roll, yaw=yaw: rotation(0, yaw, 0) @ rotation(0, 0, roll)
        at = lambda x, y, z, c=c, s=s: (c * x + s * z, y, -s * x + c * z)
        for k in range(6):
            j = rng.random(4)
            planks.append(box(at((j[0] - 0.5) * 0.014, 0.186 + k * 0.172, 0.640 + j[1] * 0.007), (1.292 - j[2] * 0.014, 0.160, 0.030), 0.006, turn((j[3] - 0.5) * 0.012)))
        for y in (0.112, 1.090):
            battens.append(box(at(0, y, 0.673), (1.376, 0.124, 0.038), 0.008, (0, yaw, 0)))
        for x in (-0.622, 0.622):
            battens.append(box(at(x, 0.60, 0.672), (0.124, 0.860, 0.036), 0.008, (0, yaw, 0)))
        battens.append(box(at(0, 0.60, 0.668), (1.400, 0.104, 0.028), 0.007, turn(0.655 if side % 2 else -0.655)))
        for y in (0.112, 1.090):
            for x in (-0.628, 0.628):
                steel.append(box(at(x, y, 0.692), (0.130, 0.112, 0.010), 0.003, (0, yaw, 0)))
                for dx, dy in ((-0.036, 0.030), (0.036, -0.030)):
                    steel.append(ellipsoid(at(x + dx, y + dy, 0.698), (0.013, 0.013, 0.013)))
        if side % 2:
            ropes.append(tube([(*at(x, y, z), 0.016) for x, y, z in ((-0.190, 0.850, 0.690), (-0.165, 0.775, 0.728), (0, 0.735, 0.748), (0.165, 0.775, 0.728), (0.190, 0.850, 0.690))], k=0.03))
            for x in (-0.190, 0.190):
                ropes.append(ellipsoid(at(x, 0.862, 0.692), (0.030, 0.026, 0.030)))
    for k in range(7):
        j = rng.random(3)
        planks.append(box(((k - 3) * 0.194, 1.166 + j[0] * 0.006, (j[1] - 0.5) * 0.012), (0.182, 0.032, 1.360 - j[2] * 0.016), 0.006))
    for z in (-0.44, 0.44):
        battens.append(box((0, 1.190, z), (1.33, 0.026, 0.105), 0.007))
        # Forklift skids: the crate rests on these.
        battens.append(box((0, 0.030, z), (1.30, 0.060, 0.115), 0.006))

    core = box((0, 0.60, 0), (1.262, 1.09, 1.262), 0.01)

    def weathered(field, seed):
        def chips(p):
            return 0.0030 * fbm(p, 16, 2, seed) - 0.0100 * smoothstep(0.62, 0.80, noise(p, 9, seed + 3))

        return displace(field, chips)


    def wood(base, seed):
        base = np.asarray(base, np.float32)

        def f(p, n):
            board = 0.5 + 0.5 * noise(np.floor(p / 0.174 + 0.42) * 1.7, 1.0, seed)
            stain = smoothstep(0.10, 0.55, fbm(p, 4, 3, seed + 1))
            c = base * (0.80 + 0.38 * board)[:, None]
            return _mix(c, base * 0.45, 0.7 * stain + 0.5 * smoothstep(0.22, 0.02, p[:, 1]))

        return f

    lay = lambda f, mat, col, tris, res: Layer(f, (-0.78, 0.0, -0.78), (0.78, 1.24, 0.78), mat, col, tris, res)
    return [
        lay(weathered(union(*planks), 2.0), "wood", wood(srgb(0.70, 0.60, 0.46), 3.0), 1900, 0.0080),
        lay(weathered(union(*battens), 6.0), "wood", wood(srgb(0.63, 0.53, 0.39), 8.0), 1300, 0.0080),
        lay(union(*steel), "paint", srgb(0.36, 0.37, 0.27), 700, 0.0060),
        lay(displace(union(*ropes), lambda p: 0.0022 * np.sin(p[:, 0] * 190 + p[:, 1] * 260 + p[:, 2] * 190)), "cloth", srgb(0.60, 0.53, 0.40), 360, 0.0060),
        lay(core, "wood", srgb(0.70, 0.60, 0.46) * 0.35, 12, 0.0200),
    ]


# ---------------------------------------------------------------------------------- sandbags


def _sandbags():
    """Four staggered courses of filled burlap bags that sag into each other."""
    rng = np.random.default_rng(5)
    bags, tones = [], []
    for row, (count, width) in enumerate(((4, 0.600), (4, 0.585), (4, 0.575), (3, 0.590))):
        for depth in (-1, 1) if row < 3 else (0,):
            for k in range(count):
                j = rng.random(5)
                x = (k - (count - 1) / 2) * width + (0.12 if (row + (depth > 0)) % 2 else -0.12) + (j[0] - 0.5) * 0.04
                z = depth * (0.178 - row * 0.010) + (j[1] - 0.5) * 0.03
                bags.append(((x, 0.122 + row * 0.228, z), ((j[2] - 0.5) * 0.08, (j[3] - 0.5) * 0.20, (j[4] - 0.5) * 0.07)))
                tones.append(0.80 + 0.34 * rng.random())

    def bag(c, rot, seed):
        m, c = rotation(*rot), np.asarray(c, np.float32)

        def f(p):
            q = (p - c) @ m
            bound = np.linalg.norm(np.maximum(np.abs(q) - (0.33, 0.14, 0.21), 0), axis=1)
            out = bound + 0.02
            near = bound < 0.08
            if near.any():
                a = q[near]
                x = np.abs(a[:, 0])
                end = smoothstep(0.20, 0.315, x)
                h, w = 0.126 * (1 - 0.62 * end), 0.192 * (1 - 0.14 * end)
                r = ((np.abs(a[:, 1]) / h) ** 2.6 + (np.abs(a[:, 2]) / w) ** 2.6 + (x / 0.318) ** 7) ** (1 / 2.6)
                d = (r - 1) * h * 0.85
                gather = 0.0050 * np.sin(a[:, 2] * 150 + seed) * end
                sag = 0.012 * fbm(a + seed, 7, 2, 1.0) + 0.0040 * fbm(a + seed, 24, 2, 2.0)
                d = d - gather - sag
                # Folded and stitched mouth on one end.
                mouth = box((0.318, 0, 0), (0.050, 0.030, 0.290), 0.010, (0, 0, -0.25))(a) - 0.003 * np.sin(a[:, 2] * 210)
                out[near] = smin(d, mouth, 0.020)
            return out

        return f

    fields = [bag(c, rot, i * 1.7) for i, (c, rot) in enumerate(bags)]

    def pile(p):
        # Soft contact: each bag flattens where it meets its neighbors.
        d = np.stack([f(p) for f in fields])
        first = d.min(0)
        d[d.argmin(0), np.arange(d.shape[1])] = 9
        gap = np.maximum(d.min(0) - first, 0)
        return np.maximum(first + 0.012 * np.exp(-((gap / 0.010) ** 2)), -p[:, 1])

    centers = np.array([c for c, _ in bags], np.float32)

    def burlap(p, n):
        idx = np.linalg.norm((p[:, None] - centers) / (0.33, 0.13, 0.20), axis=2).argmin(1)
        c = srgb(0.62, 0.55, 0.41) * np.asarray(tones, np.float32)[idx][:, None]
        damp = smoothstep(0.30, 0.0, p[:, 1]) * 0.55 + 0.35 * smoothstep(0.1, 0.6, fbm(p, 4, 3, 4.0))
        return _mix(c, srgb(0.36, 0.30, 0.21), damp)

    return [Layer(pile, (-1.42, 0.0, -0.46), (1.42, 1.0, 0.46), "cloth", burlap, 4600, 0.0100)]


# ---------------------------------------------------------------------------------- brood pod


def _pod():
    """Hive brood pod modeled on mantis egg cases: stacked foam-like ribs around a leaning core."""

    def axis(p):
        q = p.copy()
        t = np.clip(p[:, 1], 0, 1)
        q[:, 0] -= 0.07 * t * t
        q[:, 2] -= 0.05 * np.sin(t * 2.2)
        return q

    body = rings([
        (-0.05, 0, 0, 0.300, 0.280), (0.10, 0, 0, 0.350, 0.315), (0.30, 0, 0, 0.385, 0.345), (0.50, 0, 0, 0.360, 0.322),
        (0.70, 0, 0, 0.290, 0.260), (0.86, 0, 0, 0.196, 0.180), (0.97, 0, 0, 0.090, 0.085),
    ], cap=0.05)

    def relief(p):
        q = axis(p)
        a = np.arctan2(q[:, 2], q[:, 0])
        y = q[:, 1] + 0.022 * np.sin(a * 2 + 0.7) + 0.020 * noise(p, 5, 2.0)
        ribs = 0.5 - 0.5 * np.cos(y * 2 * np.pi / 0.105)
        cells = np.abs(np.sin(a * 9 + 2.2 * np.floor(y / 0.105)))
        # Zipper-like hatching ridge down the front.
        d = np.abs((a - np.pi / 2 + np.pi) % (2 * np.pi) - np.pi)
        ridge = np.exp(-((d / 0.20) ** 2)) * smoothstep(0.10, 0.25, q[:, 1])
        slit = np.exp(-((d / 0.035) ** 2)) * smoothstep(0.16, 0.30, q[:, 1])
        return 0.036 * ribs - 0.010 * cells * ribs + 0.050 * ridge * (0.55 + 0.45 * ribs) - 0.060 * slit + 0.014 * fbm(p, 8, 3, 3.0)

    egg = displace(lambda p: body(axis(p)), relief)
    rng = np.random.default_rng(3)
    roots = []
    for k in range(9):
        a = k / 9 * 2 * np.pi + rng.random() * 0.4
        path = []
        for t in np.linspace(0, 1, 6):
            b = a + 0.5 * np.sin(t * 3 + k) * (1 - t)
            r = 0.40 * (1 - 0.5 * max(t - 0.45, 0) ** 1.5) + 0.20 * (1 - t) ** 4
            path.append((np.cos(b) * r * 0.97, 0.015 + t * (0.34 + 0.24 * rng.random()), np.sin(b) * r * 0.89, 0.034 * (1 - t) + 0.008))
        roots.append(tube(path, k=0.02))
    webbing = displace(union(*roots, k=0.045), lambda p: 0.006 * fbm(p, 18, 2, 4.0))
    ground = lambda f: (lambda p: smax(f(p), -p[:, 1], 0.004))

    def husk(p, n):
        q = axis(p)
        a = np.arctan2(q[:, 2], q[:, 0])
        d = np.abs((a - np.pi / 2 + np.pi) % (2 * np.pi) - np.pi)
        c = _mix(np.tile(srgb(0.40, 0.33, 0.24), (len(p), 1)), srgb(0.72, 0.60, 0.42), smoothstep(0.05, 0.85, q[:, 1]) + 0.3 * fbm(p, 9, 3, 1.0))
        return _mix(c, srgb(0.62, 0.26, 0.16), 0.85 * np.exp(-((d / 0.07) ** 2)) * smoothstep(0.16, 0.30, q[:, 1]))

    lo, hi = (-0.64, 0.0, -0.60), (0.64, 1.10, 0.60)
    return [
        Layer(ground(egg), (-0.50, 0.0, -0.46), (0.56, 1.10, 0.52), "skin", husk, 2600, 0.0070),
        Layer(ground(webbing), lo, (0.64, 0.75, 0.60), "resin", srgb(0.38, 0.33, 0.25), 700, 0.0070),
    ]


# ------------------------------------------------------------------------------------- rock


def _rock():
    """Fractured boulder: an ellipsoid cut by joint planes, then weathered."""
    rng = np.random.default_rng(21)
    dirs = rng.normal(size=(15, 3))
    dirs = (dirs / np.linalg.norm(dirs, axis=1, keepdims=True)).astype(np.float32)
    dist = 0.36 + 0.11 * rng.random(15)
    base = ellipsoid((0, 0.24, 0), (0.60, 0.42, 0.50))

    def f(p):
        d = base(p)
        q = p - np.array([0, 0.22, 0], np.float32)
        for n, r in zip(dirs, dist):
            stretch = n * np.array([1.18, 0.80, 1.0], np.float32)
            d = smax(d, q @ stretch - r, 0.020)
        strata = 0.012 * smoothstep(0.3, 0.7, np.sin(p[:, 1] * 52 + 4 * noise(p, 4, 2.0)))
        return np.maximum(d - 0.022 * fbm(p, 9, 4, 1.0) + strata, -p[:, 1])

    def color(p, n):
        c = np.full((len(p), 3), 0.72, np.float32) * (1 + 0.25 * fbm(p, 5, 3, 1.0))[:, None]
        return _mix(c, np.array([0.55, 0.58, 0.36], np.float32), 0.6 * smoothstep(0.35, 0.85, n[:, 1]) * smoothstep(-0.05, 0.35, fbm(p, 6, 3, 9.0)))

    return [Layer(f, (-0.62, 0.0, -0.54), (0.62, 0.68, 0.54), "rock.gray", color, 1200, 0.0080)]


MODELS = {
    "barrel": Prop("Barrel", _barrel, scale=(0.60, 0.88, 0.60)),
    "crate": Prop("Crate", _crate, stl_cells=250),
    "sandbags": Prop("Sandbag", _sandbags),
    "brood_pod": Prop("AlienEgg", _pod),
    "rock": Prop("Rock", _rock, stl_tris=20_000),
}
