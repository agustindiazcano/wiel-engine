"""Tests only the isolated neutral art witness, no engine/game runtime."""
import hashlib,json,struct,unittest
from pathlib import Path
import numpy as np
from PIL import Image
from fetch_source import EXPECTED
P=Path(__file__).parent
def unit(x): return x / np.linalg.norm(x,axis=-1,keepdims=True)
class Witness(unittest.TestCase):
 def test_source_hashes(self):
  for key,want in EXPECTED.items():
   path=P/'source'/f'{key}.jpg';self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(),want)
   with Image.open(path) as im:self.assertEqual(im.size,(1024,1024));im.verify()
 def test_exact_frame(self):
  rng=np.random.default_rng(20261227)
  dx,dy=rng.uniform(-.3,.3,(2,100000));g=unit(np.stack([-dx,-dy,np.ones_like(dx)],-1))
  t=unit(np.stack([np.ones_like(dx),np.zeros_like(dx),dx],-1));b=np.cross(g,t)
  x=unit(np.stack([rng.uniform(-.4,.4,len(dx)),rng.uniform(-.4,.4,len(dx)),np.ones_like(dx)],-1))
  r=np.stack([np.sum(t*x,axis=-1),np.sum(b*x,axis=-1),np.sum(g*x,axis=-1)],-1)
  self.assertTrue(np.all(r[:,2]>0))
  y=t*r[:,0:1]+b*r[:,1:2]+g*r[:,2:3]
  self.assertLess(np.max(abs(y-x)),2e-14)
  q=unit(np.round(r*127)/127);z=t*q[:,0:1]+b*q[:,1:2]+g*q[:,2:3]
  angle=np.degrees(np.arccos(np.clip(np.sum(z*x,axis=-1),-1,1)))
  self.assertLess(np.percentile(angle,95),.5)
 def test_geometry_periodic_boundary(self):
  for k,n in [('uniform65',65),('filtered65',65),('uniform257',257)]:
   a=np.load(P/'results'/f'{k}.npz',allow_pickle=False);h=a['heights'];xs=a['xs'];ys=a['ys']
   self.assertEqual(h.shape,(n,n));self.assertEqual(len(xs),n);self.assertEqual(len(ys),n)
   self.assertEqual((xs[0],xs[-1],ys[0],ys[-1]),(0,1024,0,1024))
   self.assertTrue(np.all(np.diff(xs)>0) and np.all(np.diff(ys)>0))
   self.assertTrue(np.isfinite(h).all());self.assertLessEqual(abs(h).max(),.0060001)
   np.testing.assert_array_equal(h[0],h[-1]);np.testing.assert_array_equal(h[:,0],h[:,-1])
 def test_recorded_geometry_metrics(self):
  a=json.loads((P/'results'/'analysis.json').read_text())['metrics']
  self.assertEqual(a['uniform65']['triangles'],8192);self.assertEqual(a['uniform257']['triangles'],131072)
  self.assertEqual(a['uniform65']['invalid_hemisphere_fraction'],0)
  self.assertGreater(a['uniform65']['naive_normal_p95_deg'],5)
  self.assertLess(a['uniform65']['corrected_normal_p95_deg'],1e-4)
  b=json.loads((P/'results'/'prefilter.json').read_text())['prefilter4.24']
  self.assertLess(b['height_rmse_mm'],a['uniform65']['height_rmse_mm'])
 def test_pack_contract(self):
  f=P/'native'/'fixture';p=(f/'scene.ntl').read_bytes()
  magic,ver,stride,nv,ni,iw,flags=struct.unpack_from('<4s6I',p)
  self.assertEqual((magic,ver,stride,nv,ni,iw,flags),(b'NTL1',1,56,5257,8708*3,2,0))
  self.assertEqual(len(p),28+nv*stride+ni*iw)
  indices=np.frombuffer(p,dtype='<u2',offset=28+nv*stride)
  self.assertLess(indices.max(),nv)
  self.assertEqual((f/'atlas.rgba8').stat().st_size,16777212)
  self.assertEqual((f/'materials.bin').stat().st_size,512)
if __name__=='__main__':unittest.main()
