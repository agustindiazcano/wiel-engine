import unittest,numpy as np
from moment_mip import *
class Test(unittest.TestCase):
 def test_odd_rect(self):
    rng=np.random.default_rng(23);s=rng.normal(0,.2,(13,7,2));r=rng.uniform(.05,.8,(13,7));raw=raw_moments(s,r)
    for i,(m,c) in enumerate(pyramid(raw)):
      k=2**i
      for y in range(m.shape[0]):
       for x in range(m.shape[1]):
        b=raw[y*k:(y+1)*k,x*k:(x+1)*k]
        self.assertEqual(c[y,x],b.shape[0]*b.shape[1]);np.testing.assert_allclose(m[y,x],b.mean(axis=(0,1)),atol=1e-14)
 def test_law_total_cov(self):
    s=np.array([[[.2,-.4],[.1,.1]],[[-.2,.2],[.4,0]]]);r=np.array([[.2,.4],[.1,.6]])
    raw=raw_moments(s,r);m,C=reconstruct(pyramid(raw)[-1][0][0,0])
    e=s.reshape(-1,2);d=e-e.mean(axis=0);want=d.T@d/4+np.mean(r**4)/2*np.eye(2)
    np.testing.assert_allclose(m,e.mean(axis=0));np.testing.assert_allclose(C,want,atol=1e-14)
 def test_invalid(self):
    with self.assertRaises(ValueError):raw_moments(np.zeros((2,2,2)),0)
    with self.assertRaises(ValueError):reconstruct([1,0,0,0,1])
    with self.assertRaises(ValueError):pyramid(np.zeros((4,4,2)))
 def test_degenerate_valid(self):
    m,c=reconstruct([0,0,0,0,0]);np.testing.assert_array_equal(c,np.zeros((2,2)))
if __name__=='__main__':unittest.main()
