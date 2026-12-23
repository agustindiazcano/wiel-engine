"""Builds every model: `python -m wiel_models.build [--only NAME] [--out DIR]`."""

import argparse
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

from . import export
from .mesh import build_part, decimate, drop_fragments, is_closed, polygonize, split_non_manifold
from .sdf import rotation, union

ROOT = Path(__file__).resolve().parents[3]
NOTE = "Original design generated from signed distance fields. No third-party geometry."


def catalog():
    from . import creatures, marine, props

    return {"marine": marine, "infected": creatures.infected, "stalker": creatures.stalker, **props.MODELS}


def _node_name(part):
    return part.name if part.part is None else f"{part.name}.part{part.part}"


def _build_node(args):
    model, index, scale = args
    part = catalog()[model].parts()[index]
    meshes = build_part(part, scale)
    if part.flip_x:
        for m in meshes:
            m.positions = m.positions * np.array([-1, 1, 1], np.float32)
            m.normals = m.normals * np.array([-1, 1, 1], np.float32)
            m.indices = m.indices[:, ::-1]
    return meshes


def _instances(model):
    """Every placed part of the assembled figure: (part, offset)."""
    module = catalog()[model]
    parts = module.parts()
    by_name = {p.name: p for p in parts}
    return [(p, p.offset) for p in parts] + [(by_name[n], off) for n, _, off in getattr(module, "MIRRORED", [])]


def build_stl(args):
    """One watertight solid: the union of all fields, meshed directly and then decimated."""
    model, out = args
    module = catalog()[model]
    fields, lo, hi = [], np.full(3, np.inf), np.full(3, -np.inf)
    for part, offset in _instances(model):
        inv, off = rotation(*part.rot), np.asarray(offset, np.float32)
        size = np.asarray(part.scale, np.float32) * np.array([-1 if part.flip_x else 1, 1, 1], np.float32)
        layers = [layer for layer in part.layers if layer.print_solid]
        a = np.min([layer.lo for layer in layers], axis=0)
        b = np.max([layer.hi for layer in layers], axis=0)
        corners = np.array([[x, y, z] for x in (a[0], b[0]) for y in (a[1], b[1]) for z in (a[2], b[2])]) * size
        world = corners @ inv.T + off
        wlo, whi = world.min(0), world.max(0)
        lo, hi = np.minimum(lo, wlo), np.maximum(hi, whi)
        f = union(*[layer.field for layer in layers])
        fields.append((lambda p, f=f, inv=inv, off=off, size=size: f(((p - off) @ inv) / size) * np.abs(size).min(), (wlo + whi) / 2, (whi - wlo) / 2))

    def scene(p):
        # Skip parts whose bounding box is far from the whole batch.
        c, r = (p.min(0) + p.max(0)) / 2, (p.max(0) - p.min(0)) / 2
        out = np.full(len(p), 1.0, np.float32)
        for f, bc, bh in fields:
            gap = np.linalg.norm(np.maximum(np.abs(c - bc) - r - bh, 0))
            box_d = np.linalg.norm(np.maximum(np.abs(p - bc) - bh, 0), axis=1)
            near = box_d < 0.06
            if gap < 0.06 and near.any():
                out[near] = np.minimum(out[near], f(p[near]))
            out[~near] = np.minimum(out[~near], box_d[~near] + 0.01)
        return out

    size = float((hi - lo).max())
    v, t = polygonize(scene, lo, hi, size / getattr(module, "STL_CELLS", 420))
    v, t = drop_fragments(v, t, 0.002)
    v, t = decimate(v, t, getattr(module, "STL_TRIS", 36_000))
    v, t = split_non_manifold(v, t, 1e-4)
    v[:, 1] -= v[:, 1].min()
    export.write_stl(out / "stl" / f"{model}.stl", v, t)
    return model, len(t), is_closed(t), (v.max(0) - v.min(0)) * 1000


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--only", action="append", help="model name (repeatable)")
    ap.add_argument("--out", type=Path, default=ROOT / "assets" / "models")
    ap.add_argument("--no-stl", action="store_true")
    args = ap.parse_args()
    (args.out / "stl").mkdir(parents=True, exist_ok=True)
    start = time.time()
    models = {k: v for k, v in catalog().items() if not args.only or k in args.only}
    with ProcessPoolExecutor() as pool:
        jobs = {}
        for name, module in models.items():
            for i, part in enumerate(module.parts()):
                jobs[name, i, None] = pool.submit(_build_node, (name, i, getattr(module, "TRI_SCALE", 1.0)))
                if hasattr(module, "LOD"):
                    jobs[name, i, "lod"] = pool.submit(_build_node, (name, i, module.LOD[1]))
        stl = [] if args.no_stl else [pool.submit(build_stl, (m, args.out)) for m in models]
        for name, module in models.items():
            nodes, parts = [], module.parts()
            for i, part in enumerate(parts):
                nodes.append((_node_name(part), jobs[name, i, None].result(), part.offset, rotation(*part.rot), part.scale))
            for source, node, offset in getattr(module, "MIRRORED", []):
                ms = next(n[1] for n in nodes if n[0] == source)
                nodes.append((node, ms, offset, np.eye(3), (1, 1, 1)))
            if hasattr(module, "LOD"):
                for i, part in enumerate(parts):
                    nodes.append((_node_name(part).replace(part.name, module.LOD[0]), jobs[name, i, "lod"].result(), (0, 0, 0), np.eye(3), (1, 1, 1)))
            export.write_glb(args.out / f"{name}.glb", nodes, {"note": NOTE})
            for label, ms, *_ in nodes:
                print(f"{name:10} {label:28} {sum(len(m.indices) for m in ms):6} tris {sum(len(m.positions) for m in ms):6} verts")
        for job in stl:
            model, tris, closed, size = job.result()
            print(f"{model:10} stl {tris:6} tris closed={closed} size_mm={np.round(size).astype(int).tolist()}")
            if not closed:
                raise SystemExit(f"{model}.stl is not watertight")
    print(f"done in {time.time() - start:.1f} s")


if __name__ == "__main__":
    main()
