"""Turns fields into engine-ready meshes: narrow-band surface nets, decimation, normals, AO."""

from collections import Counter
from dataclasses import dataclass, field
from typing import Callable, Optional

import numpy as np
from scipy import sparse
from scipy.sparse import csgraph

BLOCK = 8
# Cosine below which a corner is shaded flat. Soft materials keep smooth normals much longer.
HARD_CREASE, SOFT_CREASE = 0.80, 0.45
SOFT = {"cloth", "camo", "skin", "chitin", "resin"}


@dataclass
class Layer:
    """One closed surface with a single engine material."""

    field: Callable
    lo: tuple
    hi: tuple
    material: str
    color: object  # linear RGB triple or callable (points, normals) -> (N, 3)
    tris: int
    res: float = 0.004
    # Not part of the printable solid (thin or purely visual surfaces).
    print_solid: bool = True
    # Optional hand-built topology returning a closed (vertices, triangles) pair on the surface.
    topology: Optional[Callable] = None


@dataclass
class Mesh:
    positions: np.ndarray
    normals: np.ndarray
    colors: np.ndarray
    indices: np.ndarray
    material: str = ""


@dataclass
class Part:
    """A rigid piece of a model. `name` is the engine `MeshId`, `part` its GPU animation bone."""

    name: str
    layers: list
    part: Optional[int] = None
    grounded: bool = False
    # Assembled pose used by viewers and by the STL export; the engine ignores it.
    offset: tuple = (0.0, 0.0, 0.0)
    rot: tuple = (0.0, 0.0, 0.0)
    flip_x: bool = False
    # Display size for unit-sized props that the engine scales per instance.
    scale: tuple = (1.0, 1.0, 1.0)
    occluders: list = field(default_factory=list)


def polygonize(f, lo, hi, res):
    """Marching cubes evaluated only in blocks that can contain the surface."""
    from skimage.measure import marching_cubes

    lo = np.asarray(lo, np.float32) - res * 2
    n = np.ceil((np.asarray(hi, np.float32) + res * 2 - lo) / res / BLOCK).astype(int)
    centers = (np.stack(np.meshgrid(*[np.arange(k) for k in n], indexing="ij"), -1).reshape(-1, 3) + 0.5) * BLOCK * res + lo
    d = f(centers.astype(np.float32))
    reach = BLOCK * res * 0.5 * 3**0.5
    grid = np.repeat(np.repeat(np.repeat(np.clip(d, -reach, reach).reshape(n), BLOCK, 0), BLOCK, 1), BLOCK, 2).astype(np.float32)
    active = np.argwhere((np.abs(d) < reach * 2.2 + 0.012).reshape(n))
    off = np.stack(np.meshgrid(*[np.arange(BLOCK)] * 3, indexing="ij"), -1).reshape(-1, 3)
    for start in range(0, len(active), 512):
        idx = (active[start : start + 512, None] * BLOCK + off).reshape(-1, 3)
        grid[idx[:, 0], idx[:, 1], idx[:, 2]] = f((idx * res + lo).astype(np.float32))
    # An exactly-zero sample would create degenerate triangles.
    grid[np.abs(grid) < res * 1e-3] = res * 1e-3
    v, t, _, _ = marching_cubes(grid, 0.0, allow_degenerate=False)
    # Fields are negative inside; skimage winds toward increasing values.
    v = v.astype(np.float32) * res + lo
    a, b, c = v[t[:, 0]], v[t[:, 1]], v[t[:, 2]]
    if np.einsum("ij,ij->i", a, np.cross(b, c)).sum() < 0:
        t = t[:, ::-1]
    return v, t.astype(np.int64)


def lathe(profile, sides):
    """Closed surface of revolution around Y; `profile` is (radius, y) from bottom to top axis."""
    prof = np.asarray(profile, np.float32)
    a = np.arange(sides) / sides * 2 * np.pi
    ring = np.column_stack([np.sin(a), np.zeros(sides), np.cos(a)])
    v = np.concatenate([[[0, prof[0, 1], 0]], *[ring * r + (0, y, 0) for r, y in prof], [[0, prof[-1, 1], 0]]])
    k = np.arange(sides)
    j = (k + 1) % sides
    tris = [np.column_stack([np.zeros(sides, int), 1 + j, 1 + k])]
    for i in range(len(prof) - 1):
        lo, hi = 1 + i * sides, 1 + (i + 1) * sides
        tris += [np.column_stack([lo + k, lo + j, hi + j]), np.column_stack([lo + k, hi + j, hi + k])]
    last = 1 + (len(prof) - 1) * sides
    tris.append(np.column_stack([last + k, last + j, np.full(sides, len(v) - 1)]))
    return v.astype(np.float32), np.concatenate(tris).astype(np.int64)


