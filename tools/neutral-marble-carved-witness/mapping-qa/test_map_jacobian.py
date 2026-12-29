import unittest,numpy as np
from map_jacobian import stats
class Test(unittest.TestCase):
 def setUp(self):
  self.v=np.array([[0.,0,0],[1,0,0],[1,1,0],[0,1,0]])
  self.f=np.array([[0,1,2],[0,2,3]])
 def test_isometry(self):
  r=stats(self.v,self.f,self.v[self.f][...,:2]);self.assertAlmostEqual(r['min_singular'],1.);self.assertAlmostEqual(r['max_singular'],1.);self.assertAlmostEqual(r['area_m2'],1.)
 def test_scale(self):
  r=stats(self.v,self.f,self.v[self.f][...,:2]*np.array([.1,3.]))
  self.assertAlmostEqual(r['min_singular'],.1);self.assertAlmostEqual(r['max_singular'],3.)
  self.assertAlmostEqual(r['area_weighted_fraction_min_lt_0_25'],1.);self.assertAlmostEqual(r['area_weighted_fraction_max_gt_2'],1.)
 def test_rank_loss(self):
  r=stats(self.v,self.f,self.v[self.f][...,:2]*np.array([0.,1.]))
  self.assertEqual(r['min_singular'],0);self.assertEqual(r['area_weighted_fraction_anisotropy_gt4'],1.)
 def test_degenerate(self):
  with self.assertRaises(ValueError):stats(self.v,np.array([[0,0,1]]),np.zeros((1,3,2)))
if __name__=='__main__':unittest.main()
