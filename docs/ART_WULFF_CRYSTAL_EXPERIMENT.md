# Isolated finite-facet Wulff decorative crystal (2026-12-24 ART)

Primary context: Herring, [Some Theorems on the Free Energies of Crystal
Surfaces (1951)](https://doi.org/10.1103/PhysRev.82.87);
[WulffPack (2020)](https://materialsmodeling.org/publications/2020-WulffPack-A-Python-package-for-Wulff-constructions/);
[Surface energies of elemental crystals (2016)](https://pmc.ncbi.nlm.nih.gov/articles/PMC5020873/).
These establish the role of anisotropic surface energy and finite
orientation sampling. The last reference also shows that higher-index
surfaces may matter. Our art experiment does not use measured species data
or implement WulffPack's dual hull method.

Given normalized facet normals n and positive synthetic energies γ(n),
intersect n·x≤γ. Enumerate all nonparallel plane triples using Cramer's
vector formula and reject points outside any other plane. Deduplicate at
1e-8, collect coplanar vertices, order around each face, area from oriented
cross products. Origin interior and opposite plane pairs spanning 3D
ensure boundedness; require closed edge incidence and Euler relation.
This implementation accepts finite centrally symmetric unit-normal plane
sets only, not arbitrary asymmetric crystal orientation. Near-degenerate
coordinates below tolerance or unbounded/invalid inputs rejected rather
than promising robust exact topology at all scales.

For finite allowed normals, energy E=sum(γ_i A_i). Wulff construction
minimizes it at fixed volume. Volume of origin-based pyramids
V=sum(h_i A_i)/3, hence E=3V for unscaled Wulff support h_i=γ_i.
Rescale actual geometry to common V=1.65, all lengths dimensionless.
Use illustrative cubic families γ{100}=1.0, γ{110}=1.07, γ{111}=.91.
Cube and octahedron controls use their corresponding subsets to build
shape but are evaluated against the SAME material γ table.

- Rust tests cube V=8, octahedron exact analytic volume, Wulff 26 active
  faces and E=3V before rescale, missing opposite plane rejected.
- Equal-volume native test geometry: cube 8 vertices/12 edges/6 faces,
  E=8.378003675; octa 6/12/8 E=7.267061174; Wulff 48/72/26,
  E=6.881737879. Relative reduction 17.859% vs cube and 5.302% vs octa.
  Surface family area fractions {100}=27.678%, {110}=7.404%,
  {111}=64.918%. Independent SciPy HalfspaceIntersection+ConvexHull
  coordinates nearest-set max 1.923e-16; energy error≤1.78e-15.
  Independent signed tetrahedra volume agrees with 1.65 to 9e-16;
  face area/orientation and manifold edge incidence checked.
- 256 seeded independent centrally symmetric support perturbations with
  same material evaluation and volume: none below Wulff, min E6.88184764
  (relative excess .001595%); validates samples, not additional proof.
- Negative: raising {110} construction support to 1.6 makes all twelve
  such facets redundant, leaving 14 facets; E6.89318 if scored under
  ORIGINAL material. Adding planes doesn't automatically mean more faces.
  Uncalibrated gamma means no species / growth or optical realism claim.
- Real native neutral specimen comparison, same camera/light/mineral matte
  color, independent face normals. two Wulff renders repeated pixel-exact.
  First floating specimen rejected, refined support surface and framing,
  both retained. Physically faceted but illustrative opaque geometry,
  not measured gemstone optics. Geometry cost rises because of additional
  facets; no speedup claim. SwiftShader software only.
- Reproduce offline: `cargo test --offline --profile iter art_wulff --lib`;
  `cargo build --offline --profile iter --example art_wulff_crystal`.
  Binary mode cube|octa|wulff with prefix saves two PNGs and vertex/face CSV.
  Independent verify.py requires NumPy/SciPy/Pillow for evidence only,
  these are not engine dependencies. No production/default changes.
- Refined native actual allocated geometry including fixed supports:
  cube 1920+528B, octa 1920+480B, Wulff 4320+1488B. Second frame
  11 draws /3 instances for each; 96/88/256 triangles including passes.
  Software process two views cube2.649s/218816KiB, octa2.553s/218640KiB,
  Wulff2.838s/220660KiB, repeat2.910s/224580KiB; no hardware FPS/WASM.
