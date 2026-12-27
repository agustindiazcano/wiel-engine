import unittest
import numpy as np
from stained_lut import slab,create_lut,lookup,integrate_xyz,lab

class OpticalTests(unittest.TestCase):
    def test_clear_normal(self):
        n=1.52; r=((1-n)/(1+n))**2;t=(1-r)/(1+r)
        out=slab(np.zeros(3),3.,1.,n)
        np.testing.assert_allclose(out,np.array([[t]*3,[1-t]*3,[0.]*3]),atol=1e-15)
    def test_independent_bounces(self):
        # Compare closed form against explicit path summation at multiple angles and optical depths.
        for c in (.1,.4,.7,1.):
            n=1.52;ct=np.sqrt(1-(1-c*c)/n**2)
            q=np.exp(-np.array([.02,.4,2.])/ct)
            result=np.zeros((3,3));
            for r in (((c-n*ct)/(c+n*ct))**2,((n*c-ct)/(n*c+ct))**2):
                t=np.zeros(3);reflect=np.full(3,r);a=np.zeros(3);power=np.full(3,1-r)
                for i in range(2000):
                    a+=power*(1-q);power*=q
                    if i%2==0:t+=power*(1-r)
                    else:reflect+=power*(1-r)
                    power*=r
                    if power.max()<1e-16:break
                result+=.5*np.stack((t,reflect,a))
            np.testing.assert_allclose(slab(np.array([.02,.4,2.]),3.,c),result,atol=3e-15)
    def test_grazing(self):
        np.testing.assert_array_equal(slab(np.array([0.,1.,100.]),3.,0.),np.array([[0.,0.,0.],[1.,1.,1.],[0.,0.,0.]]))
    def test_monotonic_absorption_thickness(self):
        out=slab(np.array([.2,.5,2.]),np.array([1.,3.,6.]),.45)
        self.assertTrue(np.all(np.diff(out[:,0],axis=0)<0));self.assertTrue(np.all(np.diff(out[:,2],axis=0)>0));self.assertTrue(np.all((out>=0)&(out<=1)))
    def test_invalid(self):
        for d,c in ((-1.,.5),(1.,1.1),(np.inf,.5),(1.,np.nan)):
            with self.assertRaises(ValueError):slab(np.ones(3),d,c)
        with self.assertRaises(ValueError):slab(np.array([-1.,0.,1.]),1.,.5)
        with self.assertRaises(ValueError):slab(np.ones(3),1.,.5,n=1)
    def test_lut_nodes_and_domain(self):
        w=np.ones((2,3,3))/3;depth=np.array([.0,.5,3.]);d=np.array([.5,2.375,8.]);c=np.array([0.,.25,1.]);tab=create_lut(depth,w,3,3,warp=True)
        np.testing.assert_allclose(lookup(tab,d,c),integrate_xyz(depth,d,c,w),atol=2e-15)
        with self.assertRaises(ValueError):lookup(tab,.499,.5)
        with self.assertRaises(ValueError):lookup(tab,3.,-.1)
    def test_batch_and_closure(self):
        rng=np.random.default_rng(2);d=rng.uniform(.5,8,1000);c=rng.uniform(0,1,1000);w=np.ones((2,3,3))/3;depth=np.array([0.,1.,10.]);table=create_lut(depth,w,65,129,warp=True);pred=lookup(table,d,c)
        np.testing.assert_allclose(pred.sum(axis=1),np.ones((1000,2,3)),atol=2e-15)
        self.assertTrue(np.all(pred>=0))
    def test_invalid_foreign_lut_and_spectral_shapes(self):
        with self.assertRaises(ValueError): lookup((np.zeros((2,2)),.5,8.,True),3.,.5)
        bad=np.zeros((2,2,3,2,3));bad[0,0,0,0,0]=np.nan
        with self.assertRaises(ValueError): lookup((bad,.5,8.,True),3.,.5)
        with self.assertRaises(ValueError): integrate_xyz(np.zeros(3),3.,.5,np.ones((2,4,3)))
        with self.assertRaises(ValueError): integrate_xyz(np.zeros(3),3.,.5,np.ones((2,3,3)),chunk=0)
        with self.assertRaises(ValueError): slab(np.ones((2,2)),3.,.5)
    def test_lab_reference(self):
        np.testing.assert_allclose(lab([.95,1,1.09],[.95,1,1.09]),[100,0,0],atol=1e-13)

if __name__=='__main__':unittest.main()
