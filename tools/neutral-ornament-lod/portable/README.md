# Portable neutral ornamental asset and lossless JPEG entropy recode
This supplements the standalone Lion Head ornament study; no runtime changes. The source asset is authored by Tina, Poly Haven, CC0 (https://polyhaven.com/a/lion_head). This code packages the already verified gated balanced candidate without any further mesh modification. The source buffers and textures are not committed. The `pack_glb.py` tool uses core glTF 2.0 GLB, with 4-byte alignment and embedded JPEG/PNG images. See https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html. The test fixture covers deterministic exact byte preservation, rejection of unsupported extensions, invalid views/MIME, remote paths and root escape.

## Reproduce
Assuming the main study has already produced `results/gated-balanced-appearance.gltf`, run from the study directory (these scripts live in `portable/`):

```sh
python -m unittest discover -s portable -p 'test_*.py' -v
python portable/pack_glb.py source/lion_head_2k.gltf Lion-Reference.glb
python portable/pack_glb.py results/gated-balanced-appearance.gltf Lion-Balanced-Original-Textures.glb --asset-root .
python portable/recode_candidate.py results/gated-balanced-appearance.gltf portable-stage Lion-Balanced-Lossless-Textures.glb --asset-root . --jpegtran /path/to/jpegtran
blender -b --factory-startup --disable-autoexec -t 1 --python portable/check_native_import.py -- "$PWD/Lion-Balanced-Original-Textures.glb" "$PWD/Lion-Balanced-Lossless-Textures.glb" "$PWD/native-lossless-qa.json"
```

`jpegtran` is optional. Used libjpeg-turbo 2.1.5 (build 20250503) from official Debian trixie package, downloaded and extracted only, no install: https://packages.debian.org/trixie/amd64/libjpeg-turbo-progs/download. Package SHA256 `41ca579cbe9b5070f970b9674c037a2cd48949528ab21b3e615e271e053ca6d3`. `-copy all -optimize -progressive` preserves quantized JPEG coefficients and recodes entropy. `optimize_jpeg.py` rejects altered decoded pixels (Pillow), EXIF/ICC/dpi/Adobe transform, no size saving, existing destination, or source overwrite. Independently verified exact RGB24 decoding via FFmpeg and all native Blender float pixel arrays, color spaces, normals, UVs, topology/index ordering, and node/link signatures between the two balanced GLBs. The progressive files are not byte-identical JPEGs, but their decoded pixel arrays are identical by the tested decoders. No broad compatibility guarantee or speed claim. A simple Pillow quality=keep re-encode was rejected (normal map pixel RMSE1.7085 raw codes, max21).

Original GLB 8,802,276 bytes; balanced geometry with original JPEGs 8,267,552 bytes; balanced geometry + coefficient-domain recode 7,730,064 bytes. Total reduction12.18%, JPEG bytes7,705,064→7,167,576 (-6.98%). The geometry reduction is lossy at measured sub-millimetre surface error, while the JPEG recoding is pixel-exact in tested decoders. No GPU FPS, download speed, or scene/game integration claim. JSON reports preserve exact input/output hashes and measured sizes.
