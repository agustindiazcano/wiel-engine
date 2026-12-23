"""Infantry marine: combat uniform, plate carrier, pack and helmet. An original generic design.

Eight rigid parts that match the skeleton in `src/game/models/soldier.rs`; lengths, pivots and
palm contact points must not move. +Z forward, +Y up, anatomical right = -X. The marine carries
utility pouches only: no weapons, magazines or grenades are modeled here.
"""

import numpy as np

from .mesh import Layer, Part
from .sdf import (
    box, bump, cylinder, displace, ellipsoid, fbm, mirror, moved, noise, rings, smax, smin, smoothstep, strap, subtract,
    tube, union,
)

UPPER_ARM, FOREARM, PALM = 0.29, 0.26, 0.07
THIGH, SHIN, BOOT = 0.42, 0.41, 0.09


def srgb(r, g, b):
    return np.array([r, g, b], np.float32) ** 2.2


CLOTH = srgb(0.47, 0.47, 0.36)
VEST = srgb(0.43, 0.39, 0.29)
WEB = srgb(0.33, 0.30, 0.22)
BLACK = srgb(0.16, 0.16, 0.17)
LEATHER = srgb(0.42, 0.33, 0.23)
GLOVE = srgb(0.30, 0.28, 0.23)


def worn(base, dirt=0.18, scale=9.0):
    """Base color with low-frequency grime so large panels are not uniform."""
    base = np.asarray(base, np.float32)

    def f(p, n):
        k = 1.0 + dirt * fbm(p, scale, 3, 4.0) + dirt * 0.5 * n[:, 1]
        return base * k[:, None]

    return f


def folds(p, amp, seed, around=26.0, along=34.0, diag=0.9):
    """Fabric creases: sharp-crested ridges running diagonally around a limb."""
    q = p.copy()
    q[:, 1] += diag * p[:, 0] + 0.35 * diag * p[:, 2]
    w = q + 0.020 * np.stack([noise(p, 13, seed + k) for k in range(3)], 1)
    ridge = 1 - np.sqrt(noise(w, (around * 0.50, along * 0.85, around * 0.50), seed) ** 2 + 0.012)
    soft = fbm(p, 11, 2, seed + 5)
    return amp * ((ridge**2 - 0.42) * 1.35 + soft * 0.9)


# ------------------------------------------------------------------------------------- torso


def _uniform():
    trunk = rings([
        (-0.135, 0, -0.005, 0.125, 0.105), (-0.06, 0, -0.008, 0.172, 0.130), (0.03, 0, -0.004, 0.166, 0.122),
        (0.14, 0, 0.004, 0.158, 0.114), (0.26, 0, 0.006, 0.176, 0.124), (0.37, 0, 0.0, 0.192, 0.122),
        (0.44, 0, -0.008, 0.170, 0.102), (0.50, 0, -0.012, 0.098, 0.078), (0.545, 0, -0.008, 0.070, 0.070),
    ], cap=0.03, power=2.2)
    shoulder = mirror(union(
        tube([(0.05, 0.480, -0.012, 0.050), (0.145, 0.440, -0.008, 0.066), (0.190, 0.412, -0.005, 0.066)], k=0.04),
        ellipsoid((0.085, 0.36, 0.070), (0.095, 0.085, 0.060)), k=0.05))
    collar = rings([(0.505, 0, -0.008, 0.088, 0.084), (0.545, 0, 0.002, 0.075, 0.076), (0.578, 0, 0.004, 0.077, 0.079)], cap=0.008)
    hole = rings([(0.55, 0, 0.004, 0.058, 0.060), (0.60, 0, 0.006, 0.064, 0.067)], cap=0.004)
    f = subtract(union(union(trunk, shoulder, k=0.05), collar, k=0.012), hole, k=0.006)
    return displace(f, lambda p: folds(p, 0.0050, 1.0) * smoothstep(0.52, 0.44, p[:, 1]))


def _curved_plate(cz, sign, h, y0):
    """Plate bag bent around the chest, with the upper corners cut for the shoulders."""
    core = box((0, 0, 0), (0.285, h, 0.050), 0.020)

    def f(p):
        q = p - np.array([0, y0, cz], np.float32)
        q[:, 2] = q[:, 2] * sign + q[:, 0] ** 2 * 1.35
        d = core(q)
        cut = (np.abs(q[:, 0]) * 0.80 + q[:, 1] * 0.60) - (h * 0.30 + 0.078)
        seam = np.minimum(np.abs(np.abs(q[:, 0]) - 0.118), np.abs(q[:, 1] + h * 0.40))
        return smax(d, cut, 0.02) + 0.0022 * np.exp(-((seam / 0.003) ** 2))

    return displace(f, lambda p: 0.0022 * fbm(p, 24, 2, 9.0))


