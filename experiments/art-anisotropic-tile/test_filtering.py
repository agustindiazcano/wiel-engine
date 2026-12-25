import unittest
import numpy as np
from filtering import *
class TestFiltering(unittest.TestCase):
 def test_mip_mean_constant(self):
  rng=np.random.default_rng(2);a=rng.random((64,64,3),dtype=np.float32);m=mip_chain(a)
  np.testing.assert_allclose(m[-1][0,0],a.mean((0,1)),atol=1e-6)
  a.fill(.37);m=mip_chain(a);uv=rng.uniform(-100,300,(31,19,2));dx=rng.uniform(-50,50,uv.shape);dy=rng.uniform(-50,50,uv.shape)
  for method in (isotropic,lambda *a:anisotropic_grouped(*a)[0]):
   np.testing.assert_allclose(method(m,uv,dx,dy),.37,atol=1e-7)
 def test_principal_against_svd(self):
  rng=np.random.default_rng(123);dx=rng.normal(size=(1024,2))*10;dy=rng.normal(size=(1024,2))*10
  major,minor,axis=principal(dx,dy);J=np.stack([dx,dy],axis=-1);U,S,V=np.linalg.svd(J)
  np.testing.assert_allclose(major,S[:,0],atol=1e-12);np.testing.assert_allclose(minor,S[:,1],atol=1e-12)
  np.testing.assert_allclose(abs((axis*U[:,:,0]).sum(-1)),1,atol=1e-12)
 def test_repeat_and_zero_footprint(self):
  rng=np.random.default_rng(4);a=rng.random((32,32,3),dtype=np.float32);m=mip_chain(a);uv=rng.uniform(-100,300,(11,7,2));zero=np.zeros_like(uv)
  base=bilinear(m[0],uv,32)
  np.testing.assert_allclose(isotropic(m,uv,zero,zero),base,atol=1e-7)
  np.testing.assert_allclose(anisotropic(m,uv,zero,zero)[0],base,atol=1e-7)
  np.testing.assert_allclose(anisotropic_grouped(m,uv+32,zero,zero)[0],base,atol=1e-7)
 def test_bounded_equivalent(self):
  rng=np.random.default_rng(21);m=mip_chain(rng.random((128,128,3),dtype=np.float32))
  uv=rng.uniform(-256,256,(31,43,2));dx=rng.uniform(-140,140,uv.shape);dy=rng.uniform(-140,140,uv.shape)*.1
  for taps in (1,2,4,8,16,32):
   a,n=anisotropic(m,uv,dx,dy,taps);b,q=anisotropic_grouped(m,uv,dx,dy,taps)
   np.testing.assert_array_equal(n,q);np.testing.assert_array_equal(a,b);self.assertLessEqual(n.max(),taps)
  with self.assertRaises(ValueError):anisotropic_grouped(m,uv,dx,dy,0)
if __name__=='__main__':unittest.main()
