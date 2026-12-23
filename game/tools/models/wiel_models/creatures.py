"""GPU-animated enemies. Geometry is modeled in the shader's rest pose, one part per bone.

Bone ids and pivots must match `anim_zombie.wgsl` (infected) and `anim_xeno.wgsl` (stalker).
"""

import numpy as np

from .marine import folds, srgb
from .mesh import Layer, Part
from .sdf import (
    box, bump, displace, ellipsoid, fbm, flip, mirror, noise, rings, shell, smax, smoothstep, subtract, tube, union,
)

SKIN = srgb(0.60, 0.61, 0.52)
GORE = srgb(0.40, 0.10, 0.08)
SHIRT = srgb(0.47, 0.45, 0.41)
JEANS = srgb(0.32, 0.35, 0.39)
BONE = srgb(0.78, 0.73, 0.60)
DIRT = srgb(0.27, 0.21, 0.15)


def _mix(a, b, t):
    t = np.clip(t, 0, 1)[:, None]
    return a * (1 - t) + b * t


def _box_of(x, y, z):
    return (x[0], y[0], z[0]), (x[1], y[1], z[1])


# ---------------------------------------------------------------------------------- infected


def _flesh_color(p, n):
    """Bruised, mottled skin with dark lesions."""
    c = _mix(np.tile(SKIN, (len(p), 1)), srgb(0.46, 0.40, 0.42), 0.8 * smoothstep(0.05, 0.5, fbm(p, 9, 3, 2.0)))
    c = _mix(c, GORE, 0.85 * smoothstep(0.34, 0.58, fbm(p, 15, 3, 6.0)))
    return c * (1 + 0.12 * fbm(p, 60, 2, 3.0))[:, None]


def _fabric(base, stain=0.75):
    def f(p, n):
        c = np.tile(base, (len(p), 1)) * (1 + 0.22 * fbm(p, 12, 3, 1.0))[:, None]
        c = _mix(c, GORE * 0.7, stain * smoothstep(0.22, 0.46, fbm(p, 6.5, 3, 8.0)))
        return _mix(c, DIRT, 0.75 * smoothstep(0.55, 0.05, p[:, 1]) + 0.3 * smoothstep(0.1, 0.6, fbm(p, 5, 2, 12.0)))

    return f


def _infected_torso():
    trunk = rings([
        (0.900, 0, 0, 0.118, 0.090), (0.96, 0, 0, 0.128, 0.092), (1.05, 0, 0.002, 0.126, 0.090), (1.15, 0, 0.0, 0.140, 0.100),
        (1.27, 0, -0.008, 0.148, 0.104), (1.37, 0, -0.018, 0.146, 0.094), (1.435, 0, -0.018, 0.100, 0.070), (1.50, 0, 0.004, 0.050, 0.052),
    ], cap=0.02, power=2.15)
    girdle = mirror(tube([(0.02, 1.440, -0.02, 0.036), (0.13, 1.428, -0.012, 0.046), (0.182, 1.405, -0.005, 0.050)], k=0.03))
    collarbone = mirror(tube([(0.018, 1.430, 0.050, 0.010), (0.085, 1.442, 0.052, 0.010), (0.150, 1.445, 0.022, 0.011)], k=0.01))
    f = union(union(trunk, girdle, k=0.05), collarbone, k=0.018)

    def relief(p):
        side = smoothstep(0.02, 0.07, np.abs(p[:, 0]))
        phase = (p[:, 1] + 0.30 * np.abs(p[:, 0]) - 0.10 * np.abs(p[:, 2])) * 2 * np.pi / 0.040
        ribs = 0.0050 * np.sin(phase) * side * bump(p[:, 1], 1.25, 0.10)
        belly = -0.020 * bump(p[:, 1], 1.07, 0.05) * smoothstep(0.02, 0.08, p[:, 2]) * bump(p[:, 0], 0, 0.08)
        spine = 0.006 * bump(p[:, 0], 0, 0.012) * smoothstep(-0.03, -0.07, p[:, 2]) * (0.6 + 0.4 * np.sin(p[:, 1] * 200))
        return ribs + belly + spine

    skin = displace(f, relief)

    cloth_body = rings([
        (0.875, 0, 0.004, 0.166, 0.130), (0.96, 0, 0.002, 0.152, 0.116), (1.08, 0, 0.004, 0.146, 0.110), (1.20, 0, 0.0, 0.158, 0.116),
        (1.32, 0, -0.010, 0.168, 0.118), (1.40, 0, -0.018, 0.150, 0.098), (1.455, 0, -0.014, 0.092, 0.078), (1.480, 0, -0.008, 0.078, 0.076),
    ], cap=0.02, power=2.2)
    cap_sleeve = mirror(tube([(0.05, 1.435, -0.015, 0.058), (0.14, 1.424, -0.010, 0.062), (0.190, 1.402, -0.004, 0.062)], k=0.03))
    draped = displace(union(cloth_body, cap_sleeve, k=0.04), lambda p: folds(p, 0.0070, 31.0, 20, 22, 1.4))
    collar = shell(rings([(1.440, 0, -0.012, 0.086, 0.080), (1.500, 0, 0.004, 0.074, 0.080)], cap=0.004), 0.007)

    def shirt(p):
        d = np.minimum(smax(draped(p), -(draped(p) + 0.006), 0.002), smax(collar(p), np.abs(p[:, 1] - 1.472) - 0.022, 0.003))
        hem = 0.885 + 0.045 * noise(p, 34, 4.0) + 0.03 * noise(p, 9, 5.0)
        d = smax(d, hem - p[:, 1], 0.004)
        d = np.maximum(d, p[:, 1] - 1.492)
        # Torn flank on the left side and an open, half-buttoned front.
        tear = np.hypot((p[:, 1] - 1.16) / 1.7, p[:, 2] - 0.055) - 0.052 - 0.030 * noise(p, 26, 9.0)
        tear = np.where(p[:, 0] > 0.03, tear, 1.0)
        front = np.abs(p[:, 0] - 0.012) - 0.004 - 0.055 * smoothstep(1.27, 1.46, p[:, 1]) - 0.006 * noise(p, 20, 2.0)
        front = np.where(p[:, 2] > 0, front, 1.0)
        return smax(smax(d, -tear, 0.003), -front, 0.003)

    belt = rings([(0.918, 0, 0.0, 0.140, 0.106), (0.954, 0, 0.0, 0.138, 0.104)], cap=0.003, power=2.2)
    buckle = box((0, 0.936, 0.108), (0.044, 0.038, 0.010), 0.003)
    hips = displace(rings([(0.870, 0, 0, 0.140, 0.108), (0.950, 0, 0, 0.134, 0.101)], cap=0.012, power=2.2), lambda p: 0.004 * fbm(p, 20, 2, 5.0))
    lo, hi = _box_of((-0.26, 0.26), (0.84, 1.53), (-0.17, 0.17))
    return Part("ZombieUnified", [
        Layer(skin, lo, hi, "skin", _flesh_color, 900, 0.0042),
        Layer(shirt, lo, hi, "cloth", _fabric(SHIRT), 1300, 0.0032),
        Layer(hips, lo, (0.26, 0.97, 0.17), "cloth", _fabric(JEANS), 160, 0.0044),
        Layer(union(belt, buckle), lo, (0.26, 0.97, 0.17), "plain", srgb(0.22, 0.17, 0.12), 180, 0.0030),
    ], part=0)