def drop_fragments(v, t, keep=0.004):
    """Removes disconnected specks smaller than `keep` of the total area."""
    n = len(v)
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]]])
    _, label = csgraph.connected_components(sparse.coo_matrix((np.ones(len(e)), e.T), (n, n)), directed=False)
    area = np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1)
    per = np.bincount(label[t[:, 0]], area)
    t = t[per[label[t[:, 0]]] >= keep * area.sum()]
    used, inv = np.unique(t, return_inverse=True)
    return v[used], inv.reshape(-1, 3)


def decimate(v, t, target):
    import fast_simplification

    if len(t) <= target:
        return v, t
    v, t = fast_simplification.simplify(v.astype(np.float32), t.astype(np.int32), target_reduction=1 - target / len(t), agg=5)
    return v, t.astype(np.int64)


def gradient(f, p, eps):
    g = np.empty_like(p)
    for k in range(3):
        o = np.zeros(3, np.float32)
        o[k] = eps
        g[:, k] = f(p + o) - f(p - o)
    return g / np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-9)


def ambient_occlusion(scene, p, n, ground=None):
    """Distance-field AO: compares free space along the normal with the unoccluded case."""
    occ = np.zeros(len(p), np.float32)
    weight = 0.0
    for h, w in ((0.010, 1.0), (0.022, 0.9), (0.045, 0.8), (0.085, 0.6)):
        q = p + n * h
        d = scene(q)
        if ground is not None:
            d = np.minimum(d, q[:, 1] - ground)
        occ += w * np.clip(1 - d / h, 0, 1)
        weight += w
    return 1 - 0.80 * occ / weight


def edge_split(v, t, n, limit=HARD_CREASE):
    """Corner normals: field gradient on smooth areas, face normal across hard edges."""
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-20)
    corner = n[t]
    hard = np.einsum("ijk,ik->ij", corner, fn) < limit
    corner = np.where(hard[..., None], fn[:, None], corner)
    key = np.concatenate([t.reshape(-1, 1), np.round(corner.reshape(-1, 3) * 24).astype(np.int64)], axis=1)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    return t.reshape(-1)[first], corner.reshape(-1, 3)[first], inv.reshape(-1, 3)


def build_layer(layer, scene, others, ground=None, scale=1.0):
    if layer.topology:
        v, t = layer.topology()
    else:
        v, t = drop_fragments(*polygonize(layer.field, layer.lo, layer.hi, layer.res))
    v, t = decimate(v, t, max(int(layer.tris * scale), 12))
    # Triangles buried in another layer are never visible.
    if others:
        cover = np.min([g(v.astype(np.float32)) for g in others], axis=0)
        t = t[~(cover[t] < -0.003).all(axis=1)]
    n = gradient(layer.field, v.astype(np.float32), layer.res * 0.75)
    src, normals, idx = edge_split(v, t, n, SOFT_CREASE if layer.material in SOFT else HARD_CREASE)
    p = v[src].astype(np.float32)
    normals = normals.astype(np.float32)
    col = layer.color(p, normals) if callable(layer.color) else np.tile(np.asarray(layer.color, np.float32), (len(p), 1))
    ao = ambient_occlusion(scene, p, n[src].astype(np.float32), ground)
    return Mesh(p, normals, np.clip(col * ao[:, None], 0, 1).astype(np.float32), idx.astype(np.uint32), layer.material)


def build_part(part, scale=1.0):
    """Meshes every layer of a part; `scale` multiplies the triangle budgets (LODs)."""
    from .sdf import union

    fields = [layer.field for layer in part.layers]
    scene = union(*fields, *part.occluders)
    ground = min(layer.lo[1] for layer in part.layers) if part.grounded else None
    return [build_layer(layer, scene, fields[:i] + fields[i + 1 :], ground, scale) for i, layer in enumerate(part.layers)]


def is_closed(t):
    """True when every directed edge is matched by exactly one opposite edge."""
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]).astype(np.int64)
    key = e[:, 0] * (t.max() + 1) + e[:, 1]
    rev = e[:, 1] * (t.max() + 1) + e[:, 0]
    return len(np.unique(key)) == len(key) and np.array_equal(np.sort(key), np.sort(rev))