def _pouch(c, size, yaw, flap=0.36):
    """Utility pouch with an overlapping flap and a stitched, slightly stuffed body."""
    w, h, d = size
    body = box((0, 0, 0), (w, h, d), min(size) * 0.26)
    lid = box((0, h * (0.5 - flap * 0.5) + 0.003, 0.004), (w + 0.007, h * flap, d + 0.006), min(size) * 0.24)
    tab = box((0, h * (0.42 - flap), d * 0.5 + 0.003), (w * 0.30, h * 0.24, 0.007), 0.003)

    def f(p):
        bulge = 0.10 * w * bump(p[:, 1], -h * 0.12, h * 0.45) * bump(p[:, 0], 0, w * 0.4)
        return smin(smin(body(p) - bulge * 0.5, lid(p), 0.002), tab(p), 0.001)

    return moved(displace(f, lambda p: 0.0016 * fbm(p + c[0], 40, 2, 3.0)), c, (0, yaw, 0))


def _carrier():
    front, back = _curved_plate(0.146, 1, 0.335, 0.285), _curved_plate(-0.138, -1, 0.345, 0.290)
    wrap = rings([(0.120, 0, 0.004, 0.174, 0.132), (0.200, 0, 0.006, 0.186, 0.141), (0.285, 0, 0.006, 0.194, 0.143)], cap=0.012, power=2.4)
    straps = mirror(strap([(0.092, 0.415, 0.150), (0.102, 0.480, 0.112), (0.108, 0.530, 0.020), (0.106, 0.515, -0.070), (0.092, 0.430, -0.148)], 0.062, 0.022, (1, -0.15, 0)))
    return union(front, back, wrap, straps, k=0.010)


def _webbing():
    rows = []
    for k in range(3):
        y = 0.385 - k * 0.036
        for sign, z in ((1, 0.174), (-1, -0.166)):
            def row(p, y=y, sign=sign, z=z):
                q = p - np.array([0, y, z], np.float32)
                q[:, 2] = q[:, 2] * sign + q[:, 0] ** 2 * 1.35
                # Bar tacks every 38 mm press the webbing into the carrier.
                tack = 0.0025 * bump((q[:, 0] + 0.019) % 0.038 - 0.019, 0, 0.0035)
                return box((0, 0, 0), (0.205, 0.021, 0.0095), 0.0035)(q) + tack
            rows.append(row)
    belt = rings([(-0.052, 0, -0.004, 0.187, 0.143), (0.004, 0, -0.003, 0.184, 0.140)], cap=0.004, power=2.2)
    pack = [strap([(x, 0.455, -0.236), (x, 0.40, -0.322), (x, 0.17, -0.322), (x, 0.13, -0.250)], 0.020, 0.006, (1, 0, 0)) for x in (-0.075, 0.075)]
    haul = tube([(-0.035, 0.470, -0.175, 0.006), (-0.028, 0.505, -0.185, 0.007), (0.028, 0.505, -0.185, 0.007), (0.035, 0.470, -0.175, 0.006)], k=0.006)
    roll = [cylinder((x - 0.011, 0.075, -0.222), (x + 0.011, 0.075, -0.222), 0.0605, 0.003) for x in (-0.095, 0.095)]
    return union(*rows, belt, *pack, haul, *roll)


def _pouches():
    front = [_pouch((x, 0.182, 0.196 - x * x * 1.6), (0.082, 0.128, 0.046), x * 2.2) for x in (-0.090, 0.0, 0.090)]
    return union(
        *front,
        _pouch((0.186, 0.215, 0.062), (0.066, 0.135, 0.070), 1.15),
        _pouch((-0.188, 0.215, 0.058), (0.090, 0.120, 0.058), -1.20, 0.30),
        _pouch((0.176, -0.075, -0.060), (0.095, 0.125, 0.055), 1.75, 0.30),
        _pouch((-0.172, -0.080, 0.050), (0.080, 0.120, 0.050), -1.15, 0.34),
        _pouch((-0.090, -0.070, -0.146), (0.110, 0.115, 0.050), 3.5, 0.32),
    )


