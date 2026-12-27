"""Crop only verified joint-free interior of actual CC0 Marble01 stone tile."""
import pathlib,hashlib,json
from PIL import Image
P=pathlib.Path(__file__).resolve().parent;S=P/'source'
sources={'diff4k.jpg':'3c7805a8988323b46d45d747530b659b4aa46e5bfa0b57c3d21083a403de229d','diff.jpg':'b10dabea976d68baa976a0d4e8dac58789df8d26a1b50697f320106f1b00a229','rough.jpg':'a3e9f373d22aebc449af73f6a18c9817e2146f17e567a083609ba8fbb62a72f5','nor_gl.jpg':'77c2a9b549a6a408659f8197be91945aeb0abc33e697f1dd2ce24ee8dc7c2bc0'}
for k,h in sources.items():assert hashlib.sha256((S/k).read_bytes()).hexdigest()==h,k
# Multiples of four align exact source texel boundaries of 4K and 1K maps.
box=(2360,2840,3280,4052);w,h=box[2]-box[0],box[3]-box[1]
for src,dst,div in [('diff4k.jpg','stone-color.png',1),('rough.jpg','stone-roughness.png',4)]:
 im=Image.open(S/src);assert im.size==(4096//div,4096//div);im.crop(tuple(i//div for i in box)).save(S/dst)
report=dict(asset='marble_01',author='Rob Tuytel',license='CC0',source='https://polyhaven.com/a/marble_01',physical_repeat_m=[1.5,1.5],crop_px_4k=list(box),crop_physical_m=[w*1.5/4096,h*1.5/4096],crop_scope='One joint-free interior of digitally photographed beige tile; not white Carrara or measured 3D stone volume.',source_sha256=sources,crop_sha256={k:hashlib.sha256((S/k).read_bytes()).hexdigest() for k in ('stone-color.png','stone-roughness.png')})
(P/'source-manifest.json').write_text(json.dumps(report,indent=2));print(report)
