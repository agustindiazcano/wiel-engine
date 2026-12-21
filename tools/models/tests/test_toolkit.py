import json
import struct
from pathlib import Path

import numpy as np

from wiel_models import export, sdf
from wiel_models.mesh import Layer, Part, build_part, decimate, is_closed, lathe, polygonize, split_non_manifold


def test_primitives_are_zero_on_their_surface():
    p = np.array([[0.5, 0, 0], [0, 0.3, 0]], np.float32)
    assert np.allclose(sdf.ellipsoid((0, 0, 0), (0.5, 0.3, 0.2))(p), 0, atol=1e-5)
    assert np.allclose(sdf.box((0, 0, 0), (1.0, 0.6, 0.4), 0.02)(p), 0, atol=1e-5)
    assert np.allclose(sdf.cylinder((0, -0.3, 0), (0, 0.3, 0), 0.5)(p), 0, atol=1e-5)
    assert np.allclose(sdf.rings([(-1, 0, 0, 0.5, 0.2), (1, 0, 0, 0.5, 0.2)])(p[:1]), 0, atol=1e-5)


def test_surface_is_closed_outward_and_accurate():
    f = sdf.ellipsoid((0.1, 0, 0), (0.2, 0.2, 0.2))
    v, t = polygonize(f, (-0.1, -0.2, -0.2), (0.3, 0.2, 0.2), 0.01)
    assert is_closed(t)
    volume = np.einsum("ij,ij->i", v[t[:, 0]], np.cross(v[t[:, 1]], v[t[:, 2]])).sum() / 6
    assert abs(volume - 4 / 3 * np.pi * 0.2**3) < 0.0005
    v2, t2 = decimate(v, t, 600)
    assert is_closed(t2) and len(t2) <= 620 and np.abs(f(v2.astype(np.float32))).max() < 0.004


def test_hidden_triangles_are_culled_and_hard_edges_stay_flat():
    a = Layer(sdf.box((0, 0, 0), (0.2, 0.2, 0.2), 0.004), (-0.1,) * 3, (0.1,) * 3, "paint", (0.5,) * 3, 400)
    b = Layer(sdf.box((0, 0, 0), (0.05, 0.05, 0.05), 0.004), (-0.03,) * 3, (0.03,) * 3, "paint", (0.5,) * 3, 200)
    outer, inner = build_part(Part("Crate", [a, b]))
    assert len(inner.indices) == 0
    fn = np.cross(*(outer.positions[outer.indices[:, k]] - outer.positions[outer.indices[:, 0]] for k in (1, 2)))
    big = np.linalg.norm(fn, axis=1) > 0.002
    unit = fn[big] / np.linalg.norm(fn[big], axis=1, keepdims=True)
    assert big.any() and (np.einsum("ij,ikj->ik", unit, outer.normals[outer.indices[big]]) > 0.79).all()


def test_glb_layout_and_stl_round_trip(tmp_path):
    layer = Layer(sdf.ellipsoid((0, 0, 0), (0.1, 0.2, 0.1)), (-0.1, -0.2, -0.1), (0.1, 0.2, 0.1), "wood", (0.4, 0.3, 0.2), 300, 0.01)
    ms = build_part(Part("Barrel", [layer]))
    export.write_glb(tmp_path / "a.glb", [("Barrel", ms, (0, 1, 0), sdf.rotation(0.3, 0.2, 0.1), (1, 2, 1))], {})
    raw = (tmp_path / "a.glb").read_bytes()
    magic, version, total = struct.unpack("<4sII", raw[:12])
    assert (magic, version, total) == (b"glTF", 2, len(raw))
    doc = json.loads(raw[20 : 20 + struct.unpack("<I", raw[12:16])[0]])
    assert doc["nodes"][0]["name"] == "Barrel" and doc["materials"][0]["name"] == "wood"
    assert abs(np.linalg.norm(doc["nodes"][0]["rotation"]) - 1) < 1e-6

    v, t = polygonize(layer.field, layer.lo, layer.hi, 0.01)
    export.write_stl(tmp_path / "a.stl", v, t)
    tri = export.read_stl(tmp_path / "a.stl")
    size = tri.reshape(-1, 3).max(0) - tri.reshape(-1, 3).min(0)
    assert len(tri) == len(t) and np.allclose(size, (200, 200, 400), atol=4)


def test_lathe_is_closed_and_outward():
    v, t = lathe([(0.5, -0.5), (0.5, 0.5)], 24)
    volume = np.einsum("ij,ij->i", v[t[:, 0]], np.cross(v[t[:, 1]], v[t[:, 2]])).sum() / 6
    assert is_closed(t) and 0.75 < volume < np.pi / 4


def test_solids_touching_along_an_edge_are_separated():
    v = np.array([[x, y, z] for x in (0, 1) for y in (0, 1) for z in (0, 1)], np.float64)
    quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    cube = np.array([t for a, b, c, d in quads for t in ((a, b, c), (a, c, d))])
    both = np.concatenate([v, v + (1, 1, 0)])
    merged, ids = np.unique(both, axis=0, return_inverse=True)
    t = ids.ravel()[np.concatenate([cube, cube + 8])]
    assert not is_closed(t)
    v2, t2 = split_non_manifold(merged, t, 1e-3)
    welded, ids = np.unique(v2.astype(np.float32), axis=0, return_inverse=True)
    assert len(t2) == 28 and len(welded) == 18 and is_closed(ids.ravel()[t2])


def test_committed_stl_files_are_closed_solids():
    files = sorted((Path(__file__).resolve().parents[3] / "assets/models/stl").glob("*.stl"))
    assert len(files) == 8
    for path in files:
        tri = export.read_stl(path)
        _, ids = np.unique(tri.reshape(-1, 3), axis=0, return_inverse=True)
        assert is_closed(ids.reshape(-1, 3)), path.name
        assert np.einsum("ij,ij->i", tri[:, 0], np.cross(tri[:, 1], tri[:, 2])).sum() > 0, path.name