def _pack():
    bag = box((0, 0.300, -0.232), (0.270, 0.345, 0.125), 0.045)
    lid = box((0, 0.432, -0.238), (0.282, 0.100, 0.142), 0.040, (0.18, 0, 0))
    pocket = box((0, 0.232, -0.300), (0.200, 0.155, 0.055), 0.022)
    sides = mirror(box((0.143, 0.235, -0.232), (0.050, 0.180, 0.085), 0.020))
    f = union(union(bag, pocket, sides, k=0.012), lid, k=0.004)

    def soft(p):
        pinch = -0.007 * bump(np.abs(p[:, 0]), 0.075, 0.014) * smoothstep(-0.27, -0.29, p[:, 2])
        zipper = -0.0025 * bump(p[:, 1], 0.285, 0.004) * smoothstep(-0.29, -0.31, p[:, 2])
        return 0.0060 * fbm(p, 14, 3, 2.0) + pinch + zipper

    return displace(f, soft)


def _bedroll():
    spiral = lambda p: 0.0025 * np.sin(np.hypot(p[:, 1] - 0.075, p[:, 2] + 0.222) * 700) * smoothstep(0.150, 0.158, np.abs(p[:, 0]))
    return displace(cylinder((-0.160, 0.075, -0.222), (0.160, 0.075, -0.222), 0.056, 0.012), lambda p: spiral(p) + 0.0035 * fbm(p, (9, 30, 30), 2, 6.0))


def _torso_hard():
    buckles = mirror(box((0.093, 0.428, 0.163), (0.050, 0.034, 0.016), 0.005, (0.35, 0, 0)))
    clip = box((0, -0.024, 0.142), (0.062, 0.042, 0.016), 0.005)
    radio = union(box((0.180, 0.318, 0.064), (0.050, 0.095, 0.034), 0.007, (0, 1.15, 0)), cylinder((0.176, 0.355, 0.056), (0.176, 0.388, 0.056), 0.008), k=0.002)
    whip = tube([(0.184, 0.350, 0.046, 0.0050), (0.190, 0.48, 0.010, 0.0042), (0.198, 0.62, -0.022, 0.0036), (0.206, 0.74, -0.050, 0.0032)])
    cable = tube([(0.158, 0.36, 0.090, 0.0042), (0.128, 0.41, 0.150, 0.0042), (0.098, 0.47, 0.142, 0.0042), (0.086, 0.535, 0.075, 0.0042)], k=0.01)
    talk = box((0.128, 0.366, 0.166), (0.032, 0.050, 0.020), 0.006, (0, 0.35, 0))
    return union(buckles, clip, radio, whip, cable, talk)


def body():
    return Part("HumanoidBody", [
        Layer(_uniform(), (-0.29, -0.16, -0.17), (0.29, 0.60, 0.17), "camo", CLOTH, 1900, 0.0040),
        Layer(_carrier(), (-0.24, 0.08, -0.20), (0.24, 0.57, 0.21), "cloth", worn(VEST), 1500, 0.0032),
        Layer(_webbing(), (-0.22, -0.08, -0.36), (0.22, 0.54, 0.20), "cloth", worn(WEB), 1700, 0.0024),
        Layer(_pouches(), (-0.26, -0.16, -0.21), (0.27, 0.31, 0.25), "cloth", worn(VEST * 0.92), 1700, 0.0030),
        Layer(_pack(), (-0.19, 0.10, -0.35), (0.19, 0.51, -0.14), "cloth", worn(VEST * 1.05), 1100, 0.0040),
        Layer(_bedroll(), (-0.18, 0.00, -0.29), (0.18, 0.15, -0.15), "camo", CLOTH, 320, 0.0036),
        Layer(_torso_hard(), (-0.13, -0.06, -0.07), (0.23, 0.76, 0.19), "plain", BLACK, 700, 0.0022),
    ], offset=(0, 0.92, 0))


# -------------------------------------------------------------------------------------- head


def _skull():
    f = union(
        ellipsoid((0, 0.152, -0.008), (0.076, 0.092, 0.096)),
        ellipsoid((0, 0.092, 0.024), (0.060, 0.056, 0.068)),
        ellipsoid((0, 0.056, 0.058), (0.028, 0.020, 0.026)), k=0.045)
    cheek = mirror(ellipsoid((0.044, 0.112, 0.062), (0.022, 0.015, 0.024), (0, 0.5, 0.35)))
    brow = tube([(-0.044, 0.158, 0.068, 0.012), (0, 0.156, 0.086, 0.012), (0.044, 0.158, 0.068, 0.012)], k=0.01)
    nose = union(tube([(0, 0.146, 0.086, 0.008), (0, 0.115, 0.104, 0.011)]), mirror(ellipsoid((0.010, 0.111, 0.096), (0.009, 0.008, 0.010))), k=0.008)
    f = union(union(f, cheek, brow, k=0.022), nose, k=0.012)
    neck = tube([(0, -0.03, -0.018, 0.064), (0, 0.085, -0.020, 0.062)])
    ear = mirror(subtract(ellipsoid((0.077, 0.122, -0.008), (0.010, 0.030, 0.019), (0.2, 0.35, 0)), ellipsoid((0.086, 0.124, -0.004), (0.007, 0.018, 0.010)), k=0.004))
    return union(f, neck, ear, k=0.014)


