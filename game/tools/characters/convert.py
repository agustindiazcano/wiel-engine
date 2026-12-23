"""Converts Microsoft Rocketbox avatars (MIT) into the engine's textured character format.

    python -m venv venv && venv/bin/pip install bpy numpy pillow etcpak
    venv/bin/python tools/characters/convert.py <Rocketbox>/Assets/Avatars/Professions assets/characters [NAME..]

Per character it writes `<name>.chr` (skinned mesh, three LODs) and `<name>.tex` (BC1 color,
BC3 normal + roughness). The layouts are documented in `characters.rs` of the engine.
"""

import math
import struct
import sys
from pathlib import Path

import bpy
import etcpak
import numpy as np
from PIL import Image

# Avatar, texture prefix, color variant and texture size (color; details use half).
CHARACTERS = {
    "officer": ("Police_Male_02", "m158", "", 2048),
    "marine": ("Military_Male_03", "sm004", "_acu", 2048),
    "scientist_m": ("Medical_Male_03", "m153", "", 1024),
    "scientist_f": ("Medical_Female_02", "f153", "", 1024),
    "worker": ("Construction_Male_08", "m108", "", 1024),
}
LODS = (1.0, 0.35, 0.10)
COLOR, DETAIL = 2048, 1024
# Material suffix -> (layer, x, y, size) inside a 2048 atlas layer.
ATLAS = {
    "body": (0, 0, 0, 2048),
    "head": (1, 0, 0, 1024),
    "helmet": (1, 1024, 0, 1024),
    "equipment": (1, 0, 1024, 1024),
    "pistol": (1, 1024, 1024, 512),
    "stetoskop": (1, 1024, 1024, 512),
    "opacity": (1, 1536, 1024, 512),
}

# Skeleton shared with src/game/models/soldier.rs and src/game/soldier.rs.
UPPER_ARM, FOREARM, THIGH, SHIN, BOOT = 0.29, 0.26, 0.42, 0.41, 0.09
HIP = THIGH + SHIN + BOOT
BODY, HEAD, HIPS, RU, RFU, RF, LU, LFU, LF, LT, LS, RT, RS = range(13)
BONES = 13


def unit(v):
    return v / np.linalg.norm(v)


def frame(origin, direction, face):
    """Same convention as `limb`: -Y runs along `direction`, +Z leans toward `face`."""
    y = -unit(direction)
    z = unit(face - y * np.dot(face, y))
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = np.cross(y, z), y, z, origin
    return m


def move(p):
    m = np.eye(4)
    m[:3, 3] = p
    return m


def rot(axis, angle):
    x, y, z = unit(np.asarray(axis, float))
    c, s = math.cos(angle), math.sin(angle)
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    m = np.eye(4)
    m[:3, :3] = np.eye(3) + s * k + (1 - c) * k @ k
    return m


def scale(x, y, z):
    return np.diag([x, y, z, 1.0])


def bind_pose(shoulder, neck):
    """T-pose of the engine skeleton, standing at the origin and facing +Z."""
    hips = move([0, HIP, 0])
    out = [None] * BONES
    out[BODY], out[HIPS], out[HEAD] = hips, hips, hips @ move(neck)
    pole = np.array([0.0, 0.86, -0.50])
    for side, (u, fu, f, t, s) in ((-1, (RU, RFU, RF, RT, RS)), (1, (LU, LFU, LF, LT, LS))):
        sh = hips[:3, 3] + shoulder * [side, 1, 1]
        d = np.array([side, 0.0, 0.0])
        out[u] = frame(sh, d, pole)
        out[fu] = frame(sh + d * UPPER_ARM, d, pole)
        out[f] = frame(sh + d * UPPER_ARM, d, np.array([0.0, -1.0, 0.0]))
        out[t] = hips @ rot([0, 1, 0], side * 0.10) @ move([side * 0.098, 0, 0]) @ rot([0, 0, 1], side * 0.045)
        out[s] = out[t] @ move([0, -THIGH, 0])
    return out