def _cancel_fins(t):
    """Drops pairs of coincident faces with opposite winding: they enclose no volume."""
    faces = {}
    for i, (a, b, c) in enumerate(t.tolist()):
        even = (a < b) + (b < c) + (c < a) == 2
        faces.setdefault(tuple(sorted((a, b, c))), ([], []))[even].append(i)
    drop = [i for odd, even in faces.values() for pair in zip(odd, even) for i in pair]
    return np.delete(t, drop, axis=0)


def _halve_shared_edges(v, t):
    """Adds a midpoint to every edge with more than two faces, so its sides can part there."""
    v, faces = list(v), [tuple(f) for f in t.tolist()]
    count = Counter(tuple(sorted((f[k], f[k - 1]))) for f in faces for k in range(3))
    for a, b in [e for e, n in count.items() if n > 2]:
        mid = len(v)
        v.append((v[a] + v[b]) / 2)
        halves = []
        for f in faces:
            if a in f and b in f:
                halves += [tuple(mid if x == a else x for x in f), tuple(mid if x == b else x for x in f)]
            else:
                halves.append(f)
        faces = halves
    return np.array(v), np.array(faces)


def _pair_faces(v, t):
    """Pairs of corners to weld: around every edge, faces that bound the same wedge of solid."""
    src = np.concatenate([t[:, k] for k in range(3)])
    dst = np.concatenate([t[:, (k + 1) % 3] for k in range(3)])
    n = len(t)
    face = np.tile(np.arange(n), 3)
    side = np.repeat(np.arange(3), n)
    key = np.minimum(src, dst).astype(np.int64) * len(v) + np.maximum(src, dst)
    order = np.argsort(key, kind="stable")
    pairs = []
    for group in np.split(order, np.flatnonzero(np.diff(key[order])) + 1):
        if len(group) > 2:
            a, b = divmod(int(key[group[0]]), len(v))
            axis = (v[b] - v[a]) / np.linalg.norm(v[b] - v[a])
            apex = v[t[face[group], (side[group] + 2) % 3]] - v[a]
            apex = apex - np.outer(apex @ axis, axis)
            x = apex[0] / np.linalg.norm(apex[0])
            angle = np.arctan2(apex @ np.cross(axis, x), apex @ x)
            forward = src[group] == a
            # Solid lies clockwise of a forward face, so its partner is the nearest free one before it.
            # Decimation can fold faces over each other, hence the stack instead of plain alternation.
            group = group[np.lexsort((forward, angle))]
            free, matched = [], []
            for half in np.tile(group, 2):
                if src[half] != a:
                    if half not in free and half not in matched:
                        free.append(half)
                elif half not in matched and free:
                    matched += [free.pop(), half]
            group = np.array(matched)
        pairs.append(group)
    g = np.concatenate(pairs).reshape(-1, 2)
    c0, c1 = side * n + face, ((side + 1) % 3) * n + face
    return np.concatenate([np.stack([c0[g[:, 0]], c1[g[:, 1]]], 1), np.stack([c1[g[:, 0]], c0[g[:, 1]]], 1)])


def split_non_manifold(v, t, gap):
    """Separates solids that touch along an edge or a vertex, pulling each side back by `gap`."""
    v, t = _halve_shared_edges(v, _cancel_fins(t))
    pairs = _pair_faces(v, t)
    graph = sparse.coo_matrix((np.ones(len(pairs)), (pairs[:, 0], pairs[:, 1])), shape=(t.size, t.size))
    count, label = csgraph.connected_components(graph, directed=False)
    corners = t.T.ravel()
    source = np.empty(count, np.int64)
    source[label] = corners
    out = label.reshape(3, -1).T
    pos = v[source].astype(np.float64)
    # Copies move toward the centroid of their own faces, away from the other side.
    centre = np.zeros((count, 3))
    np.add.at(centre, label, np.tile(v[t].mean(1), (3, 1)))
    centre /= np.bincount(label, minlength=count)[:, None]
    copies = np.bincount(source, minlength=len(v))[source] > 1
    step = centre[copies] - pos[copies]
    pos[copies] += step * (gap / np.maximum(np.linalg.norm(step, axis=1, keepdims=True), gap))
    return pos, out