def _balaclava():
    head = _skull()

    def f(p):
        d = head(p) - 0.0048
        # Opening from the nose bridge to the brow; the fabric rides over the nose.
        y0 = 0.114 + 0.012 * bump(p[:, 0], 0, 0.020)
        window = np.maximum.reduce([y0 - p[:, 1], p[:, 1] - 0.240, np.abs(p[:, 0]) - 0.066, 0.005 - p[:, 2]])
        d = smax(d, -window, 0.008)
        y = p[:, 1]
        ring = 0.0040 * np.sin(y * 260 + 3 * noise(p, 20, 2.0)) * smoothstep(0.050, 0.015, y)
        ring += 0.0026 * folds(p, 1.0, 3.0, 30, 46)
        return d - ring * smoothstep(0.13, 0.09, y) * (np.abs(d) < 0.05)

    skirt = rings([(-0.040, 0, -0.012, 0.086, 0.088), (-0.010, 0, -0.012, 0.079, 0.083), (0.030, 0, -0.012, 0.072, 0.078)], cap=0.008)
    return union(f, displace(skirt, lambda p: 0.0050 * np.sin(p[:, 1] * 230 + 4 * noise(p, 18, 5.0))), k=0.015)


def _skin_color(p, n):
    c = np.tile(srgb(0.72, 0.56, 0.47), (len(p), 1))
    socket = bump(np.abs(p[:, 0]), 0.032, 0.020) * bump(p[:, 1], 0.138, 0.014)
    flush = bump(np.abs(p[:, 0]), 0.046, 0.020) * bump(p[:, 1], 0.115, 0.018)
    c = c * (1 - 0.35 * socket[:, None]) + srgb(0.70, 0.42, 0.36) * (0.18 * flush[:, None])
    return c * (1 + 0.10 * fbm(p, 40, 2, 1.0))[:, None]


def _goggle_shape(grow, z0, z1):
    """Single wide lens bent around the face with a nose relief."""
    def f(p):
        q = p.copy()
        q[:, 2] += p[:, 0] ** 2 * 4.8
        d = box((0, 0.139, (z0 + z1) / 2), (0.142 + grow, 0.056 + grow, z1 - z0), 0.010)(q)
        nose = np.hypot(q[:, 0] / 1.05, q[:, 1] - 0.098) - (0.022 - grow * 0.5)
        return smax(d, -nose, 0.010)

    return f


def face():
    frame = subtract(_goggle_shape(0.014, 0.076, 0.118), _goggle_shape(-0.004, 0.100, 0.150), k=0.002)
    band = rings([(0.126, 0, -0.004, 0.0865, 0.1030), (0.154, 0, -0.004, 0.0865, 0.1030)], cap=0.003)
    band = subtract(band, box((0, 0.14, 0.12), (0.150, 0.1, 0.12), 0.01))
    return Part("HumanoidFace", [
        Layer(_skull(), (-0.10, 0.06, -0.12), (0.10, 0.25, 0.13), "skin", _skin_color, 700, 0.0026),
        Layer(_balaclava(), (-0.10, -0.06, -0.12), (0.10, 0.26, 0.13), "cloth", worn(srgb(0.36, 0.35, 0.28)), 900, 0.0026),
        Layer(union(frame, band), (-0.11, 0.09, -0.12), (0.11, 0.19, 0.14), "plain", BLACK, 620, 0.0020),
        Layer(_goggle_shape(0.0, 0.090, 0.110), (-0.08, 0.09, 0.04), (0.08, 0.18, 0.12), "gunmetal", srgb(0.20, 0.19, 0.17), 260, 0.0024),
    ], offset=(0, 1.485, 0.010))