def _tooth_color(p, n):
    """Tartar and dried blood toward the gums."""
    gum = np.minimum(np.abs(p[:, 1] - 1.592), np.abs(p[:, 1] - 1.546))
    return _mix(np.tile(BONE * 0.62, (len(p), 1)), GORE * 0.35, 0.85 * smoothstep(0.010, 0.002, gum) + 0.4 * smoothstep(0, 0.6, noise(p, 90, 2.0)))


def _infected_head():
    cranium = ellipsoid((0, 1.672, 0.012), (0.074, 0.090, 0.096))
    face = ellipsoid((0, 1.610, 0.052), (0.053, 0.066, 0.056))
    jaw = tube([(-0.050, 1.592, 0.030, 0.012), (-0.030, 1.546, 0.082, 0.013), (0, 1.538, 0.096, 0.015), (0.030, 1.546, 0.082, 0.013), (0.050, 1.592, 0.030, 0.012)], k=0.02)
    neck = tube([(0, 1.44, -0.010, 0.049), (0, 1.60, 0.006, 0.045)])
    tendon = mirror(tube([(0.022, 1.450, 0.034, 0.009), (0.046, 1.600, 0.010, 0.010)]))
    zygoma = mirror(tube([(0.034, 1.624, 0.086, 0.011), (0.063, 1.630, 0.046, 0.009), (0.070, 1.640, 0.010, 0.008)], k=0.01))
    brow = tube([(-0.050, 1.676, 0.080, 0.011), (-0.018, 1.670, 0.103, 0.010), (0.018, 1.670, 0.103, 0.010), (0.050, 1.676, 0.080, 0.011)], k=0.01)
    nose = tube([(0, 1.664, 0.098, 0.007), (0, 1.628, 0.116, 0.009), (0, 1.618, 0.110, 0.012)], k=0.008)
    ears = mirror(ellipsoid((0.077, 1.640, 0.004), (0.008, 0.028, 0.017), (0.15, 0.35, 0)))
    f = union(union(cranium, face, k=0.05), jaw, neck, k=0.028)
    f = union(f, zygoma, brow, nose, k=0.014)
    f = union(f, tendon, ears, k=0.010)
    sockets = mirror(ellipsoid((0.0315, 1.650, 0.102), (0.0170, 0.0125, 0.022)))
    cheeks = mirror(ellipsoid((0.066, 1.590, 0.062), (0.017, 0.028, 0.032)))
    mouth = ellipsoid((0, 1.570, 0.104), (0.032, 0.020, 0.040))
    nostril = mirror(ellipsoid((0.006, 1.613, 0.118), (0.0045, 0.006, 0.006)))
    f = subtract(subtract(f, sockets, k=0.012), cheeks, k=0.020)
    f = subtract(subtract(f, mouth, k=0.010), nostril, k=0.003)
    head = displace(f, lambda p: 0.0022 * fbm(p, 42, 3, 3.0) - 0.0015 * bump((p[:, 1] - 1.70) % 0.012, 0.006, 0.0022) * smoothstep(0.07, 0.09, p[:, 2]) * (p[:, 1] > 1.69))

    def color(p, n):
        c = _flesh_color(p, n)
        eye = bump(np.abs(p[:, 0]), 0.0315, 0.021) * bump(p[:, 1], 1.650, 0.017) * smoothstep(0.05, 0.08, p[:, 2])
        lips = bump(p[:, 0], 0, 0.040) * bump(p[:, 1], 1.570, 0.026) * smoothstep(0.05, 0.08, p[:, 2])
        c = _mix(_mix(c, srgb(0.20, 0.11, 0.11), eye * 0.95), GORE * 0.45, lips * 1.2)
        line = 1.700 - 0.55 * smoothstep(0.02, -0.06, p[:, 2]) * 0.16
        hair = smoothstep(line - 0.008, line + 0.012, p[:, 1] + 0.012 * noise(p, 60, 1.0)) * smoothstep(-0.32, 0.0, fbm(p, (55, 12, 55), 2, 7.0))
        return _mix(c, srgb(0.17, 0.14, 0.11), hair)

    teeth = []
    for k in range(8):
        a = (k - 3.5) * 0.20
        x, z = np.sin(a) * 0.036, 0.070 + np.cos(a) * 0.036
        r = 0.0042 if 1 < k < 6 else 0.0048
        teeth.append(tube([(x, 1.592, z, r), (x * 0.97, 1.578, z + 0.001, r * 0.72)]))
        if k not in (2, 5):
            teeth.append(tube([(x * 0.92, 1.546, z - 0.004, r), (x * 0.92, 1.560, z - 0.003, r * 0.70)]))
    eyes = mirror(ellipsoid((0.0315, 1.649, 0.0835), (0.0115, 0.0105, 0.0115)))

    def eye_color(p, n):
        r = np.hypot(np.abs(p[:, 0]) - 0.0315, p[:, 1] - 1.650)
        return _mix(np.tile(srgb(0.60, 0.56, 0.44), (len(p), 1)), srgb(0.16, 0.15, 0.12), smoothstep(0.0060, 0.0040, r))

    lo, hi = _box_of((-0.09, 0.09), (1.39, 1.77), (-0.09, 0.14))
    return Part("ZombieUnified", [
        Layer(head, lo, hi, "skin", color, 1500, 0.0027),
        Layer(union(*teeth), (-0.05, 1.53, 0.05), (0.05, 1.61, 0.12), "plain", _tooth_color, 330, 0.0013),
        Layer(eyes, (-0.05, 1.63, 0.07), (0.05, 1.67, 0.11), "plain", eye_color, 120, 0.0016),
    ], part=1)


