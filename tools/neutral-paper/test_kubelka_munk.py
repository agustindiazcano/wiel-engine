import unittest
import numpy as np
from scipy.linalg import expm
from scipy.integrate import solve_ivp
from kubelka_munk import *
class Tests(unittest.TestCase):
 def test_zero_and_limits(self):
  self.assertEqual(tuple(slab(0,0,0)),(0,1,0))
  d=np.linspace(0,6,30);r,t,a=slab(0,2,d);np.testing.assert_allclose(r,2*d/(1+2*d));np.testing.assert_allclose(t,1/(1+2*d));np.testing.assert_allclose(a,0)
  r,t,a=slab(.4,0,d);np.testing.assert_allclose(r,0);np.testing.assert_allclose(t,np.exp(-.4*d));np.testing.assert_allclose(a,-np.expm1(-.4*d))
 def test_expm(self):
  rng=np.random.default_rng(981);p=np.exp(rng.uniform(-6,2,(256,3)));p[:,2]=np.minimum(p[:,2],4)
  for k,s,d in p:
   M=np.array([[-k-s,s],[-s,k+s]]);E=expm(M*d);r,t,_=slab(k,s,d);self.assertAlmostEqual(r,-E[1,0]/E[1,1],places=11);self.assertAlmostEqual(t,1/E[1,1],places=11)
 def test_ode(self):
  rng=np.random.default_rng(981);p=np.exp(rng.uniform(-6,2,(256,3)));p[:,2]=np.minimum(p[:,2],4)
  for k,s,d in p:
   if d*np.sqrt(k*(k+2*s))>=5:continue
   M=np.array([[-k-s,s],[-s,k+s]]);r,t,_=slab(k,s,d);f=solve_ivp(lambda x,y:M@y,[0,d],[1,float(r)],rtol=1e-11,atol=1e-13);np.testing.assert_allclose(f.y[:,-1],[t,0],atol=5e-11)
 def test_extreme_passivity(self):
  rng=np.random.default_rng(44);k=10**rng.uniform(-320,6,100000);s,d=10**rng.uniform(-10,6,(2,100000));r,t,a=slab(k,s,d);np.testing.assert_allclose(r+t+a,1,atol=1e-14);self.assertTrue(np.all(np.stack([r,t,a])>=0))
 def test_split(self):
  rng=np.random.default_rng(29);k,s,d=np.exp(rng.uniform(-5,2,(3,256)));f=rng.random(256);a=add(layer(k,s,d*f),layer(k,s,d*(1-f)));np.testing.assert_allclose(a,layer(k,s,d),atol=1e-13)
 def test_heterogeneous(self):
  rng=np.random.default_rng(884)
  for _ in range(128):
   p=np.exp(rng.uniform(-4,1,(3,3)));a,b,c=(layer(*v) for v in p);x=add(add(a,b),c);y=add(a,add(b,c));z=add(add(c,b),a);np.testing.assert_allclose(x,y,atol=1e-14);np.testing.assert_allclose(x,[z.back,z.front,z.transmit],atol=1e-14)
   E=np.eye(2)
   for k,s,d in p:E=expm(np.array([[-k-s,s],[-s,k+s]])*d)@E
   np.testing.assert_allclose([x.front,x.transmit],[-E[1,0]/E[1,1],1/E[1,1]],atol=1e-12)
 def test_inverse(self):
  rng=np.random.default_rng(12);k,s=10**rng.uniform(-6,2,(2,30000));d=10**rng.uniform(-3,1,30000);r,t,a=slab(k,s,d);sel=t>=1e-12;k1,s1=inverse(r[sel],t[sel],d[sel]);np.testing.assert_allclose(k1,k[sel],rtol=1e-5);np.testing.assert_allclose(s1,s[sel],rtol=1e-8);r1,t1,_=slab(k1,s1,d[sel]);np.testing.assert_allclose(r1,r[sel],atol=1e-13);np.testing.assert_allclose(t1,t[sel],atol=1e-13)
 def test_reject(self):
  for x in (np.nan,-1,np.inf):
   with self.assertRaises(ValueError):slab(x,1,1)
  for v in [(0,0,1),(.9,.5,1),(.1,.7,0)]:
   with self.assertRaises(ValueError):inverse(*v)
  with self.assertRaises(ValueError):add(Layer(1,1,0),Layer(1,1,0))
  with self.assertRaises(ValueError):add(Layer(.7,.7,.7),Layer(0,0,1))
 def test_transmission_decreases(self):
  d=np.linspace(0,2,120);r,t,a=slab(.5,15,d);self.assertTrue(np.all(np.diff(t)<0));self.assertTrue(np.all(np.diff(r)>0));self.assertTrue(np.all(np.diff(a)>0))
if __name__=='__main__':unittest.main()
