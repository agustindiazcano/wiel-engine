import unittest
import numpy as np
from flake_witness import Flakes

class FlakeTests(unittest.TestCase):
 def test_covariance_endpoints(self):
  m=Flakes();np.testing.assert_allclose(m.covariance([0,25,50]),[m.mean*(1-m.mean),0,0],atol=1e-15)
 def test_zero_active(self):
  m=Flakes(active_probability=0);self.assertEqual(m.mean,0.0);self.assertEqual(m.variance(25),0.);self.assertEqual(float(m.fast(25,m.moments())),0.);self.assertFalse(m.field(64,2.5,np.random.default_rng(1)).any())
 def test_moment_formula_multiple_materials(self):
  for m in [Flakes(),Flakes(8.,.12,.2),Flakes(18.,.45,.8),Flakes(35.,.07,.05)]:
   s=np.array([2*m.radius_um,2.01*m.radius_um,4*m.radius_um,10*m.radius_um,100*m.radius_um]);a=np.array([m.variance(float(x),256) for x in s]);b=m.fast(s,m.moments(256));np.testing.assert_allclose(a,b,atol=1e-14,rtol=1e-6)
 def test_narrow_footprint_limit(self):
  m=Flakes();self.assertAlmostEqual(m.variance(.000001),m.mean*(1-m.mean),places=8)
  with self.assertRaises(ValueError):m.fast(24.99,m.moments())
 def test_deterministic_field(self):
  m=Flakes();a=m.field(128,2.5,np.random.default_rng(31));b=m.field(128,2.5,np.random.default_rng(31));np.testing.assert_array_equal(a,b)
 def test_invalid(self):
  for kwargs in [{'coverage':1.},{'radius_um':0.},{'active_probability':-1.}]:
   with self.assertRaises(ValueError):Flakes(**kwargs)
  m=Flakes();
  with self.assertRaises(ValueError):m.covariance([-1])
  with self.assertRaises(ValueError):m.variance(0)
  with self.assertRaises(ValueError):m.field(7000,1,np.random.default_rng(1))
if __name__=='__main__':unittest.main()