def _helmet_shell():
    c = np.array([0, 0.150, -0.012], np.float32)
    outer = lambda p: ellipsoid(c, (0.119, 0.143, 0.139))(p)
    inner = ellipsoid(c, (0.106, 0.130, 0.126))

    def f(p):
        # High cut over the ears, brim at the brow, low nape.
        z = p[:, 2] - c[2]
        rim = 0.168 + 0.018 * bump(z, 0.0, 0.050) - 0.074 * smoothstep(-0.035, -0.115, z) + 0.006 * smoothstep(0.06, 0.12, z)
        d = smax(smax(outer(p), rim - p[:, 1], 0.006), -inner(p), 0.004)
        lip = np.abs(p[:, 1] - rim - 0.004) - 0.005
        d = np.minimum(d, smax(smax(outer(p) - 0.003, lip, 0.003), -inner(p), 0.003))
        return d

    def cover(p):
        seam = np.minimum(np.abs(np.abs(p[:, 0]) - 0.046), np.abs(p[:, 2] + 0.03 + 9 * np.minimum(p[:, 0] ** 2, 0.01)))
        return 0.0030 * fbm(p, 26, 2, 8.0) - 0.0022 * np.exp(-((seam / 0.0030) ** 2))

    return displace(f, cover)


def helmet():
    rails = mirror(union(
        box((0.1135, 0.203, -0.012), (0.012, 0.022, 0.110), 0.004, (0, 0, 0.30)),
        box((0.1165, 0.203, 0.020), (0.012, 0.030, 0.018), 0.003, (0, 0, 0.30)),
        box((0.1165, 0.203, -0.046), (0.012, 0.030, 0.018), 0.003, (0, 0, 0.30)), k=0.003))
    shroud = union(
        box((0, 0.222, 0.114), (0.046, 0.058, 0.018), 0.005, (-0.55, 0, 0)),
        box((0, 0.226, 0.122), (0.026, 0.034, 0.014), 0.004, (-0.55, 0, 0)), k=0.003)
    cups = mirror(union(
        ellipsoid((0.097, 0.120, -0.010), (0.025, 0.043, 0.034)),
        box((0.113, 0.120, -0.010), (0.020, 0.058, 0.044), 0.009),
        tube([(0.116, 0.140, -0.010, 0.0055), (0.118, 0.175, -0.012, 0.0055), (0.112, 0.200, -0.012, 0.0055)], k=0.004), k=0.005))
    mic = tube([(0.112, 0.100, 0.006, 0.0042), (0.098, 0.082, 0.060, 0.0036), (0.060, 0.072, 0.104, 0.0036), (0.034, 0.071, 0.112, 0.0085)], k=0.004)
    lamp = union(box((-0.122, 0.226, 0.030), (0.018, 0.024, 0.052), 0.006, (0, 0, -0.35)), cylinder((-0.122, 0.226, 0.050), (-0.122, 0.226, 0.064), 0.0095), k=0.003)
    beacon = box((0, 0.272, -0.078), (0.030, 0.018, 0.044), 0.007, (-0.62, 0, 0))
    chin = mirror(strap([(0.094, 0.172, 0.040), (0.082, 0.105, 0.046), (0.052, 0.046, 0.062), (0.0, 0.034, 0.086)], 0.017, 0.006, (0.1, 0.35, 1)))
    nape = mirror(strap([(0.094, 0.160, -0.050), (0.080, 0.100, -0.030), (0.074, 0.080, 0.040)], 0.016, 0.006, (0, 0.4, 1)))
    patch = box((0, 0.176, -0.146), (0.090, 0.052, 0.024), 0.009, (0.16, 0, 0))
    hook = mirror(ellipsoid((0.062, 0.256, -0.010), (0.024, 0.006, 0.040), (0, 0, -0.62)))
    return Part("HumanoidHead", [
        Layer(_helmet_shell(), (-0.13, 0.08, -0.16), (0.13, 0.30, 0.14), "camo", srgb(0.47, 0.46, 0.36), 1100, 0.0028),
        Layer(union(rails, shroud, cups, mic, lamp, beacon), (-0.14, 0.05, -0.12), (0.14, 0.29, 0.14), "plain", worn(BLACK * 1.15), 1500, 0.0021),
        Layer(union(chin, nape, patch, hook), (-0.12, 0.02, -0.17), (0.12, 0.28, 0.10), "cloth", worn(WEB), 700, 0.0021),
    ], offset=(0, 1.485, 0.010))


# ------------------------------------------------------------------------------------- limbs


def _sleeve(table, seed, amp, focus):
    """Uniform fabric; `focus` lists (y, width) bands where creases bunch up."""
    def amount(p):
        k = 0.55 + sum(bump(p[:, 1], y, w) for y, w in focus)
        return folds(p, amp, seed) * np.minimum(k, 1.5)

    return displace(rings(table, cap=0.035), amount)


