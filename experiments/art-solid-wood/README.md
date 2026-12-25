# Solid wood cut swatch

Standalone neutral art material witness, not an engine/game asset registration or gameplay change. A single point-wise 3D field is sampled on the six faces, so circular annual bands on a transverse cut and longitudinal vessels on adjacent surfaces describe the same virtual piece of wood. This is a procedural illustration of ring-porous hardwood structure, not a measured oak species or photographic certification.

## Research

* Larsson et al., SIGGRAPH 2025, [Mokume](https://rgl.epfl.ch/publications/Larsson2025Mokume), DOI 10.1145/3730874: exterior photographs and CT constrain a globally consistent growth field. Inspected the project representative captured-cube image; no dataset pixels or code incorporated.
* Hafidi and Wilkie, Eurographics 2025, [From Words to Wood](https://cgg.mff.cuni.cz/publications/from-words-to-wood-text-to-procedurally-generated-wood-materials/), DOI 10.1111/cgf.70066: procedural rings, vessel pores and radial rays. This experiment independently implements a much simpler spatial field, not the published NLP or complete material.
* USDA Forest Products Laboratory, [Wood Handbook chapter 3](https://research.fs.usda.gov/download/treesearch/37429.pdf), inspected Fig. 3–3 on radial/tangential/transverse cuts and section on ring-porous hardwood: larger earlywood conduits, latewood smaller and denser, longitudinal vessels and radial rays. The source describes typical vessel diameters of 50–200 µm and some larger than 300 µm.
* Yang et al., [Woodstock, SIGGRAPH 2026](https://jango6324.github.io/woodstock/): coupled moisture/rot/wood state is a promising separate ecological visualization, not included here. No simulation of fracture or operational game mechanics.
* NVIDIA 2026 [Toward Richer Material Generation](https://research.nvidia.com/labs/rtr/publication/yu2026toward/): layers and multi-lobe appearance may help wood finish; the current sample uses ordinary Cycles PBR maps rather than an untested neural model.

## Independent field

The warped radial coordinate uses a slowly bending pith and monotonic radial ring-time warping with low-amplitude smooth spatial variation; deterministic hash distributes radius- and ring-bounded axial vessel channels and radial ray tissue. Nominal earlywood vessel diameters 150–300 µm and smaller latewood 50–90 µm take the structural range as inspiration; no claim those parameters identify an actual tree. Smooth world-space anisotropic pigment noise adds fiber-scale variation. Texture colors average four subtexel samples in linear light before sRGB encoding; depth and roughness average as scalar values. Edge identities hold for all 12 shared cuboid edges. UV filtering/bevel at finite resolution can still introduce subtle differences.

The control shares annual rings, geometry, color basis and lighting; only vessel/ray detail differs. Actual Blender 4.3 CPU renders use matching studio lights, camera, 64-sample adaptive settings, native 1000×1000 cube and 1000×800 macro. No inferred real GPU FPS. A first exaggerated regularly spaced pore field was rejected, and a second oversized single-sampled version revised toward the source size ranges and area filtering.

## Reproduce

```sh
cd experiments/art-solid-wood
rustc --edition=2021 --test model.rs -O -o /tmp/wood-tests
/tmp/wood-tests
rustc --edition=2021 main.rs -O -o /tmp/wood-field
/tmp/wood-field /tmp/wood-maps 1024
python convert_maps.py /tmp/wood-maps
blender -b --factory-startup --disable-autoexec -t 4 -P render.py -- /tmp/wood-maps /tmp/wood-render 64
python downsample.py /tmp/wood-maps /tmp/wood-512
blender -b --factory-startup --disable-autoexec -t 4 -P render.py -- /tmp/wood-512 /tmp/wood-render-512 64 anatomy cube
```

Only the stand-alone Rust model and baker are stdlib-only. The optional Blender/Pillow/NumPy evidence pipeline is not imported by the engine.

Six tests pass: common edge positions, deterministic/bounded material channels, radial monotonicity over sampled rays, no pores intersecting annual borders at test points, expected ring-porous distribution for two unseen seeds, and zero anatomical features in the control. 1024²×6 bake (6,291,456 texels each; four point evaluations/texel) actual wall 8.65 s control and 14.83 s anatomical. End-grain threshold pore area early 3.119%, late 0.079% (about 39.7×), marked ray area 4.589%; these are synthetic texture coverage metrics, not anatomical measurements. Raw channel payload RGB8 + R8 + R8, six faces, is 30 MiB at 1024; 7.5 MiB at 512, before compression, mipmaps or upload layout. No runtime texture upload or physical GPU measurement.

No wood knots, species reconstruction, cellular wall optics, subpixel BRDF-convolved maps, or photographed macro matching is implemented. The optional image study isolates one meaningful material detail, not an automatic production upgrade.

The actual 512 filtered cube render compared with 1024 at the same camera/lighting and geometry, using a warm-pixel mask of 365,631 specimen pixels: mean absolute displayed RGB code difference **0.442**, RMSE 1.072 (about 47.53 dB PSNR). Raw channel payload −75%; actual lossless texture PNG bytes 4,081,805→1,523,927. The fine pores are softer at very close inspection, so retain 1024 for macro views. This is an offline visual witness, not physical-GPU frame time or universal LOD tolerance. The control/anatomy matched render MAE was 1.130 code values, primarily the pores and radial flecks. The 512 box filter has three extra optional Python unit tests (linear-light midpoint, scalar midpoint, odd dimension reject); two independent final 256 bakes produced byte-identical maps. Lower resolution can erase the smallest pores by averaging: coverage threshold is not invariant to texture filtering.
