import unittest,numpy as np
from adaptive_profile import Profile,adaptive,mesh,dense_witness
from benchmark import KNOTS,BANDS,audit
class Tests(unittest.TestCase):
 def test_actual(self):
  p=Profile(KNOTS,BANDS)
  z,th,b,_=adaptive(p,.0003)
  v,f=mesh(p,z,th);a=audit(v,f)
  self.assertEqual(a['euler'],2);self.assertTrue(a['closed_edge_incidence2'])
  self.assertGreater(a['min_area_m2'],1e-9)
  self.assertLess(a['triangles'],108672)
  self.assertLessEqual(dense_witness(p,z,th,7)['max_error_m'],b+1e-12)
  self.assertLessEqual(b,.0003)
 def test_other_profiles(self):
  for p in [Profile([(0,.05),(.03,.07),(.08,.045),(.20,.055)],[(.004,.03,.015,.18,.025)],7,1.),
            Profile([(0,.07),(.03,.055),(.12,.06),(.16,.08),(.24,.05)],[(.007,.03,.03,.17,.02),(.003,.11,.02,.22,.02)],9,2.5),
            Profile([(0,.02),(.02,.04),(.14,.03),(.17,.05)],[],4,1.9)]:
   z,th,b,_=adaptive(p,.0004);v,f=mesh(p,z,th);a=audit(v,f)
   self.assertTrue(a['closed_edge_incidence2'])
   self.assertEqual(a['euler'],2)
   self.assertGreater(a['signed_volume_m3'],0)
   self.assertLessEqual(dense_witness(p,z,th,11)['max_error_m'],b+1e-12)
   self.assertLessEqual(b,.0004)
 def test_near_break(self):
  p=Profile(KNOTS,BANDS)
  self.assertGreater(len(p.exact_breaks),len(p.breaks))
  self.assertGreater(np.min(np.diff(p.breaks)),1e-12)
  z,th,b,_=adaptive(p,.0005); self.assertGreater(np.min(np.diff(z)),1e-12)
 def test_analytic_normals(self):
  p=Profile(KNOTS,BANDS);rng=np.random.default_rng(555);z=rng.uniform(.0001,.3659,5000);t=rng.uniform(0,2*np.pi,len(z));dz=1e-8;dt=1e-6
  az=(p.points(z+dz,t)-p.points(z-dz,t))/(2*dz);at=(p.points(z,t+dt)-p.points(z,t-dt))/(2*dt);n=np.cross(at,az);n/=np.linalg.norm(n,axis=-1,keepdims=True)
  exact=p.normals(z,t);self.assertLess(np.max(np.linalg.norm(n-exact,axis=-1)),1e-6)
  self.assertTrue(np.all(np.sum(exact[:,:2]*np.stack((np.cos(t),np.sin(t)),axis=-1),axis=-1)>0))
 def test_invalid(self):
  with self.assertRaises(ValueError):Profile([(0,.01),(.1,.02)],[(.02,0,.03,.1,.03)])
  with self.assertRaises(ValueError):Profile([(0,.01),(.1,.02)],[(.001,0,.07,.1,.07)])
  with self.assertRaises(ValueError):adaptive(Profile(KNOTS,BANDS),0)
if __name__=='__main__':unittest.main()