def upper_arm():
    sleeve = _sleeve([
        (0.062, -0.006, 0, 0.028, 0.034), (0.034, -0.002, 0, 0.056, 0.064), (-0.01, 0, 0, 0.067, 0.074), (-0.08, 0, 0, 0.067, 0.073),
        (-0.16, 0, 0.003, 0.064, 0.068), (-0.24, 0, 0.002, 0.060, 0.062), (-0.30, 0, 0, 0.056, 0.058), (-0.340, 0, 0, 0.034, 0.036),
    ], 11.0, 0.0062, [(-0.24, 0.07), (0.0, 0.05)])
    pocket = mirror(displace(box((0.062, -0.090, 0.0), (0.022, 0.090, 0.084), 0.008), lambda p: 0.002 * fbm(p, 30, 2, 1.0)))
    flap = mirror(box((0.0655, -0.053, 0.0), (0.022, 0.028, 0.089), 0.006))
    patch = mirror(box((0.074, -0.098, 0.0), (0.006, 0.036, 0.052), 0.002))
    return Part("HumanoidUpperArm", [
        Layer(union(sleeve, pocket, flap, k=0.003), (-0.10, -0.35, -0.10), (0.10, 0.09, 0.10), "camo", CLOTH, 1150, 0.0032),
        Layer(patch, (-0.09, -0.12, -0.04), (0.09, -0.07, 0.04), "cloth", srgb(0.50, 0.46, 0.33), 60, 0.0018),
    ])


def _hand():
    """Gloved hand curled around a cylinder in front of the palm (contact plane z = +0.03)."""
    palm = union(
        box((0, -0.296, -0.004), (0.088, 0.092, 0.042), 0.018),
        ellipsoid((0.028, -0.284, 0.012), (0.020, 0.030, 0.016), (0, 0, 0.3)), k=0.015)
    fingers = []
    for k, (x, ln) in enumerate(((-0.0345, 0.88), (-0.0118, 1.0), (0.0112, 1.03), (0.0340, 0.94))):
        r = 0.0118 if k else 0.0106
        fingers.append(tube([(x, -0.328, -0.008, r * 1.12), (x, -0.328 - 0.036 * ln, 0.010, r), (x, -0.328 - 0.029 * ln, 0.040, r * 0.96), (x * 0.98, -0.322, 0.054, r * 0.86)], k=0.004))
    thumb = tube([(0.036, -0.268, 0.004, 0.0165), (0.053, -0.298, 0.024, 0.0138), (0.043, -0.322, 0.047, 0.0112)], k=0.006)
    wrist = tube([(0, -0.200, 0, 0.037), (0, -0.268, -0.001, 0.031)])
    f = union(union(palm, *fingers, k=0.007), thumb, wrist, k=0.014)
    return displace(f, lambda p: 0.0011 * folds(p, 1.0, 21.0, 60, 80))


def forearm(name="HumanoidForearm", flip_x=False):
    sleeve = _sleeve([
        (0.045, 0, 0, 0.034, 0.036), (0.015, 0, 0, 0.058, 0.060), (-0.05, 0, 0.002, 0.060, 0.062), (-0.12, 0, 0.002, 0.054, 0.056),
        (-0.18, 0, 0, 0.046, 0.047), (-0.222, 0, 0, 0.043, 0.044),
    ], 14.0, 0.0056, [(0.0, 0.05), (-0.19, 0.04)])
    cuff = displace(rings([(-0.246, 0, 0, 0.038, 0.036), (-0.196, 0, 0, 0.047, 0.047)], cap=0.006), lambda p: 0.0012 * np.sin(p[:, 1] * 700))
    pad = displace(ellipsoid((0, 0.000, -0.044), (0.047, 0.064, 0.026)), lambda p: -0.0022 * bump(np.abs(p[:, 0]), 0.022, 0.004) - 0.002 * bump(p[:, 1], 0.0, 0.004))
    knuckles = union(*[ellipsoid((x, -0.325, -0.021), (0.0118, 0.015, 0.0095)) for x in (-0.0345, -0.0118, 0.0112, 0.0340)], box((0, -0.300, -0.024), (0.078, 0.030, 0.009), 0.004), k=0.005)
    straps = union(*[rings([(y - 0.009, 0, -0.003, 0.0665, 0.0680), (y + 0.009, 0, -0.003, 0.0665, 0.0680)], cap=0.003) for y in (0.028, -0.036)])
    tab = box((0, -0.226, -0.036), (0.046, 0.026, 0.012), 0.004)
    watch = union(rings([(-0.176, 0, 0, 0.0520, 0.0525), (-0.156, 0, 0, 0.0525, 0.0530)], cap=0.003), cylinder((0, -0.166, -0.048), (0, -0.166, -0.062), 0.021, 0.004), k=0.003)
    x = (-0.200, 0.0) if flip_x else (0.200, 0.0)
    return Part(name, [
        Layer(sleeve, (-0.09, -0.24, -0.09), (0.09, 0.06, 0.09), "camo", CLOTH, 640, 0.0030),
        Layer(union(_hand(), cuff, k=0.004), (-0.07, -0.39, -0.06), (0.08, -0.18, 0.08), "cloth", worn(GLOVE), 1250, 0.0021),
        Layer(union(pad, knuckles, watch), (-0.07, -0.36, -0.08), (0.07, 0.08, 0.07), "plain", BLACK * 1.1, 620, 0.0022),
        Layer(union(straps, tab), (-0.08, -0.25, -0.08), (0.08, 0.05, 0.08), "cloth", WEB, 200, 0.0022),
    ], offset=(x[0], 1.355 - UPPER_ARM, -0.005), flip_x=flip_x)


