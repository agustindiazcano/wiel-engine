import math,unittest,random
from fiber_model import centerline,curvature_bound,tessellation
class Tests(unittest.TestCase):
 def test_bound(self):
  r=random.Random(370)
  for _ in range(500):
   L=r.uniform(.027,.11);H=r.uniform(.012,.041);T=r.uniform(-1,1);p=r.uniform(100,1500);n=tessellation(L,H,T,p);self.assertLessEqual(curvature_bound(L,H,T)*p/(8*n*n),.30+1e-12)
   for j in range(n):
    a=centerline(j/n,L,H,T,1);b=centerline((j+1)/n,L,H,T,1)
    for z in (.125,.25,.5,.75,.875):
     q=centerline((j+z)/n,L,H,T,1);c=tuple(x+(y-x)*z for x,y in zip(a,b));self.assertLessEqual(math.dist(q,c)*p,.30+1e-12)
 def test_endpoints(self):
  for n in (2,3,12):
   self.assertEqual(centerline(0,.1,.03,.3,1),(0.,0.,0.));self.assertEqual(centerline(1,.1,.03,.3,1),centerline(n/n,.1,.03,.3,1))
 def test_invalid(self):
  for p in (0,-1,float('nan'),float('inf')):
   with self.assertRaises(ValueError):tessellation(.1,.03,1,p)
 def test_monotonic(self):
  self.assertLessEqual(tessellation(.1,.03,1,200),tessellation(.1,.03,1,1000))
if __name__=='__main__':unittest.main()
