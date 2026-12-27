import unittest
import numpy as np
from slope_moments import *
class Tests(unittest.TestCase):
 def test_constant(self):
  s=np.zeros((7,11,2))+.2;a=.5;raw=moments(s,a).mean((0,1));m,c=covariance(raw)
  np.testing.assert_allclose(m,[.2,.2]);np.testing.assert_allclose(c,[.125,0,.125],atol=1e-14)
  q=np.array([[.2,.2],[.4,.6],[0,0]])
  np.testing.assert_allclose(gaussian_ndf(raw,q),dense_ndf(s,a,q),rtol=1e-14)
 def test_crosscovariance(self):
  s=np.array([[[.2,.2],[-.2,-.2]],[[.2,.2],[-.2,-.2]]]);m,c=covariance(moments(s,.1).mean((0,1)))
  np.testing.assert_allclose(c,[.045,.04,.045]);np.testing.assert_allclose(m,0)
 def test_mips_odd(self):
  rng=np.random.default_rng(11);raw=moments(rng.normal(0,.2,(13,19,2)),rng.uniform(.1,.4,(13,19)))
  for x in mips(raw):
   np.testing.assert_allclose(x.mean((0,1)),raw.mean((0,1)),atol=1e-13);covariance(x)
 def test_projected_norm(self):
  raw=moments(np.zeros((3,4,2)),.3).mean((0,1))
  q=np.stack(np.meshgrid(np.linspace(-2,2,401),np.linspace(-2,2,401)),axis=-1)
  pdf=gaussian_ndf(raw,q)/(1+np.sum(q*q,axis=-1))**2
  self.assertAlmostEqual(pdf.sum()*.01**2,1,places=7)
 def test_covariance_not_mean_variance(self):
  s=np.array([[[.25,.25],[-.25,-.25]]]);raw=moments(s,.2)
  _,c=covariance(raw.mean((0,1)));_,single=covariance(raw)
  self.assertGreater(c[0],single[...,0].mean())
 def test_wrong_inputs(self):
  for x in (np.nan,0,-1):
   with self.assertRaises(ValueError):moments(np.zeros((2,2,2)),x)
  with self.assertRaises(ValueError):slopes(np.zeros((2,2,3)))
  with self.assertRaises(ValueError):covariance([0,0,1,2,1])
 def test_gaussian_not_universal(self):
  # Same mean and covariance, different bimodal distributions/chord shapes.
  a=np.array([[[-.4,0],[.4,0]]])
  b=np.array([[[-np.sqrt(.32),0],[0,0],[0,0],[np.sqrt(.32),0]]])
  np.testing.assert_allclose(moments(a,.06).mean((0,1)),moments(b,.06).mean((0,1)),atol=1e-15)
  q=np.array([[0,0],[.4,0]])
  self.assertGreater(np.linalg.norm(dense_ndf(a,.06,q)-dense_ndf(b,.06,q)),10)

class StratifiedTests(unittest.TestCase):
 def test_weighted_and_empty(self):
  from stratified import train_edges,component_raw,mixture_ndf
  s=np.zeros((7,9,2));alpha=np.full((7,9),.5)
  r=component_raw(s,alpha,train_edges(alpha,4)).mean((0,1))
  np.testing.assert_array_equal(r[:,0],[0,0,0,1])
  np.testing.assert_allclose(mixture_ndf(r,np.array([[0,0],[.2,.3]])),gaussian_ndf(moments(s,alpha).mean((0,1)),np.array([[0,0],[.2,.3]])))
 def test_stream_levels(self):
  from stratified import train_edges,component_raw,component_mips
  s=np.random.default_rng(91).normal(0,.2,(7,9,2));a=np.linspace(.1,.9,63).reshape(7,9);e=train_edges(a[:,:4],4)
  base=component_raw(s,a,e);all_moments=base[...,1:].sum(-2)
  np.testing.assert_allclose(all_moments,moments(s,a))
  for i,_,x in component_mips(s,a,e):
   np.testing.assert_allclose(x.mean((0,1)),base[:,:,i].mean((0,1)),atol=1e-14)

if __name__=='__main__':unittest.main()
