import unittest,numpy as np
from mixture_l2 import l2,source_blocks
from beckmann_moments import prepare,pdf
class Test(unittest.TestCase):
 def test_constant(self):
  a=np.tile(np.array([.1,-.04]),(3,16,1));m,cov,an,iso=l2(a,.001)
  self.assertTrue(np.max(an)<1e-7);self.assertTrue(np.max(iso)<1e-7)
 def test_independent_integral(self):
  rng=np.random.default_rng(419);s=rng.normal(0,.12,(6,8,2));c=.0025;m,C,a,b=l2(s,c)
  x=np.linspace(-.8,.8,351);xx,yy=np.meshgrid(x,x);q=np.stack((xx,yy),axis=-1).reshape(-1,2)
  trap=getattr(np,'trapezoid',None) or np.trapz
  def integ(v):return float(trap(trap(v.reshape(len(x),len(x)),x=x,axis=1),x=x))
  for j in range(len(s)):
   exact=pdf(prepare(np.ones(8)/8,s[j],np.broadcast_to(np.eye(2)*c,(8,2,2))),q)
   for xfit,Cfit in [(a[j],C[j]),(b[j],np.eye(2)*np.trace(C[j])/2)]:
    fit=pdf(prepare([1],[m[j]],[Cfit]),q)
    self.assertAlmostEqual(xfit,np.sqrt(integ((exact-fit)**2)/integ(exact**2)),places=8)
 def test_bimodal(self):
  s=np.array([[[-.3,0],[.3,0]]]);_,_,a,b=l2(s,.0032)
  self.assertGreater(float(a[0]),.7);self.assertGreater(float(b[0]),.7)
 def test_source(self):
  q=np.zeros((4,8,3));q[:]=[128,128,255]
  self.assertEqual(source_blocks(q,4).shape,(2,16,2))
  with self.assertRaises(ValueError):source_blocks(q,3)
  with self.assertRaises(ValueError):l2(np.zeros((3,4,2)),0)
if __name__=='__main__':unittest.main()
