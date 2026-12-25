import unittest,math,random
from phyllotaxis import *
class TestCap(unittest.TestCase):
    def test_area_radius(self):
        for n in (17,100,900):
            p=cap_points(n)
            for i,x in enumerate(p):
                self.assertAlmostEqual(math.dist(x,(0,0,0)),1.5,places=12)
                self.assertAlmostEqual((1-x[2]/1.5)/(1-math.cos(math.radians(55))),(i+.5)/n,places=12)
    def test_hash_exact(self):
        for seed in (17,45,171):
            for mode in ("random","spiral","projected"):
                p=cap_points(120,seed=seed,mode=mode)
                for r in (.03,.06,.15,.4):
                    self.assertEqual(sorted(hash_pairs(p,r)),brute_pairs(p,r))
    def test_boundary(self):
        p=[(-1,0,0),(0,0,0),(.999,0,0),(1,0,0)]
        self.assertEqual(sorted(hash_pairs(p,1)),brute_pairs(p,1))
    def test_repeat_and_spacing(self):
        p=cap_points(900)
        self.assertEqual(p,cap_points(900))
        self.assertNotEqual(p,cap_points(900,seed=2))
        self.assertLess(len(hash_pairs(p,.064)),len(hash_pairs(cap_points(900,mode='random'),.064)))
if __name__=='__main__': unittest.main()
