"""Regenerate evidence from deterministic native geometry exports and seam renders."""
import pathlib,json,numpy as np
from PIL import Image
P=pathlib.Path(__file__).resolve().parent;R=P/'renders'
a=np.load(P/'volume-glass-geometry.npz');r=json.loads((P/'volume-geometry-optics.json').read_text());ref={x[0]:x for x in json.loads((P/'volume-scene-geometry.json').read_text())};out={}
for k in ('opaque','naive','off'):
 b=np.load(P/f'{k}-glass-geometry.npz');j=json.loads((P/f'{k}-geometry-optics.json').read_text());other={x[0]:x for x in json.loads((P/f'{k}-scene-geometry.json').read_text())}
 diff=[x for x in ref if x not in other or ref[x]!=other[x]]
 out[k]={'glass_arrays_exact':set(a.files)==set(b.files) and all(np.array_equal(a[n],b[n]) for n in a.files),'canonical_world_polygon_sha256_equal':not diff and len(ref)==len(other),'differences':diff,'object_count':len(other)}
assert all(x['glass_arrays_exact'] and x['canonical_world_polygon_sha256_equal'] for x in out.values())
(P/'geometry-match.json').write_text(json.dumps({'controls':out,'glass_piece_count':r['piece_count'],'total_glass_triangles':r['total_glass_triangles'],'thickness_minmax_m':r['glass_thickness_minmax_m'],'unique_solder_junctions':r['unique_solder_junctions'],'scope':'Glass arrays bit-identical; canonical oriented world polygon hashes at 10nm quantization, independent of Blender primitive ordering.'},indent=2))
a=np.array(Image.open(R/'volume-macro-seamtest.pilot.png').convert('RGB'));b=np.array(Image.open(R/'volume-macro-seamtest-open.pilot.png').convert('RGB'))
j={'resolution':list(a.shape[:2]),'sealed_max_display_code':int(a.max()),'sealed_pixels_above_3_codes':int(np.sum(np.max(a,axis=2)>3)),'open_positive_control_max_display_code':int(b.max()),'open_positive_control_pixels_above_30_codes':int(np.sum(np.max(b,axis=2)>30)),'scope':'Direct rear-light path diagnostic at heldout macro camera. All panes/lead/frame opaque black, front lights/world off, diffuser on; center hidden only for positive control. AgX black dithering can be 1 code. Not all-view bound.'}
assert j['sealed_pixels_above_3_codes']==0 and j['open_positive_control_pixels_above_30_codes']>1000
(P/'seam-diagnostic.json').write_text(json.dumps(j,indent=2));print(out,j)