def thigh():
    leg = _sleeve([
        (0.095, 0, 0, 0.060, 0.070), (0.055, 0, 0, 0.096, 0.108), (0.0, 0, -0.002, 0.101, 0.114), (-0.10, 0, 0.0, 0.096, 0.106),
        (-0.20, 0, 0.004, 0.088, 0.096), (-0.30, 0, 0.006, 0.081, 0.086), (-0.38, 0, 0.005, 0.075, 0.079), (-0.43, 0, 0.003, 0.066, 0.070),
        (-0.470, 0, 0.0, 0.036, 0.038),
    ], 17.0, 0.0072, [(0.02, 0.06), (-0.36, 0.08)])
    pocket = mirror(displace(box((0.083, -0.205, 0.0), (0.034, 0.165, 0.122), 0.014), lambda p: 0.0045 * fbm(p, 18, 2, 7.0) - 0.004 * bump(p[:, 2], 0, 0.008)))
    flap = mirror(box((0.088, -0.136, 0.0), (0.033, 0.044, 0.128), 0.010))
    button = mirror(union(*[ellipsoid((0.1045, -0.146, z), (0.003, 0.006, 0.006)) for z in (-0.044, 0.044)]))
    return Part("HumanoidThigh", [
        Layer(union(leg, pocket, flap, button, k=0.004), (-0.13, -0.48, -0.13), (0.13, 0.11, 0.13), "camo", CLOTH * 0.94, 1500, 0.0036),
    ])


def _boot(sole):
    g = -(SHIN + BOOT)
    shaft = rings([
        (g + 0.02, 0, 0.004, 0.046, 0.062), (-0.44, 0, 0.0, 0.044, 0.056), (-0.40, 0, -0.002, 0.043, 0.053), (-0.34, 0, 0.0, 0.049, 0.057),
        (-0.27, 0, 0.0, 0.056, 0.062), (-0.245, 0, 0, 0.052, 0.058),
    ], cap=0.012)

    def last(p, grow=0.0):
        """Foot volume: outline in XZ, instep profile in Y."""
        z = p[:, 2]
        half = 0.033 + 0.017 * smoothstep(-0.02, 0.10, z) - 0.004 * bump(z, 0.035, 0.03)
        end = np.where(z > 0.115, (z - 0.115) / 0.069, np.where(z < -0.035, (-0.035 - z) / 0.036, 0.0))
        half = half * np.sqrt(np.clip(1 - end**2, 0, 1))
        edge = np.maximum(np.abs(p[:, 0]) - half, np.maximum(z - 0.184, -0.071 - z)) - grow
        return edge

    def upper(p):
        z = p[:, 2]
        top = g + 0.058 + 0.075 * smoothstep(0.115, 0.010, z) + 0.010 * bump(z, 0.145, 0.03)
        roof = p[:, 1] - top + 3.6 * p[:, 0] ** 2 * 3
        return smax(last(p), roof, 0.040)

    if not sole:
        f = union(shaft, upper, k=0.030)
        tongue = box((0, -0.330, 0.058), (0.046, 0.180, 0.014), 0.006, (-0.03, 0, 0))
        quarter = lambda p: -0.0020 * np.exp(-(((np.abs(p[:, 2] - 0.052 - 0.25 * (p[:, 1] + 0.42))) / 0.0035) ** 2)) * (p[:, 1] < -0.36)
        toe = lambda p: 0.0022 * smoothstep(0.128, 0.134, p[:, 2])
        crease = lambda p: 0.0025 * np.sin(p[:, 1] * 260 + p[:, 2] * 90) * bump(p[:, 1], -0.395, 0.035)
        body_ = displace(union(f, tongue, k=0.006), lambda p: quarter(p) + toe(p) + crease(p) + 0.0014 * fbm(p, 30, 2, 2.0))
        return lambda p: np.maximum(body_(p), g + 0.022 - p[:, 1])

    def outsole(p):
        d = smax(last(p, 0.0045), np.maximum(p[:, 1] - (g + 0.031), g - p[:, 1]), 0.004)
        arch = np.maximum(np.abs(p[:, 2] - 0.022) - 0.016, p[:, 1] - (g + 0.012))
        lugs = np.maximum(np.abs((p[:, 2] + 0.5) % 0.022 - 0.011) - 0.0036, np.maximum(p[:, 1] - (g + 0.009), 0.019 - np.abs(p[:, 0])))
        return np.maximum(np.maximum(d, -arch), -lugs)

    return outsole


