# Model generator

Builds the engine models from signed distance fields and writes them to `assets/models/*.glb`
(embedded in the executable) and `assets/models/stl/*.stl` (printing and CAD tools).

```bash
cd tools/models
python -m venv .venv && . .venv/bin/activate      # Windows: .venv\Scripts\activate
pip install -r requirements.txt
python -m pytest -q tests
python -m wiel_models.build                        # everything, about 6 minutes on 4 cores
python -m wiel_models.build --only crate           # one model
python -m wiel_models.build --only marine --no-stl # glTF only
```

Run `cargo test` afterwards: `src/game/models/assets.rs` checks skeleton pivots, collider
footprints and triangle budgets.

## Layout

| File | Content |
|---|---|
| `wiel_models/sdf.py` | Distance primitives, blends, noise, cloth folds |
| `wiel_models/mesh.py` | Marching cubes, decimation, normals, ambient occlusion, STL edge repair |
| `wiel_models/export.py` | glTF and STL writers |
| `wiel_models/marine.py`, `creatures.py`, `props.py` | Model definitions |

## Conventions

- Meters, +Y up, +Z forward, anatomical right = -X.
- A glTF node named `<MeshId>` or `<MeshId>.part<N>` supplies that engine mesh; `N` is the bone index
  used by `anim_zombie.wgsl` and `anim_xeno.wgsl`. Node transforms only pose the figure for viewers.
- The material name up to the first dot selects the `MAT_*` texture layer.
- Color and ambient occlusion are baked per vertex. The files contain no textures.
- STL files are in millimeters at real size, Z up, one closed mesh per model in which every edge has
  exactly two faces. The marine is about 1.8 m tall, so scale it down before printing.

Weapons are not generated or exported here. The engine keeps its procedural ones.
