import unittest,numpy as np
from beckmann_moments import *
class Test(unittest.TestCase):
 def test_moments(self):
  w=[.25,.75];m=np.array([[1.,0.],[-1.,.5]]);C=np.array([np.eye(2)*.02,np.eye(2)*.05])
  mu,V=moment_fit(w,m,C)
  np.testing.assert_allclose(mu,[-.5,.375])
  np.testing.assert_allclose(V,np.einsum('i,ijk->jk',w,C+m[:,:,None]*m[:,None,:])-np.outer(mu,mu),atol=1e-14)
 def test_isotropic(self):
  s=np.array([[0.,0.],[.1,.2],[-1.,1.]])
  for a in [.001,.005,.05,.5,2.]:
   p=prepare([1],[[0.,0.]],[np.eye(2)*a*a/2]);r2=np.sum(s*s,axis=1)
   np.testing.assert_allclose(pdf(p,s),np.exp(-r2/a**2)/(np.pi*a*a),rtol=1e-12,atol=1e-14)
   np.testing.assert_allclose(ndf(p,s),pdf(p,s)*(1+r2)**2,rtol=1e-14)
 def test_rotation(self):
  C=np.array([[.1,.02],[.02,.03]]);mu=np.array([.2,-.1]);s=np.array([[0.,0.],[.1,.2],[-1.,1.]])
  R=np.array([[0.,-1.],[1.,0.]])
  np.testing.assert_allclose(pdf(prepare([1],[mu],[C]),s),pdf(prepare([1],[R@mu],[R@C@R.T]),s@R.T),atol=1e-14)
 def test_invalid(self):
  for C in [np.zeros((2,2)),np.array([[1.,2.],[2.,1.]]),np.array([[1.,.5],[0.,1.]]),np.diag([1e-13,1.])]:
   with self.assertRaises(ValueError):prepare([1],[[0.,0.]],[C])
  with self.assertRaises(ValueError):prepare([.9],[[0.,0.]],[np.eye(2)])
  with self.assertRaises(ValueError):pdf(prepare([1],[[0.,0.]],[np.eye(2)]),[np.nan,0.])
if __name__=='__main__':unittest.main()
