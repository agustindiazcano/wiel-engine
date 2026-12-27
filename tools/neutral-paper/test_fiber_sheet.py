import unittest,tempfile
from pathlib import Path
import numpy as np
from PIL import Image
from fiber_sheet import make,save
from kubelka_munk import slab
class FiberTests(unittest.TestCase):
 def test_conservative_deterministic(self):
  d,m=make();v,n=make();np.testing.assert_array_equal(d,v);self.assertLess(m['deposition_relative_ledger'],1e-12);self.assertGreaterEqual(d.min(),.088);self.assertLessEqual(d.max(),.112)
 def test_maps(self):
  d,_=make()
  with tempfile.TemporaryDirectory() as dest:
   p=Path(dest);save(p)
   for label,f in [('sheet',1),('overlap',2)]:
    R=np.asarray(Image.open(p/f'{label}-R.png'),dtype=np.uint32);T=np.asarray(Image.open(p/f'{label}-T.png'),dtype=np.uint32)
    self.assertTrue(np.all(R+T<=65535))
    r,t,_=slab(.5,15,f*d);np.testing.assert_allclose(R/65535,r,atol=.5/65535,rtol=0);np.testing.assert_allclose(T/65535,t,atol=.5/65535,rtol=0)
if __name__=='__main__':unittest.main()
