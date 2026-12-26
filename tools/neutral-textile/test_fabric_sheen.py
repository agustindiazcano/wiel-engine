import unittest,math,io,numpy as np
from fabric_sheen import *
class TestFabric(unittest.TestCase):
 @classmethod
 def setUpClass(cls):cls.t=build_fabric_table()
 def test_ndf_projected(self):
  x,w=np.polynomial.legendre.leggauss(192);t=(x+1)/2;mu=np.sin(np.pi*t/2)**2;w=w*np.pi/4*np.sin(np.pi*t)
  for r in [.1,.15,.35,.65,1.]:
   self.assertAlmostEqual(float(2*np.pi*np.sum(charlie_ndf(r,mu)*mu*w)),1.,places=8)
   p=projected_area(r,[0.,1.]);C=(2+1/r)/(2*np.pi);beta=math.gamma(.5)*math.gamma(.5/r+1.5)/math.gamma(.5/r+2)
   self.assertAlmostEqual(p[0],C*beta,places=12);self.assertAlmostEqual(p[1],1.,places=14)
   u=np.r_[0,1e-6,.001,.01,.1,.5,.9,1.];np.testing.assert_allclose(projected_area(r,u),projected_area(r,u,order=512),atol=2e-13)
 def test_independent_actual_lut_furnace(self):
  tab=self.t;safe=conservative_budget(tab);u=np.r_[0,1e-6,.0001,.001,.005,.01,.025,.05,.1,.2,.3,.4,.5,.6,.7,.8,.9,.95,1.]
  x,w=np.polynomial.legendre.leggauss(192);t=(x+1)/2;mu=np.sin(np.pi*t/2)**2;wm=w/2*np.pi/2*np.sin(np.pi*t);x,w=np.polynomial.legendre.leggauss(384);phi=np.pi*(x+1)/2;wp=w*np.pi;cp=np.cos(phi)
  l=mu[None,:,None];sl=np.sqrt(1-l*l);worst=0.;safe_worst=0.;safe_min=0.
  for r in [.1,.113,.15,.196,.25,.347,.4,.5137,.65,.811,.967,1.]:
   ref=sheen_directional_albedo(r,u,order_mu=192,order_phi=384,projected_order=256);_,e,_=tab.lookup(r,u);self.assertLess(float(np.max(abs(ref-e))),4e-5)
   v=u[:,None,None];Il=tab.lookup(r,mu)[0][None,:,None];Iv=tab.lookup(r,u)[0][:,None,None];dot=v*l+np.sqrt(1-v*v)*sl*cp[None,None,:];vh=np.sqrt(np.maximum((1+dot)*.5,1e-30));nh=np.clip((v+l)/(2*vh),0,1)
   Es=np.sum(charlie_ndf(r,nh)/(4*(Iv+v*Il/l-v))*wm[None,:,None]*wp[None,None,:],axis=(1,2));_,eb,_=safe.lookup(r,u);err=Es-e;es=Es-eb
   worst=max(worst,float(abs(err).max()));safe_worst=max(safe_worst,float(es.max()));safe_min=min(safe_min,float(es.min()))
  print('actual LUT furnace unguarded maxabs',worst,'budget signed range',safe_min,safe_worst);self.assertLess(worst,1.5e-4);self.assertLess(safe_worst,1e-8);self.assertGreater(safe_min,-2.5e-4)
 def test_reciprocity_and_lambert(self):
  rng=np.random.default_rng(128);r=rng.uniform(.1,1,96);v=rng.uniform(.001,1,96);l=rng.uniform(.001,1,96);c=rng.uniform(-1,1,96);rho=np.array([.25,.2,.16]);tint=np.array([.35,.28,.20]);tab=conservative_budget(self.t)
  np.testing.assert_allclose(layered_brdf(r,l,v,c,rho,tint,tab),layered_brdf(r,v,l,c,rho,tint,tab),rtol=2e-13,atol=2e-13)
  np.testing.assert_allclose(layered_brdf(r,l,v,c,rho,np.zeros(3),tab),np.broadcast_to(rho/np.pi,(len(r),3)),atol=1e-15)
  exact=np.array([sheen_brdf(a,b,d,e) for a,b,d,e in zip(r,l,v,c)]);pred=sheen_brdf(r,l,v,c,table=tab);self.assertLess(np.linalg.norm(pred-exact)/np.linalg.norm(exact),2e-4)
 def test_serialization_and_determinism(self):
  a=build_fabric_table(rough_nodes=5,view_nodes=9);b=build_fabric_table(rough_nodes=5,view_nodes=9);np.testing.assert_array_equal(a.projected,b.projected);np.testing.assert_array_equal(a.specular,b.specular)
  buf=io.BytesIO();save_table(self.t,buf);buf.seek(0);t=load_table(buf);np.testing.assert_array_equal(t.specular_average,self.t.specular_average);self.assertFalse(t.specular.flags.writeable)
 def test_validation(self):
  with self.assertRaises(ValueError):sheen_brdf(.35,0.,0.,1.)
  for r,u in [(.099,.5),(1.01,.5),(.3,-.1),(.3,1.01),(.3,np.nan)]:
   with self.assertRaises(ValueError):self.t.lookup(r,u)
  with self.assertRaises(ValueError):build_fabric_table(order_mu=512,order_phi=1024)
  with self.assertRaises(ValueError):conservative_budget(self.t,.1)
  with self.assertRaises(ValueError):charlie_ndf(.3,1.1)
  with self.assertRaises(ValueError):self.t.lookup(np.ones((2048,1))*.3,np.ones((1,2048))*.5)
  with self.assertRaises(ValueError):charlie_ndf(np.ones((2048,1))*.3,np.ones((1,2048))*.5)
  with self.assertRaises(ValueError):layered_brdf(.4,np.full(12,.5),.6,0.,np.ones((12,1,3)),np.ones((1,12,3)),self.t)
if __name__=='__main__':unittest.main()
