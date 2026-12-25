import unittest, math, random
from slab import slab, repeated
class Tests(unittest.TestCase):
 def test_limits(self):
  self.assertEqual(slab(0,0,0),(0,1))
  self.assertAlmostEqual(slab(3,0,.2)[1],math.exp(-.6))
  self.assertEqual(slab(0,2,.5),(.5,.5))
 def test_addition(self):
  rng=random.Random(61)
  for _ in range(500):
   k=10**rng.uniform(-1,4); s=10**rng.uniform(-1,4); d=10**rng.uniform(-5,-1)
   a=slab(k,s,d); b=repeated(k,s,d,1024)
   self.assertLess(max(abs(x-y) for x,y in zip(a,b)),1e-9)
   self.assertGreaterEqual(a[0],0); self.assertGreaterEqual(a[1],0); self.assertLessEqual(sum(a),1+1e-14)
 def test_monotonic(self):
  for k in [0,5,90,360]:
   t=[slab(k,400,d)[1] for d in [.001,.002,.003,.006,.01]]
   self.assertTrue(all(a>b for a,b in zip(t,t[1:])))
 def test_invalid(self):
  for x in [-1,float('nan'),float('inf')]:
   with self.assertRaises(ValueError): slab(x,1,1)
if __name__=='__main__': unittest.main()