def shin():
    trouser = _sleeve([
        (0.045, 0, 0, 0.044, 0.046), (0.015, 0, 0, 0.072, 0.075), (-0.06, 0, -0.006, 0.075, 0.081), (-0.13, 0, -0.010, 0.074, 0.083),
        (-0.20, 0, -0.008, 0.071, 0.078), (-0.250, 0, -0.004, 0.077, 0.082), (-0.283, 0, 0, 0.066, 0.070), (-0.300, 0, 0, 0.054, 0.058),
    ], 23.0, 0.0072, [(-0.24, 0.05), (0.0, 0.05)])
    pad = subtract(ellipsoid((0, -0.002, 0.050), (0.066, 0.092, 0.052)), ellipsoid((0, -0.002, 0.018), (0.074, 0.110, 0.058)), k=0.006)
    pad = displace(pad, lambda p: 0.0045 * smoothstep(0.036, 0.032, np.abs(p[:, 0])) * smoothstep(0.052, 0.046, np.abs(p[:, 1])) - 0.0025 * bump(p[:, 1], -0.012, 0.003))
    straps = union(*[rings([(y - 0.012, 0, -0.004, 0.0805, 0.0850), (y + 0.012, 0, -0.004, 0.0805, 0.0850)], cap=0.003) for y in (0.030, -0.052)])
    laces = []
    for k in range(7):
        y = -0.292 - k * 0.0225
        z = 0.066 + 0.050 * float(smoothstep(-0.375, -0.440, np.float32(y)))
        s = 1 if k % 2 else -1
        laces.append(tube([(-0.024, y - 0.006 * s, z - 0.008, 0.0032), (0, y, z, 0.0032), (0.024, y + 0.006 * s, z - 0.008, 0.0032)]))
    return Part("HumanoidShin", [
        Layer(trouser, (-0.10, -0.31, -0.11), (0.10, 0.06, 0.10), "camo", CLOTH * 0.92, 850, 0.0034),
        Layer(_boot(False), (-0.07, -0.49, -0.09), (0.07, -0.23, 0.20), "plain", worn(LEATHER, 0.30, 14.0), 850, 0.0028),
        Layer(_boot(True), (-0.07, -(SHIN + BOOT), -0.09), (0.07, -0.46, 0.20), "plain", srgb(0.17, 0.16, 0.15), 420, 0.0024),
        Layer(pad, (-0.08, -0.10, 0.0), (0.08, 0.10, 0.11), "plain", srgb(0.28, 0.27, 0.22), 420, 0.0026),
        Layer(union(straps, *laces), (-0.09, -0.45, -0.10), (0.09, 0.05, 0.13), "cloth", WEB, 420, 0.0022),
    ])


def parts():
    ua, th, sh = upper_arm(), thigh(), shin()
    ua.offset = (0.200, 1.355, -0.005)
    th.offset, sh.offset = (0.098, 0.92, 0), (0.098, 0.92 - THIGH, 0)
    return [body(), helmet(), face(), ua, forearm(), forearm("HumanoidForearmR", True), th, sh]


# Extra instances that complete the figure in viewers and in the STL: (mesh name, node name, offset).
MIRRORED = [
    ("HumanoidUpperArm", "UpperArmRight", (-0.200, 1.355, -0.005)),
    ("HumanoidThigh", "ThighRight", (-0.098, 0.92, 0)),
    ("HumanoidShin", "ShinRight", (-0.098, 0.92 - THIGH, 0)),
]