def _tear(field, level, amp, seed):
    """Rips cloth open below `level` with a ragged edge."""
    return lambda p: smax(field(p), level + amp * noise(p, 38, seed) + amp * noise(p, 14, seed + 1) - p[:, 1], 0.003)


def _infected_limbs(left):
    """Limbs modeled on +X. The left side keeps more cloth damage so both sides differ."""
    side = (lambda f: f) if left else flip
    k = 0 if left else 1
    s = 40.0 if left else 47.0
    out = []

    def layer(field, x, y, z, mat, color, tris, res):
        lo, hi = _box_of(x if left else (-x[1], -x[0]), y, z)
        return Layer(side(field), lo, hi, mat, color, tris, res)

    # Upper arm: shoulder (0.19, 1.42) to elbow (0.205, 1.13)
    arm = tube([(0.188, 1.415, -0.004, 0.050), (0.196, 1.32, 0.0, 0.040), (0.203, 1.20, 0.0, 0.034), (0.205, 1.13, 0.0, 0.036)], k=0.03)
    arm = displace(arm, lambda p: 0.003 * fbm(p, (40, 10, 40), 2, s))
    sleeve = displace(rings([(1.10, 0.206, 0, 0.056, 0.056), (1.22, 0.202, 0, 0.055, 0.056), (1.34, 0.195, 0, 0.058, 0.061), (1.42, 0.188, -0.004, 0.058, 0.064), (1.462, 0.176, -0.006, 0.030, 0.036)], cap=0.02), lambda p: folds(p, 0.0060, s, 26, 30))
    sleeve = _tear(sleeve, 1.225 if left else 1.165, 0.030, s)
    out.append(Part("ZombieUnified", [
        layer(arm, (0.13, 0.26), (1.08, 1.47), (-0.07, 0.07), "skin", _flesh_color, 200, 0.0036),
        layer(sleeve, (0.10, 0.28), (1.11, 1.48), (-0.09, 0.09), "cloth", _fabric(SHIRT), 420, 0.0032),
    ], part=2 + k))

    # Forearm and hand: elbow (0.205, 1.13)
    fore = tube([(0.205, 1.140, 0, 0.034), (0.206, 1.065, 0.003, 0.037), (0.207, 0.96, 0.002, 0.027), (0.208, 0.895, 0.002, 0.0235)], k=0.03)
    ulna = tube([(0.206, 1.13, -0.028, 0.014), (0.212, 0.905, -0.014, 0.012)])
    palm = box((0.207, 0.848, 0.004), (0.032, 0.090, 0.078), 0.014)
    digits = []
    for j in range(4):
        z = -0.029 + j * 0.0205
        curl = (0.010, 0.022, 0.016, 0.030)[j] + (0.0 if left else 0.008)
        ln = (0.84, 1.0, 1.04, 0.92)[j]
        digits.append(tube([
            (0.208, 0.812, z, 0.0098), (0.207 - curl * 0.5, 0.812 - 0.042 * ln, z * 1.18, 0.0092), (0.200 - curl * 1.4, 0.812 - 0.076 * ln, z * 1.30, 0.0080),
            (0.190 - curl * 2.2, 0.812 - 0.104 * ln, z * 1.36, 0.0050)], k=0.003))
    thumb = tube([(0.200, 0.872, 0.034, 0.013), (0.190, 0.835, 0.062, 0.0105), (0.178, 0.803, 0.074, 0.0055)], k=0.004)
    hand = union(union(fore, ulna, palm, k=0.018), *digits, thumb, k=0.007)
    hand = displace(hand, lambda p: 0.0022 * fbm(p, (60, 14, 60), 2, s + 2) + 0.0018 * np.sin(p[:, 2] * 300) * bump(p[:, 1], 0.85, 0.03) * (p[:, 0] > 0.21))

    def hand_color(p, n):
        return _mix(_flesh_color(p, n), GORE * 0.7, 0.85 * smoothstep(0.88, 0.76, p[:, 1]))

    out.append(Part("ZombieUnified", [layer(hand, (0.10, 0.25), (0.68, 1.18), (-0.07, 0.10), "skin", hand_color, 950, 0.0027)], part=8 + k))

    # Thigh: hip (0.10, 0.92) to knee (0.105, 0.49)
    thigh = displace(rings([
        (0.440, 0.105, 0.004, 0.045, 0.048), (0.50, 0.105, 0.004, 0.062, 0.066), (0.60, 0.104, 0.002, 0.066, 0.071), (0.74, 0.101, 0, 0.076, 0.084),
        (0.86, 0.094, 0, 0.086, 0.099), (0.93, 0.084, 0, 0.084, 0.102), (0.975, 0.066, 0, 0.062, 0.080),
    ], cap=0.03), lambda p: folds(p, 0.0064, s + 4, 24, 28))
    hole = ellipsoid((0.108, 0.545, 0.075), (0.036, 0.040, 0.028))
    out.append(Part("ZombieUnified", [
        layer(subtract(thigh, displace(hole, lambda p: 0.012 * noise(p, 45, s)), k=0.004) if left else thigh, (-0.01, 0.20), (0.40, 1.0), (-0.12, 0.12), "cloth", _fabric(JEANS), 720, 0.0040),
        layer(tube([(0.104, 0.70, 0.004, 0.056), (0.105, 0.49, 0.008, 0.053)]), (0.04, 0.17), (0.43, 0.77), (-0.06, 0.07), "skin", _flesh_color, 90, 0.0050),
    ], part=4 + k))

    # Shin and foot: knee (0.105, 0.49)
    hem = 0.285 if left else 0.085
    trouser = displace(rings([
        (0.02, 0.105, -0.006, 0.066, 0.072), (0.14, 0.105, -0.008, 0.060, 0.068), (0.30, 0.105, -0.010, 0.061, 0.071), (0.42, 0.105, -0.008, 0.061, 0.069),
        (0.49, 0.105, 0.0, 0.060, 0.064), (0.535, 0.105, 0.0, 0.040, 0.042),
    ], cap=0.02), lambda p: folds(p, 0.0066, s + 8, 24, 30))
    calf = tube([(0.105, 0.46, 0, 0.046), (0.105, 0.35, -0.014, 0.047), (0.105, 0.18, -0.006, 0.031), (0.105, 0.085, -0.008, 0.032)], k=0.04)
    shin_bone = tube([(0.103, 0.44, 0.030, 0.014), (0.104, 0.12, 0.018, 0.012)])
    layers = [layer(_tear(trouser, hem, 0.045 if left else 0.022, s + 9), (0.02, 0.19), (0.03, 0.55), (-0.10, 0.10), "cloth", _fabric(JEANS, 0.5), 560, 0.0036)]
    if left:
        toes = [tube([(0.105 + x, 0.026, 0.105, 0.015 * r), (0.105 + x * 1.25, 0.016, 0.142 - abs(x + 0.02) * 0.45, 0.0125 * r)]) for x, r in ((-0.031, 1.22), (-0.010, 0.95), (0.007, 0.90), (0.022, 0.85), (0.036, 0.80))]
        foot = union(tube([(0.105, 0.034, -0.040, 0.030), (0.105, 0.052, 0.020, 0.032), (0.101, 0.030, 0.095, 0.026)], k=0.03), ellipsoid((0.108, 0.024, 0.085), (0.045, 0.021, 0.036)), k=0.02)
        leg = union(union(calf, shin_bone, foot, k=0.026), *toes, k=0.006)
        leg = lambda p, f=leg: smax(f(p), -p[:, 1], 0.004)
        color = lambda p, n: _mix(_flesh_color(p, n), DIRT, 0.7 * smoothstep(0.12, 0.0, p[:, 1]))
        layers.append(layer(leg, (0.03, 0.18), (0.0, 0.52), (-0.08, 0.17), "skin", color, 620, 0.0032))
    else:
        shoe = union(tube([(0.105, 0.045, -0.035, 0.040), (0.105, 0.050, 0.030, 0.042), (0.103, 0.036, 0.110, 0.038)], k=0.02), tube([(0.105, 0.05, -0.012, 0.045), (0.105, 0.125, -0.006, 0.042)]), k=0.025)
        shoe = displace(shoe, lambda p: -0.0022 * bump(p[:, 1], 0.020, 0.003) + 0.0025 * fbm(p, 24, 2, 3.0))
        shoe = lambda p, f=shoe: smax(f(p), -p[:, 1], 0.003)
        layers.append(layer(shoe, (0.04, 0.17), (0.0, 0.18), (-0.09, 0.16), "plain", lambda p, n: np.tile(srgb(0.25, 0.20, 0.16), (len(p), 1)) * (1 + 0.3 * fbm(p, 20, 2, 1.0))[:, None], 420, 0.0032))
    out.append(Part("ZombieUnified", layers, part=6 + k))
    return out


