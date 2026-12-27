import unittest
import numpy as np
from adaptive_bound import chord_bound,split,refine,bez
class BoundTests(unittest.TestCase):
    def test_line_and_collapsed(self):
        self.assertEqual(chord_bound(np.array([[0,0],[1,0],[2,0],[3,0.]])),0)
        self.assertEqual(chord_bound(np.zeros((4,2))),0)
    def test_random_hulls(self):
        rng=np.random.default_rng(151)
        t=np.linspace(0,1,513)
        for i in range(1000):
            c=rng.normal(size=(4,2))
            for q in (c,*split(c)):
                p=bez(q,t);d=q[-1]-q[0]
                u=np.clip((p-q[0])@d/max(d@d,1e-30),0,1)
                actual=np.linalg.norm(p-q[0]-u[:,None]*d,axis=1).max()
                self.assertLessEqual(actual,chord_bound(q)+1e-12)
    def test_budget_and_bound(self):
        c=np.array([[[0.,0],[0,1],[1,1],[1,0]],[[1.,0],[1,-1],[0,-1],[0,0]]])
        r,b,_=refine(c,2)
        s,a,_=refine(c,24)
        self.assertEqual(len(s),24);self.assertLess(a,b)
        self.assertTrue(np.array_equal(r[0],s[0]))
    def test_invalid(self):
        for c,n in ((np.zeros((2,4,2)),1),(np.full((1,4,2),np.nan),1),(np.zeros((4,2)),1)):
            with self.assertRaises(ValueError):refine(c,n)
if __name__=='__main__':unittest.main()
