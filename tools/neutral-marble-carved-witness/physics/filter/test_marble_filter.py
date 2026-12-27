import unittest,numpy as np
from marble_filter import filt,ref
class Filters(unittest.TestCase):
 def setUp(self):
  self.J=np.array([[1.,0.],[0.,1.],[0.,0.]])
  self.g=np.array([1.,0.,0.]); self.q=np.linspace(-2,2,11);self.w=.25
 def test_zero_and_normal_gradient(self):
  p=np.exp(-.5*(self.q/self.w)**2)
  np.testing.assert_allclose(filt(self.q,self.w,self.g,self.J,np.zeros((2,2))),p,atol=1e-15)
  np.testing.assert_allclose(filt(self.q,self.w,[0,0,1],self.J,np.eye(2)),p,atol=1e-15)
 def test_rank_one(self):
  S=np.array([[.36,0],[0,0]])
  np.testing.assert_allclose(filt(self.q,self.w,self.g,self.J,S),ref(self.q,self.w,.36,256),atol=1e-13)
 def test_rotation(self):
  theta=.71;R=np.array([[np.cos(theta),-np.sin(theta)],[np.sin(theta),np.cos(theta)]])
  S=np.array([[.3,.1],[.1,.2]])
  np.testing.assert_allclose(filt(self.q,self.w,self.g,self.J,S),filt(self.q,self.w,self.g,self.J@R,R.T@S@R),atol=1e-14)
 def test_bounds(self):
  v=filt(self.q,self.w,self.g,self.J,np.eye(2))
  self.assertTrue(np.all((v>=0)&(v<=1)))
  for cov in (np.diag([1.,-.1]),np.array([[1.,.2],[0.,1.]])):
   with self.assertRaises(ValueError):filt(self.q,self.w,self.g,self.J,cov)
  with self.assertRaises(ValueError):filt(self.q,0,self.g,self.J,np.eye(2))
 def test_mass(self):
  q=np.linspace(-12,12,100001);a=filt(q,self.w,self.g,self.J,np.eye(2));trap=getattr(np,'trapezoid',None) or np.trapz
  self.assertAlmostEqual(trap(a,x=q),self.w*np.sqrt(2*np.pi),places=12)
if __name__=='__main__':unittest.main()
