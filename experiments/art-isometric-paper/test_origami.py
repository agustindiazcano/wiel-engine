import unittest,math
from origami import *
class OrigamiTests(unittest.TestCase):
    def test_isometry(self):
        for a in (35,55,77):
            for fold in (0,a/3,a-2):
                q=fidelity(7,9,angle_deg=a,fold_deg=fold)
                self.assertLess(q['rigid']['max_distance_relative_error'],2e-13)
                self.assertLess(q['rigid']['max_area_relative_error'],2e-13)
    def test_naive_distorts(self):
        q=fidelity()
        self.assertGreater(q['height-only']['max_distance_relative_error'],.15)
        self.assertGreater(q['height-only']['max_area_relative_error'],.15)
    def test_shared_topology(self):
        p,f=mesh(12,10);self.assertEqual(len(p),143);self.assertEqual(len(f),120)
        for a,b,c,d in f:self.assertLess(math.dist(tuple(p[a][i]+p[c][i] for i in range(3)),tuple(p[b][i]+p[d][i] for i in range(3))),1e-12)
    def test_invalid(self):
        for fold in (60,100,-1,float('nan'),True):
            with self.assertRaises(ValueError):mesh(12,10,fold_deg=fold)
        with self.assertRaises(ValueError):mesh(12.1,10)
if __name__=='__main__':unittest.main()