def retarget(joints):
    """Per source bone: matrix to the T-pose, plus its engine bones."""
    j = {k.replace("Bip01 ", ""): v for k, v in joints.items()}
    pelvis = j["Pelvis"]
    lift = np.array([0, HIP - pelvis[1], 0])
    shoulder = j["L UpperArm"] - pelvis
    neck = (j["Neck"] + j["Head"]) * 0.5 - pelvis
    neck[0] = 0
    bind = bind_pose(shoulder, neck)
    up = move(lift)
    maps = {k: (up, [(HEAD, 1.0)]) for k in j}
    maps["Pelvis"] = (up, [(HIPS, 1.0)])
    maps["Spine"] = (up, [(HIPS, 0.5), (BODY, 0.5)])
    for k in ("Spine1", "Spine2", "L Clavicle", "R Clavicle"):
        maps[k] = (up, [(BODY, 1.0)])
    maps["Neck"] = (up, [(BODY, 0.5), (HEAD, 0.5)])
    for p, side, (u, fu, f, t, s) in (("R", -1, (RU, RFU, RF, RT, RS)), ("L", 1, (LU, LFU, LF, LT, LS))):
        sh, el, ha = (j[f"{p} {n}"] for n in ("UpperArm", "Forearm", "Hand"))
        # The elbow points away from the shoulder-hand line.
        axis = unit(ha - sh)
        pole = (el - sh) - axis * np.dot(el - sh, axis)
        knuckle = j[f"{p} Finger2"]
        hand_dir = unit(knuckle - ha)
        across = j[f"{p} Finger1"] - j[f"{p} Finger4"]
        palm = unit(np.cross(hand_dir, across))
        if palm[0] * side > 0:
            palm = -palm
        stretch = lambda src, dst: scale(1, dst / src, 1)
        lu, lf = np.linalg.norm(el - sh), np.linalg.norm(ha - el)
        maps[f"{p} UpperArm"] = (bind[u] @ stretch(lu, UPPER_ARM) @ np.linalg.inv(frame(sh, el - sh, pole)), [(u, 1.0)])
        flat = bind[fu] @ stretch(lf, FOREARM) @ np.linalg.inv(frame(el, ha - el, pole))
        twist = bind[f] @ stretch(lf, FOREARM) @ np.linalg.inv(frame(el, ha - el, palm))
        maps[f"{p} Forearm"] = ((flat, twist, el, ha), (fu, f))
        hand = bind[f] @ move([0, -FOREARM, 0]) @ np.linalg.inv(frame(ha, hand_dir, palm))
        maps[f"{p} Hand"] = (hand, [(f, 1.0)])
        # Closed hand: the right one wraps a pistol grip, the left one cups a handguard.
        flex = {"R": {1: (12, 30, 22), 2: (52, 62, 35), 3: (56, 64, 35), 4: (60, 62, 35)},
                "L": {1: (30, 42, 28), 2: (33, 45, 30), 3: (37, 46, 30), 4: (42, 46, 30)}}[p]
        bend = np.cross(hand_dir, palm)
        for n in range(5):
            m = hand.copy()
            for k in range(3):
                name = f"{p} Finger{n}" + ("" if k == 0 else str(k))
                at = j[name]
                if n == 0:
                    along = j[f"{p} Finger02"] - j[f"{p} Finger0"]
                    r = np.eye(4) if k else rot(np.cross(across, palm), math.radians(30))
                    r = r @ rot(np.cross(along, palm), math.radians((14, 18, 22)[k]))
                else:
                    r = rot(bend, math.radians(flex[n][k]))
                m = m @ move(at) @ r @ move(-at)
                maps[name] = (m, [(f, 1.0)])
        hp, kn, an, toe = (j[f"{p} {n}"] for n in ("Thigh", "Calf", "Foot", "Toe0"))
        ahead = np.array([0.0, 0.0, 1.0])
        maps[f"{p} Thigh"] = (bind[t] @ stretch(np.linalg.norm(kn - hp), THIGH) @ np.linalg.inv(frame(hp, kn - hp, ahead)), [(t, 1.0)])
        maps[f"{p} Calf"] = (bind[s] @ stretch(np.linalg.norm(an - kn), SHIN) @ np.linalg.inv(frame(kn, an - kn, ahead)), [(s, 1.0)])
        point = (toe - an) * [1, 0, 1]
        foot = bind[s] @ move([0, -SHIN, 0]) @ scale(1, BOOT / an[1], 1) @ np.linalg.inv(frame(an, np.array([0.0, -1.0, 0.0]), point))
        maps[f"{p} Foot"] = maps[f"{p} Toe0"] = (foot, [(s, 1.0)])
    return maps, bind, shoulder, neck


def to_engine(v):
    """Blender (Z up, facing -Y) to engine (Y up, facing +Z)."""
    return np.stack([v[..., 0], v[..., 2], -v[..., 1]], -1)


