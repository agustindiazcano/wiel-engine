import unittest
import numpy as np
from fabric_sheen import build_fabric_table,conservative_budget
from render_swatch import _mips,render_swatch
class TestSwatch(unittest.TestCase):
 def test_odd_mips_preserve_mean(self):
  rng=np.random.default_rng(781);x=rng.random((45,62,3));m=_mips(x)
  self.assertEqual(m[-1].shape,(1,1,3))
  for a in m:np.testing.assert_allclose(a.mean((0,1)),x.mean((0,1)),atol=1e-13)
 def test_zero_tint_exact_control(self):
  t=conservative_budget(build_fabric_table())
  a=render_swatch(t,width=32,height=24,samples=16,tint=(0.,0.,0.))
  for x,y in a:np.testing.assert_allclose(x,y,atol=1e-15)
 def test_direction_and_refinement(self):
  t=conservative_budget(build_fabric_table())
  a=render_swatch(t,width=48,height=36,samples=64);b=render_swatch(t,width=48,height=36,samples=256)
  for (x,y),(xx,yy) in zip(a,b):
   self.assertTrue(np.isfinite(y).all());self.assertTrue((y>=0).all())
   self.assertLess(np.linalg.norm(y-yy)/np.linalg.norm(yy),.005)
  self.assertGreater(a[0][1].mean(),a[0][0].mean())
  self.assertFalse(np.array_equal(a[0][1],a[1][1]))
if __name__=='__main__':unittest.main()