class infected:
    """Late-stage infected civilian."""

    # Hordes put dozens of these in the near LOD, so detail is capped harder than on the marine.
    TRI_SCALE = 0.62
    LOD = ("ZombieLod", 0.115)

    @staticmethod
    def parts():
        return [_infected_torso(), _infected_head(), *_infected_limbs(True), *_infected_limbs(False)]


# ----------------------------------------------------------------------------------- stalker
# An original upright arthropod. Anatomy comes from scorpions and lobsters (see REFERENCES.md):
# overlapping dorsal plates, a low shield-like carapace, chelicerae, pincers and a bulbed sting.
# The instance tint is close to black, so vertex colors stay bright.

PLATE = np.array([0.92, 0.90, 0.88], np.float32)
JOINT = np.array([0.50, 0.44, 0.40], np.float32)


def _plate_color(p, n):
    ridge = 0.5 + 0.5 * fbm(p, 7, 3, 3.0)
    under = smoothstep(-0.2, -0.9, n[:, 1])
    return _mix(np.tile(PLATE, (len(p), 1)), JOINT, 0.55 * under + 0.35 * ridge) * (1 + 0.10 * fbm(p, 50, 2, 1.0))[:, None]


def _granules(p, amp=0.0022, freq=75, seed=5.0):
    """Tubercles that cover scorpion cuticle."""
    return amp * smoothstep(0.25, 0.75, noise(p, freq, seed))