def extract(obj, maps, skip_opacity):
    """Posed, welded vertices and triangles of one mesh object."""
    mesh = obj.data
    mesh.calc_loop_triangles()
    world = np.array(obj.matrix_world)
    names = [g.name.replace("Bip01 ", "") for g in obj.vertex_groups]
    co = to_engine(np.array([(world @ [*v.co, 1.0])[:3] for v in mesh.vertices]))
    basis = np.linalg.inv(world[:3, :3]).T
    pos, nmat = np.zeros_like(co), np.zeros((len(co), 3, 3))
    skin = np.zeros((len(co), BONES))
    for i, v in enumerate(mesh.vertices):
        groups = [(names[g.group], g.weight) for g in v.groups if g.weight > 1e-4 and names[g.group] in maps]
        if not groups:
            # Rigid accessories without a known bone follow the nearest large one.
            groups = [("Head" if co[i][1] > 1.5 else "Spine2", 1.0)]
        total = sum(w for _, w in groups)
        m = np.zeros((4, 4))
        for name, w in groups:
            w /= total
            mat, bones = maps[name]
            if isinstance(mat, tuple):
                # Forearm twist grows from the elbow hinge to the wrist.
                flat, twist, el, ha = mat
                k = np.clip(np.dot(co[i] - el, ha - el) / np.dot(ha - el, ha - el), 0, 1)
                m += w * ((1 - k) * flat + k * twist)
                skin[i, bones[0]] += w * (1 - k)
                skin[i, bones[1]] += w * k
            else:
                m += w * mat
                for b, bw in bones:
                    skin[i, b] += w * bw
        pos[i] = (m @ [*co[i], 1.0])[:3]
        nmat[i] = np.linalg.inv(m[:3, :3]).T
    uv = mesh.uv_layers[0].data
    slots = [m.name.rsplit("_", 1)[-1] for m in mesh.materials]
    seen, verts, tris = {}, [], []
    for t in mesh.loop_triangles:
        # Hair cards need alpha, which this format does not store.
        if skip_opacity and slots[t.material_index] == "opacity":
            continue
        layer, ax, ay, size = ATLAS[slots[t.material_index]]
        tri = []
        for k, (li, vi) in enumerate(zip(t.loops, t.vertices)):
            n = nmat[vi] @ to_engine(basis @ np.array(t.split_normals[k]))
            n = unit(n) if np.linalg.norm(n) > 1e-6 else np.array([0.0, 1.0, 0.0])
            u, v = uv[li].uv
            u, v = np.clip(u, 0, 1), np.clip(1 - v, 0, 1)
            # Half a texel of the small atlas mips keeps neighbors from bleeding in.
            pad = 0.0 if size == COLOR else 2.0
            u = (ax + pad + u * (size - 2 * pad)) / COLOR
            v = (ay + pad + v * (size - 2 * pad)) / COLOR
            key = (vi, layer, round(u * 65535), round(v * 65535), *np.round(n * 40).astype(int))
            if key not in seen:
                seen[key] = len(verts)
                verts.append((vi, layer, key[2], key[3], n))
            tri.append(seen[key])
        tris.append(tri)
    packed = bytearray()
    arm = np.zeros(len(verts), bool)
    for i, (vi, layer, u, v, n) in enumerate(verts):
        top = np.argsort(-skin[vi])[:4]
        w = skin[vi][top] / skin[vi][top].sum()
        q = np.round(w * 255).astype(int)
        q[0] += 255 - q.sum()
        arm[i] = skin[vi][RU : LF + 1].sum() > 0.98
        packed += struct.pack("<3f4b2H4B4B", *pos[vi], *np.round(n * 127).astype(int), layer, u, v, *top, *q)
    tris = np.array(tris)
    arms = arm[tris].all(1)
    # First-person view draws only the leading arm triangles.
    return packed, len(verts), np.concatenate([tris[arms], tris[~arms]]), int(arms.sum()) * 3


def curl(n):
    """Mismatch of a normal map read as a DirectX (green down) height gradient."""
    g = n[..., :2] / np.maximum(n[..., 2:], 0.2)
    dx, dy = np.gradient(g[..., 1], axis=1), np.gradient(g[..., 0], axis=0)
    return np.abs(dy - dx).mean(), np.abs(dy + dx).mean()


def mips(img, encode, srgb=False, renorm=False):
    out = b""
    a = img.astype(np.float32) / 255
    if srgb:
        a[..., :3] **= 2.2
    while True:
        b = a.copy()
        if srgb:
            b[..., :3] **= 1 / 2.2
        out += encode(np.clip(b * 255 + 0.5, 0, 255).astype(np.uint8))
        if a.shape[0] == 4:
            return out
        a = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4
        if renorm:
            xy = a[..., [3, 1]] * 2 - 1
            a[..., [3, 1]] = xy / np.maximum(1, np.linalg.norm(xy, axis=-1, keepdims=True)) * 0.5 + 0.5


def navy_cloth(paint):
    """Dyes the gray cloth navy; skin, lettering, gloves and boots (bottom rows) keep their color."""
    a = paint.astype(np.float32)
    spread = a.max(-1) - a.min(-1)
    k = np.clip((34 - spread) / 14, 0, 1) * np.clip((105 - a.max(-1)) / 30, 0, 1)
    k[int(len(k) * 0.82) :] = 0
    dyed = a.mean(-1, keepdims=True) * np.array([0.72, 0.90, 1.35], np.float32)
    return np.clip(a + (dyed - a) * k[..., None], 0, 255).astype(np.uint8)


