import unittest,math
import numpy as np
from scipy.integrate import quad
from clearcoat import prepare,resolved,explicit_bounces,diffuse_brdf,fresnel_external,Coat

def oracle(n,tau):
    # Independently integrate internal directions using n->1 Snell, split TIR.
    qc=math.sqrt(max(0,1-1/n**2))
    def vals(u):
        if u<=qc: return 0.,2*u*(math.exp(-2*tau/u) if u else (1 if tau==0 else 0))
        e=math.sqrt(max(0,1-n*n*(1-u*u)));r=.5*(((n*u-e)/(n*u+e))**2+((u-n*e)/(u+n*e))**2);q=math.exp(-tau/u)
        return 2*u*(1-r)*q,2*u*r*q*q
    E=quad(lambda u:vals(u)[0],qc,1,epsabs=1e-12,epsrel=1e-12,limit=400)[0]
    C=quad(lambda u:vals(u)[1],0,qc,epsabs=1e-12,epsrel=1e-12,limit=400)[0]+quad(lambda u:vals(u)[1],qc,1,epsabs=1e-12,epsrel=1e-12,limit=400)[0]
    return E,C
class CoatTests(unittest.TestCase):
 def test_index_match(self):
  c=prepare(1.,0.);r=resolved(c,[0,.5,1],[0,.5,1]);np.testing.assert_allclose(r,[[0,0,1,0],[0,.5,.5,0],[0,1,0,0]],atol=1e-14)
  np.testing.assert_allclose(diffuse_brdf(c,.6,.4,.9),.6/math.pi,atol=1e-14)
 def test_white_and_black(self):
  c=prepare(1.5,0.);v=resolved(c,1.,np.linspace(0,1,51));np.testing.assert_allclose(v[:,0]+v[:,1],1,atol=1e-12);np.testing.assert_allclose(v[:,2:],0,atol=1e-12)
  b=resolved(c,0.,np.linspace(0,1,51));self.assertTrue(np.all(b[:,1]==0));self.assertAlmostEqual(float(b[-1,0]),.04)
 def test_quadrature_oracle(self):
  for n in (1.001,1.3,1.5,2.0,2.5):
   for tau in (0.,1e-6,.01,.2,1.):
    c=prepare(n,tau,256);a,b=oracle(n,tau);np.testing.assert_allclose([c.escape,c.returned],[a,b],atol=1e-7,rtol=0)
 def test_geometric_sum(self):
  r=np.random.default_rng(64);rho=r.random(1000);mu=r.random(1000)
  for n,tau in [(1,0),(1.2,.2),(1.5,0),(2.5,.01)]:
   c=prepare(n,tau);a=resolved(c,rho,mu);b,_=explicit_bounces(c,rho,mu);np.testing.assert_allclose(a,b,atol=2e-13,rtol=0);np.testing.assert_allclose(a.sum(axis=1),1,atol=2e-14);self.assertGreaterEqual(a.min(),0)
 def test_reciprocity_and_integral(self):
  c=prepare(1.52,.03);mu=np.linspace(0,1,97);a=diffuse_brdf(c,.51,mu,.37);b=diffuse_brdf(c,.51,.37,mu);np.testing.assert_allclose(a,b,atol=1e-14)
  for u in (0,.1,.6,1):
   val=quad(lambda o:2*math.pi*o*float(diffuse_brdf(c,.51,u,o)),0,1,epsabs=1e-11)[0]
   self.assertAlmostEqual(val,float(resolved(c,.51,u)[1]),places=10)
 def test_invalid(self):
  for n,t in ((.9,0),(1.5,-1),(1.5,float('nan'))):
   with self.assertRaises(ValueError):prepare(n,t)
  with self.assertRaises(ValueError):resolved(prepare(),1.01,1.)
  with self.assertRaises(ValueError):resolved(Coat(1.5,0,.4,.8,0),.5,.5)
  with self.assertRaises(ValueError):fresnel_external(-.1,1.5)
if __name__=='__main__':unittest.main()