def _segment(a, b, r0, rm, r1):
    """Leg segment: spindle with condyles at both ends."""
    a, b = np.asarray(a, np.float32), np.asarray(b, np.float32)
    q = lambda t, r: (*(a + (b - a) * t), r)
    return tube([q(0.0, r0), q(0.10, r0 * 0.80), q(0.38, rm), q(0.85, r1 * 0.86), q(1.0, r1 * 1.12)], k=0.018)


def _spines(points, k=0.006):
    """Curved thorns: (base, tip, radius)."""
    out = []
    for base, tip, r in points:
        base, tip = np.asarray(base, np.float32), np.asarray(tip, np.float32)
        mid = base * 0.45 + tip * 0.55 + np.array([0, -0.10 * np.linalg.norm(tip - base), 0], np.float32)
        out.append(tube([(*base, r), (*mid, r * 0.62), (*tip, 0.0022)]))
    return out


def _stalker_torso():
    core = rings([
        (0.650, 0, -0.050, 0.070, 0.070), (0.73, 0, -0.045, 0.142, 0.108), (0.82, 0, -0.036, 0.126, 0.104), (0.92, 0, -0.018, 0.096, 0.090),
        (1.03, 0, 0.0, 0.122, 0.106), (1.17, 0, 0.012, 0.176, 0.128), (1.29, 0, 0.010, 0.206, 0.128), (1.38, 0, 0.0, 0.176, 0.100),
        (1.455, 0, 0.012, 0.085, 0.070),
    ], cap=0.03, power=2.3)
    girdle = mirror(tube([(0.06, 1.345, 0.02, 0.070), (0.20, 1.350, 0.030, 0.062), (0.292, 1.325, 0.040, 0.054)], k=0.04))
    hips = mirror(tube([(0.04, 0.775, -0.03, 0.080), (0.150, 0.765, -0.020, 0.078)]))
    f = union(core, girdle, hips, k=0.05)

    def plates(p):
        pitch = 0.092
        arch = p[:, 1] - 0.55 * p[:, 0] ** 2 / 0.10 * 0.35
        saw = ((arch - 0.70) / pitch) % 1.0
        back = smoothstep(0.03, -0.05, p[:, 2])
        lip = (1 - saw) ** 1.6 * smoothstep(0.0, 0.07, saw)
        dorsal = back * (0.024 * lip - 0.006)
        # Ventral sternites: flat, evenly spaced, with a midline groove.
        belly = (1 - back) * (0.0085 * smoothstep(0.05, 0.22, saw) * smoothstep(1.0, 0.86, saw) - 0.010 * bump(p[:, 0], 0, 0.010) * smoothstep(1.32, 1.24, p[:, 1]))
        edge = back * 0.009 * bump(saw, 0.10, 0.09) * smoothstep(-0.1, 0.5, noise(p, (44, 5, 5), 2.0))
        keel = 0.012 * bump(p[:, 0], 0, 0.016) * back
        return dorsal + belly + edge + keel + _granules(p) * back

    body = displace(f, plates)
    thorns = []
    for k in range(5):
        y = 0.86 + k * 0.115
        z = -0.135 - 0.018 * np.sin(k * 0.8)
        thorns += _spines([((0.052 + 0.012 * k, y, z), (0.075 + 0.020 * k, y - 0.045, z - 0.075 - 0.008 * k), 0.017)])
    thorns += _spines([((0.245, 1.375, 0.02), (0.335, 1.455, -0.050), 0.026), ((0.190, 1.390, 0.0), (0.225, 1.480, -0.075), 0.022)])
    f = union(body, mirror(union(*thorns)), k=0.012)
    lo, hi = _box_of((-0.37, 0.37), (0.60, 1.50), (-0.27, 0.18))
    return Part("XenomorphUnified", [Layer(f, lo, hi, "chitin", _plate_color, 2300, 0.0050)], part=0)