def textures(folder, prefix, tint, navy, target):
    color = np.zeros((2, COLOR, COLOR, 4), np.uint8)
    detail = np.zeros((2, DETAIL, DETAIL, 4), np.uint8)
    color[..., 3] = 255
    detail[:] = (200, 128, 0, 128)
    for part, (layer, x, y, size) in ATLAS.items():
        path = folder / f"{prefix}_{part}_color.tga"
        path = path if path.exists() else folder / f"{prefix}_{part}_color{tint}.tga"
        if not path.exists():
            continue
        load = lambda p, s: np.asarray(Image.open(p).convert("RGB").resize((s, s), Image.LANCZOS))
        paint = load(path, size)
        if navy and part == "body":
            paint = navy_cloth(paint)
        color[layer, y : y + size, x : x + size, :3] = paint
        s, x, y = size // 2, x // 2, y // 2
        if not (folder / f"{prefix}_{part}_specular.tga").exists():
            continue
        n = load(folder / f"{prefix}_{part}_normal.tga", s).astype(np.float32) / 127.5 - 1
        directx, opengl = curl(n)
        print(f"  {part}: normal map curl directx={directx:.4f} opengl={opengl:.4f}")
        if opengl < directx:
            n[..., 1] *= -1
        n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-3)
        spec = load(folder / f"{prefix}_{part}_specular.tga", s).max(-1) / 255.0
        rough = 0.92 - 0.62 * spec**0.75
        if part == "opacity":
            rough[:] = 0.14
        cell = detail[layer, y : y + s, x : x + s]
        cell[..., 0] = np.round(rough * 255)
        cell[..., 1] = np.round((n[..., 1] * 0.5 + 0.5) * 255)
        cell[..., 3] = np.round((n[..., 0] * 0.5 + 0.5) * 255)
    k = COLOR // target
    shrink = lambda a: a.reshape(len(a), a.shape[1] // k, k, a.shape[2] // k, k, 4).mean((2, 4)).round().astype(np.uint8)
    color, detail = shrink(color), shrink(detail)
    bc1 = lambda a: etcpak.compress_bc1(a.tobytes(), a.shape[1], a.shape[0])
    bc3 = lambda a: etcpak.compress_bc3(a.tobytes(), a.shape[1], a.shape[0])
    return b"".join(mips(c, bc1, srgb=True) for c in color) + b"".join(mips(d, bc3, renorm=True) for d in detail)


def convert(name, source, out):
    avatar, prefix, tint, size = CHARACTERS[name]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(source / avatar / "Export" / f"{avatar}.fbx"))
    obj = next(o for o in bpy.data.objects if o.type == "MESH")
    rig = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    joints = {b.name: to_engine(np.array(rig.matrix_world @ b.head_local)) for b in rig.data.bones}
    maps, bind, shoulder, neck = retarget(joints)
    for m in list(obj.modifiers):
        obj.modifiers.remove(m)
    verts, count, indices, ranges = bytearray(), 0, [], []
    for ratio in LODS:
        copy = obj.copy()
        copy.data = obj.data.copy()
        bpy.context.collection.objects.link(copy)
        if ratio < 1:
            d = copy.modifiers.new("lod", "DECIMATE")
            d.ratio = ratio
            bpy.context.view_layer.update()
            baked = bpy.data.meshes.new_from_object(copy.evaluated_get(bpy.context.evaluated_depsgraph_get()))
            copy.modifiers.clear()
            copy.data = baked
        packed, n, tris, arms = extract(copy, maps, name.startswith("scientist"))
        ranges.append((sum(len(i) for i in indices), tris.size, arms))
        indices.append((tris + count).ravel())
        verts += packed
        count += n
        print(f"  lod {ratio}: {len(tris)} triangles, {n} vertices")
    assert count <= 65535
    index = np.concatenate(indices).astype("<u2")
    data = struct.pack("<4s2I", b"WCH1", count, len(index))
    for r in ranges:
        data += struct.pack("<3I", *r)
    data += struct.pack("<6f", *shoulder, *neck)
    for m in bind:
        data += np.linalg.inv(m).T.astype("<f4").tobytes()  # column-major
    (out / f"{name}.chr").write_bytes(data + bytes(verts) + index.tobytes())
    (out / f"{name}.tex").write_bytes(textures(source / avatar / "Textures", prefix, tint, name == "officer", size))


if __name__ == "__main__":
    src, dst = Path(sys.argv[1]), Path(sys.argv[2])
    for character in sys.argv[3:] or CHARACTERS:
        print(character)
        convert(character, src, dst)
