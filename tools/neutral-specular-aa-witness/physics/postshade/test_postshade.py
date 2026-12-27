import unittest,numpy as np
from postshade import *
class Tests(unittest.TestCase):
 def test_exact(self):
    rng=np.random.default_rng(50);a=rng.uniform(-2,4,(48,72,4));s=SAT(a)
    w=rng.uniform(.2,15,128);h=rng.uniform(.2,20,128);x=rng.uniform(0,72-w);y=rng.uniform(0,48-h)
    q=np.stack((x,y,x+w,y+h),-1);ref=np.array([reference_mean(a,z) for z in q])
    np.testing.assert_allclose(s.mean(q),ref,atol=3e-12,rtol=1e-10)
 def test_edges(self):
    a=np.arange(24).reshape(4,6);s=SAT(a)
    self.assertAlmostEqual(s.mean([0,0,6,4])[0],a.mean(),places=12)
    self.assertAlmostEqual(s.mean([5.9,3.9,6,4])[0],23.,places=10)
    self.assertAlmostEqual(s.mean([0,0,.1,.1])[0],0.,places=10)
 def test_partition(self):
    rng=np.random.default_rng(0);a=rng.random((20,10,3));s=SAT(a)
    left=s.mean([0,0,3.75,20]);right=s.mean([3.75,0,10,20])
    np.testing.assert_allclose(.375*left+.625*right,s.mean([0,0,10,20]),atol=1e-13)
 def test_constant(self):
    n=np.array([0,0,1]);r=.4;c=np.array([.2,.4,.6]);l=np.array([.4,0,1]);v=np.array([-.4,0,1])
    x=shade(n,r,c,l,v)
    a=np.tile(x,(6,8,1));np.testing.assert_allclose(SAT(a).mean([1.5,.4,7.8,5.5]),x,atol=1e-13)
 def test_ggx_control(self):
    res=shade([0,0,1],.5,[0,0,0],[0,0,1],[0,0,1])
    self.assertAlmostEqual(res[-1],.04/(4*np.pi*.5**4),places=13)
    self.assertTrue(np.all(np.isfinite(res)))
    self.assertEqual(shade([0,0,-1],.5,[1,1,1],[0,0,1],[0,0,1])[-1],0.)
 def test_blocks(self):
    rng=np.random.default_rng(12);a=rng.uniform(-1,2,(24,32,4));b=block_mean(a,4);x,y=np.meshgrid(np.arange(0,32,4),np.arange(0,24,4));q=np.stack((x,y,x+4,y+4),-1)
    np.testing.assert_allclose(b,SAT(a).mean(q),atol=1e-13)
    with self.assertRaises(ValueError):block_mean(a,5)
 def test_invalid(self):
    s=SAT(np.ones((4,4)))
    for q in [[0,0,0,1],[0,0,5,1],[-1,0,1,1],[0,0,np.nan,1]]:
      with self.assertRaises(ValueError):s.mean(q)
    with self.assertRaises(ValueError):shade([0,0,1],0,[1,1,1],[0,0,1],[0,0,1])
    with self.assertRaises(ValueError):material_decode(np.array([128,128,0]),255,np.array([0,0,0]))
if __name__=='__main__':unittest.main()