def _stalker_head():
    neck = tube([(0, 1.350, 0.000, 0.085), (0, 1.450, 0.040, 0.072), (0, 1.520, 0.100, 0.068)], k=0.02)
    shield = ellipsoid((0, 1.575, 0.120), (0.178, 0.076, 0.215), (0.16, 0, 0))

    def carapace(p):
        z = p[:, 2]
        notch = 0.026 * bump(p[:, 0], 0, 0.022) * smoothstep(0.22, 0.32, z)
        furrow = 0.009 * bump(np.abs(p[:, 0]), 0.055 + 0.18 * np.abs(z - 0.10), 0.010)
        teeth = 0.010 * smoothstep(0.1, 0.8, np.sin(np.arctan2(p[:, 0], z - 0.06) * 26)) * bump(p[:, 1], 1.560 - 0.16 * (z - 0.12), 0.016) * smoothstep(0.02, 0.10, z)
        return -notch - furrow + teeth + _granules(p, 0.0026, 60, 7.0) * smoothstep(1.57, 1.60, p[:, 1])

    shell_ = displace(shield, carapace)
    under = ellipsoid((0, 1.530, 0.130), (0.120, 0.055, 0.150), (0.16, 0, 0))
    # Median eye tubercle and the lateral ocelli sit on raised mounts.
    mount = union(ellipsoid((0, 1.638, 0.175), (0.030, 0.022, 0.036)), mirror(ellipsoid((0.128, 1.570, 0.245), (0.026, 0.017, 0.030))), k=0.01)
    chelicera = mirror(tube([(0.034, 1.528, 0.240, 0.036), (0.037, 1.500, 0.330, 0.034), (0.030, 1.462, 0.375, 0.021), (0.016, 1.418, 0.370, 0.004)], k=0.014))
    lower = mirror(tube([(0.052, 1.490, 0.285, 0.018), (0.050, 1.455, 0.330, 0.013), (0.032, 1.424, 0.350, 0.003)], k=0.008))
    mandible = mirror(tube([(0.110, 1.520, 0.190, 0.030), (0.142, 1.488, 0.290, 0.025), (0.108, 1.462, 0.385, 0.016), (0.052, 1.450, 0.425, 0.003)], k=0.012))
    cusps = mirror(union(*_spines([((0.124, 1.478, 0.335), (0.086, 1.462, 0.345), 0.010), ((0.136, 1.482, 0.300), (0.096, 1.468, 0.300), 0.011)])))
    crest = mirror(union(*_spines([((0.120, 1.592, 0.020), (0.176, 1.632, -0.125), 0.028), ((0.058, 1.620, -0.020), (0.074, 1.690, -0.165), 0.026)])))
    f = union(union(shell_, mount, crest, k=0.014), under, neck, k=0.022)
    f = union(f, union(chelicera, mandible, cusps, lower), k=0.008)
    feelers = mirror(tube([(0.080, 1.560, 0.300, 0.0095), (0.130, 1.640, 0.420, 0.0068), (0.205, 1.660, 0.540, 0.0050), (0.290, 1.600, 0.640, 0.0026)], k=0.006))
    eyes = union(
        mirror(ellipsoid((0.0165, 1.650, 0.196), (0.0125, 0.0115, 0.0125))),
        *[mirror(ellipsoid(c, (r, r, r))) for c, r in (((0.128, 1.579, 0.268), 0.0105), ((0.143, 1.574, 0.250), 0.0095), ((0.150, 1.569, 0.230), 0.0085))])
    lo, hi = _box_of((-0.21, 0.21), (1.26, 1.71), (-0.18, 0.44))
    return Part("XenomorphUnified", [
        Layer(f, lo, hi, "chitin", _plate_color, 2300, 0.0044),
        Layer(displace(feelers, lambda p: 0.0010 * np.sin(p[:, 2] * 420)), (-0.30, 1.54, 0.28), (0.30, 1.68, 0.65), "chitin", JOINT * 1.4, 220, 0.0024),
        Layer(eyes, (-0.17, 1.55, 0.17), (0.17, 1.67, 0.29), "gunmetal", (1.0, 0.62, 0.30), 260, 0.0022),
    ], part=1)


