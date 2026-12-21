"""Binary glTF 2.0 and STL writers."""

import json
import struct

import numpy as np

# glTF fallback look for generic viewers; the engine maps the names to its own PBR textures.
MATERIALS = {
    "stone": (0.9, 0.0), "wood": (0.8, 0.0), "cloth": (0.95, 0.0), "plain": (0.55, 0.0), "paint": (0.5, 0.1),
    "concrete": (0.9, 0.0), "resin": (0.35, 0.0), "skin": (0.55, 0.0), "gunmetal": (0.4, 0.75), "rock": (0.85, 0.0),
    "camo": (0.95, 0.0), "chitin": (0.25, 0.0),
}
# Colors the engine applies per instance. Viewers need them here; the engine ignores the factor and
# everything after the dot in a material name.
BASE_COLOR = {"chitin": [0.11, 0.115, 0.13, 1.0], "paint.drum": [0.16, 0.22, 0.14, 1.0], "rock.gray": [0.33, 0.32, 0.30, 1.0]}


def _quaternion(m):
    w = np.sqrt(max(0.0, 1 + m[0, 0] + m[1, 1] + m[2, 2])) / 2
    x = np.copysign(np.sqrt(max(0.0, 1 + m[0, 0] - m[1, 1] - m[2, 2])) / 2, m[2, 1] - m[1, 2])
    y = np.copysign(np.sqrt(max(0.0, 1 - m[0, 0] + m[1, 1] - m[2, 2])) / 2, m[0, 2] - m[2, 0])
    z = np.copysign(np.sqrt(max(0.0, 1 - m[0, 0] - m[1, 1] + m[2, 2])) / 2, m[1, 0] - m[0, 1])
    q = np.array([x, y, z, w])
    return [float(k) for k in q / np.linalg.norm(q)]


def write_glb(path, nodes, extras):
    """`nodes`: list of (name, [Mesh], translation, rotation matrix, scale). One primitive per material."""
    blob, views, accessors, meshes, out_nodes = bytearray(), [], [], [], []
    names = sorted({m.material for _, ms, *_ in nodes for m in ms})

    def accessor(data, kind, ctype, target, normalized=False, bounds=False):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": data.nbytes, "target": target})
        blob.extend(data.tobytes())
        a = {"bufferView": len(views) - 1, "componentType": ctype, "count": len(data), "type": kind}
        if normalized:
            a["normalized"] = True
        if bounds:
            a["min"], a["max"] = [float(x) for x in data.min(0)], [float(x) for x in data.max(0)]
        accessors.append(a)
        return len(accessors) - 1

    for name, ms, offset, rot, scale in nodes:
        prims = []
        for mat in sorted({m.material for m in ms}):
            group = [m for m in ms if m.material == mat]
            base = np.cumsum([0] + [len(m.positions) for m in group])
            idx = np.concatenate([m.indices.reshape(-1) + b for m, b in zip(group, base)])
            assert base[-1] < 65535, f"{name}: too many vertices for u16 indices"
            pos = np.concatenate([m.positions for m in group]).astype("<f4")
            nrm = np.concatenate([m.normals for m in group]).astype("<f4")
            nrm /= np.linalg.norm(nrm, axis=1, keepdims=True)
            rgb = np.concatenate([m.colors for m in group])
            rgba = np.round(np.column_stack([rgb, np.ones(len(rgb))]) * 255).astype("u1")
            prims.append({
                "attributes": {
                    "POSITION": accessor(pos, "VEC3", 5126, 34962, bounds=True),
                    "NORMAL": accessor(nrm, "VEC3", 5126, 34962),
                    "COLOR_0": accessor(rgba, "VEC4", 5121, 34962, normalized=True),
                },
                "indices": accessor(idx.astype("<u2"), "SCALAR", 5123, 34963),
                "material": names.index(mat),
            })
        meshes.append({"name": name, "primitives": prims})
        node = {"name": name, "mesh": len(meshes) - 1}
        if any(offset):
            node["translation"] = [float(x) for x in offset]
        if not np.allclose(rot, np.eye(3)):
            node["rotation"] = _quaternion(np.asarray(rot, np.float64))
        if any(k != 1 for k in scale):
            node["scale"] = [float(k) for k in scale]
        out_nodes.append(node)

    while len(blob) % 4:
        blob.append(0)
    # LOD nodes stay out of the default scene so viewers only show the detailed model.
    visible = [i for i, n in enumerate(out_nodes) if "Lod" not in n["name"]]
    doc = {
        "asset": {"version": "2.0", "generator": "wiel-engine tools/models", "extras": extras},
        "scene": 0,
        "scenes": [{"nodes": visible}],
        "nodes": out_nodes,
        "meshes": meshes,
        "materials": [
            {"name": n, "pbrMetallicRoughness": {"roughnessFactor": MATERIALS[n.split(".")[0]][0], "metallicFactor": MATERIALS[n.split(".")[0]][1], "baseColorFactor": BASE_COLOR.get(n, [1.0] * 4)}}
            for n in names
        ],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
    }
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    total = 12 + 8 + len(js) + 8 + len(blob)
    with open(path, "wb") as fh:
        fh.write(struct.pack("<4sII", b"glTF", 2, total))
        fh.write(struct.pack("<I4s", len(js), b"JSON") + js)
        fh.write(struct.pack("<I4s", len(blob), b"BIN\0") + blob)


def write_stl(path, v, t):
    """Binary STL in millimeters, Z up (the convention of CAD tools and slicers)."""
    p = np.column_stack([v[:, 0], -v[:, 2], v[:, 1]]) * 1000.0
    a, b, c = (p[t[:, k]] for k in range(3))
    n = np.cross(b - a, c - a)
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-20)
    rec = np.zeros(len(t), dtype=[("n", "<f4", 3), ("v", "<f4", (3, 3)), ("attr", "<u2")])
    rec["n"], rec["v"] = n, np.stack([a, b, c], axis=1)
    with open(path, "wb") as fh:
        fh.write(b"wiel-engine binary STL, millimeters, Z up".ljust(80, b" "))
        fh.write(struct.pack("<I", len(t)))
        fh.write(rec.tobytes())


def read_stl(path):
    with open(path, "rb") as fh:
        fh.seek(80)
        n = struct.unpack("<I", fh.read(4))[0]
        rec = np.frombuffer(fh.read(), dtype=[("n", "<f4", 3), ("v", "<f4", (3, 3)), ("attr", "<u2")])
    assert len(rec) == n, "truncated STL"
    return rec["v"]
