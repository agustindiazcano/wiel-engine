import unittest, math,random
from packing import *
class Tests(unittest.TestCase):
 def test_exact_equivalence_varying_radii(self):
  for seed in range(12):
   r=random.Random(seed);radii=tuple(r.uniform(.015,.04) for _ in range(64))
   a,ma=pack(radii,1.1,.8,.003,seed,grid=False);b,mb=pack(radii,1.1,.8,.003,seed)
   self.assertEqual(a,b);self.assertEqual(ma['proposals'],mb['proposals'])
   self.assertEqual(tuple(x.radius for x in a),radii)
   for i,p in enumerate(b):
    self.assertTrue(p.radius<=p.x<=1.1-p.radius and p.radius<=p.y<=.8-p.radius)
    for q in b[:i]:self.assertGreaterEqual(math.hypot(p.x-q.x,p.y-q.y),p.radius+q.radius+.003-1e-12)
 def test_gap_and_replay(self):
  a,ma=pack([.02]*200,1,1,.004,9);b,mb=pack([.02]*200,1,1,.004,9)
  self.assertEqual(a,b);self.assertEqual(ma,mb)
 def test_invalid_and_budget(self):
  with self.assertRaises(ValueError):pack([.6],1,1,0,2)
  with self.assertRaises(ValueError):pack([.2]*50,1,1,.1,2,tries=10)
  with self.assertRaises(ValueError):pack([float('nan')],1,1,0,2)
  with self.assertRaises(ValueError):pack([.1],1,1,-.01,2)
 def test_sparse_efficiency(self):
  a,ma=pack([.01]*400,1,1,.002,73,grid=False);b,mb=pack([.01]*400,1,1,.002,73,grid=True)
  self.assertEqual(a,b);self.assertLess(mb['distance_checks'],ma['distance_checks']/10)
if __name__=='__main__':unittest.main()