def _pincer(wrist):
    """Chela: swollen palm, a fixed finger and a hinged finger, both with crushing teeth."""
    w = np.asarray(wrist, np.float32)
    at = lambda x, y, z: tuple(w + np.array([x, y, z], np.float32))
    palm = union(
        tube([(*at(0, 0.015, 0), 0.028), (*at(0.004, -0.045, 0.006), 0.046), (*at(0.004, -0.115, 0.010), 0.050), (*at(0.0, -0.160, 0.012), 0.038)], k=0.02),
        ellipsoid(at(0.010, -0.085, 0.012), (0.044, 0.075, 0.066)), k=0.02)
    fixed = tube([(*at(0, -0.140, -0.026), 0.030), (*at(-0.004, -0.225, -0.040), 0.022), (*at(-0.012, -0.300, -0.018), 0.012), (*at(-0.016, -0.332, 0.002), 0.003)], k=0.010)
    moving = tube([(*at(0, -0.135, 0.054), 0.027), (*at(-0.002, -0.215, 0.082), 0.021), (*at(-0.010, -0.290, 0.058), 0.012), (*at(-0.016, -0.326, 0.028), 0.003)], k=0.010)
    teeth = [ellipsoid(at(-0.004 - 0.02 * t, -0.185 - 0.09 * t, z), (0.007, 0.008, 0.008)) for t in (0.0, 0.33, 0.66, 1.0) for z in (-0.019 + 0.010 * t, 0.061 - 0.014 * t)]
    knobs = [ellipsoid(at(0.028, -0.030 - 0.030 * k, 0.050 + 0.012 * np.sin(k)), (0.010, 0.010, 0.010)) for k in range(4)]
    return union(union(palm, fixed, moving, k=0.012), *teeth, *knobs, k=0.006)


def _stalker_limbs(left):
    side = (lambda f: f) if left else flip
    k = 1 if left else 0
    ext = lambda x: x if left else (-x[1], -x[0])

    sh, el, wr = (0.300, 1.325, 0.040), (0.372, 1.020, -0.040), (0.345, 0.735, 0.040)
    arm = union(_segment(sh, el, 0.060, 0.056, 0.040), _segment(el, wr, 0.044, 0.050, 0.030), k=0.012)
    pauldron = displace(ellipsoid((0.322, 1.300, 0.030), (0.066, 0.110, 0.078), (0, 0, 0.22)), lambda p: 0.006 * np.sin(p[:, 1] * 95))
    thorns = _spines([
        (el, (0.415, 1.085, -0.165), 0.026), ((0.385, 1.13, -0.030), (0.440, 1.155, -0.095), 0.016),
        ((0.372, 0.92, -0.045), (0.405, 0.925, -0.120), 0.015), ((0.364, 0.83, -0.020), (0.395, 0.830, -0.085), 0.013)])
    f = union(union(arm, pauldron, k=0.010), *thorns, k=0.010)
    f = union(f, _pincer(wr), k=0.010)
    f = displace(f, lambda p: _granules(p, 0.0026, 70, 9.0) + 0.0022 * np.sin((p[:, 1] + p[:, 2] * 0.4) * 130) * bump(p[:, 1], 1.02, 0.03))
    lo, hi = _box_of(ext((0.22, 0.47)), (0.37, 1.45), (-0.19, 0.16))
    out = [Part("XenomorphUnified", [Layer(side(f), lo, hi, "chitin", _plate_color, 1500, 0.0044)], part=2 + k)]

    hip, kn, an, toe = (0.160, 0.765, -0.020), (0.215, 0.450, 0.170), (0.208, 0.175, -0.130), (0.200, 0.045, 0.045)
    leg = union(_segment(hip, kn, 0.088, 0.078, 0.050), _segment(kn, an, 0.054, 0.052, 0.032), _segment(an, toe, 0.036, 0.034, 0.028), k=0.012)
    cuisse = displace(ellipsoid((0.205, 0.630, 0.075), (0.066, 0.175, 0.074), (0.54, 0, 0.12)), lambda p: 0.007 * np.sin((p[:, 1] - 0.6 * p[:, 2]) * 62))
    patella = ellipsoid((0.215, 0.462, 0.200), (0.046, 0.066, 0.036), (0.35, 0, 0))
    thorns = _spines([
        ((0.215, 0.470, 0.215), (0.225, 0.555, 0.300), 0.022), (an, (0.212, 0.275, -0.245), 0.024),
        ((0.232, 0.36, 0.085), (0.275, 0.375, 0.030), 0.014), ((0.228, 0.29, 0.015), (0.268, 0.305, -0.045), 0.013)])
    claws = []
    for x, z, r in ((-0.044, 0.165, 0.021), (0.044, 0.165, 0.021), (0.0, -0.045, 0.016)):
        b = np.array(toe) + np.array([x, -0.010, z], np.float32) * 0.45
        claws.append(tube([(*toe, 0.028), (*b, r), (toe[0] + x * 0.95, 0.030, toe[2] + z * 0.72, r * 0.72), (toe[0] + x * 1.15, 0.002, toe[2] + z, 0.0025)], k=0.008))
    f = union(union(leg, cuisse, patella, k=0.012), *thorns, *claws, k=0.009)
    f = displace(f, lambda p: _granules(p, 0.0026, 70, 12.0))
    lo, hi = _box_of(ext((0.05, 0.31)), (-0.01, 0.87), (-0.26, 0.32))
    out.append(Part("XenomorphUnified", [Layer(side(f), lo, hi, "chitin", _plate_color, 1500, 0.0046)], part=4 + k))
    return out


def _tail_beads(points):
    """Metasoma: each segment is a faceted barrel with paired dorsal carinae."""
    beads = []
    pts = np.asarray(points, np.float32)
    for a, b in zip(pts[:-1], pts[1:]):
        d = b[:3] - a[:3]
        q = lambda t, r: (*(a[:3] + d * t), r * (a[3] * (1 - t) + b[3] * t))
        up = np.array([0, 1, 0], np.float32) * a[3]
        beads.append(tube([q(0.02, 0.66), q(0.20, 0.98), q(0.75, 1.10), q(0.98, 0.72)], k=0.012))
        for x in (-0.55, 0.55):
            off = up * 0.80 + np.array([x * a[3], 0, 0], np.float32)
            s, e = a[:3] + d * 0.16 + off, a[:3] + d * 0.92 + off * 1.12 + up * 0.12
            beads.append(tube([(*s, 0.008), (*e, 0.013)]))
    return union(*beads, k=0.007)


def _stalker_tail():
    root = _tail_beads([(0, 0.780, -0.10, 0.082), (0, 0.795, -0.36, 0.078), (0, 0.822, -0.62, 0.072), (0, 0.845, -0.89, 0.066), (0, 0.862, -1.16, 0.061)])
    root = union(root, tube([(0, 0.775, -0.02, 0.080), (0, 0.782, -0.16, 0.080)]), k=0.02)
    tip = _tail_beads([(0, 0.858, -1.13, 0.060), (0, 0.900, -1.36, 0.057), (0, 0.985, -1.56, 0.054), (0, 1.105, -1.72, 0.050)])
    bulb = union(ellipsoid((0, 1.205, -1.775), (0.062, 0.092, 0.068), (-0.25, 0, 0)), ellipsoid((0, 1.120, -1.735), (0.036, 0.040, 0.036)), k=0.03)
    sting = tube([(0, 1.275, -1.775, 0.036), (0, 1.350, -1.730, 0.022), (0, 1.385, -1.640, 0.012), (0, 1.365, -1.555, 0.002)], k=0.012)
    tip = union(tip, union(bulb, sting, k=0.02), k=0.012)
    rough = lambda p: _granules(p, 0.0028, 60, 15.0)
    return [
        Part("XenomorphUnified", [Layer(displace(root, rough), (-0.11, 0.66, -1.25), (0.11, 0.98, 0.08), "chitin", _plate_color, 950, 0.0052)], part=6),
        Part("XenomorphUnified", [Layer(displace(tip, rough), (-0.09, 0.76, -1.87), (0.09, 1.42, -1.05), "chitin", _plate_color, 1050, 0.0050)], part=7),
    ]


class stalker:
    """Upright hive arthropod."""

    TRI_SCALE = 0.72
    LOD = ("XenomorphLod", 0.130)

    @staticmethod
    def parts():
        return [_stalker_torso(), _stalker_head(), *_stalker_limbs(False), *_stalker_limbs(True), *_stalker_tail()]
