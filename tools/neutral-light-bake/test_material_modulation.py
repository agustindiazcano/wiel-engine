import unittest
import numpy as np
from material_modulation import periodic_weights,rectangle_mean,normalize_material,linear_from_u8,linear_box_mips,rgba8_mips
class TestMaterial(unittest.TestCase):
    def test_weights_known(self):
        np.testing.assert_allclose(periodic_weights(.25,.5,2),[.75,.25],atol=1e-15)
        np.testing.assert_allclose(periodic_weights(-1.337,2.663,7),np.full(7,1/7),atol=1e-14)
        np.testing.assert_allclose(periodic_weights(.2500000000001,.2500000000002,2),[1,0],atol=4e-13)
        np.testing.assert_allclose(periodic_weights(-.11,1.36,19),periodic_weights(2.89,4.36,19),atol=1e-14)
    def test_rectangle_heldout(self):
        rng=np.random.default_rng(19);t=rng.random((7,9,3));r=[-.27,.13,1.31,2.04]
        u=r[0]+(np.arange(1024)+.5)/1024*(r[2]-r[0]);v=r[1]+(np.arange(1024)+.5)/1024*(r[3]-r[1])
        xx=u*t.shape[1]-.5;yy=v*t.shape[0]-.5;i=np.floor(xx).astype(int);j=np.floor(yy).astype(int);fx=xx-i;fy=yy-j
        x0=t[j[:,None]%7,i[None,:]%9];x1=t[j[:,None]%7,(i[None,:]+1)%9];y0=t[(j[:,None]+1)%7,i[None,:]%9];y1=t[(j[:,None]+1)%7,(i[None,:]+1)%9]
        q=((1-fy[:,None,None])*(x0*(1-fx[None,:,None])+x1*fx[None,:,None])+fy[:,None,None]*(y0*(1-fx[None,:,None])+y1*fx[None,:,None])).mean((0,1))
        np.testing.assert_allclose(rectangle_mean(t,r),q,atol=2e-6,rtol=0)
    def test_mean_and_headroom(self):
        rng=np.random.default_rng(18);t=rng.random((13,17,3));rects=np.array([[0,0,.31,.95],[.31,0,1.,.95],[-.14,.95,1,2.3]])
        base=np.array([[.8,.7,.1],[.5,.3,.4],[.7,.6,.2]]);areas=np.array([.7,1.3,2.1]);q=normalize_material(t,rects,base,areas,cap=.98)
        np.testing.assert_allclose(areas@q.patch_reflectance,areas@base,atol=1e-13)
        self.assertLess(q.beta,1.);self.assertLessEqual(q.peak_reflectance_bound.max(),.98+1e-14)
        for b in base:
            r=b*(1+q.beta*(t-q.mu)/q.mu);self.assertGreaterEqual(r.min(),-1e-14);self.assertLessEqual(r.max(),.98+1e-14)
    def test_constant_and_black(self):
        t=np.full((4,4,3),.3);r=np.array([[0,0,.9,1.4],[1.2,-.3,1.8,1.]])
        q=normalize_material(t,r,[.4,.5,.6]);np.testing.assert_allclose(q.patch_reflectance,[[.4,.5,.6]]*2,atol=2e-15)
        black=t.copy();black[...,1]=0;q=normalize_material(black,r,[.4,.5,.6]);self.assertEqual(q.beta,0);np.testing.assert_array_equal(q.patch_reflectance,[[.4,.5,.6]]*2)
        q=normalize_material(black,r,[.4,0.,.6]);self.assertGreater(q.beta,0);np.testing.assert_array_equal(q.patch_reflectance[:,1],[0,0])
    def test_mips(self):
        t=np.random.default_rng(13).integers(0,256,(4,8,3),dtype=np.uint8);x=linear_from_u8(t);m=linear_box_mips(x);q=rgba8_mips(x)
        self.assertEqual([i.shape for i in m],[(4,8,3),(2,4,3),(1,2,3),(1,1,3)])
        for a,b in zip(m,q):
            np.testing.assert_allclose(a.mean((0,1)),x.mean((0,1)),atol=2e-15)
            self.assertLessEqual(np.max(abs(a-b[...,:3]/255)),.5/255+1e-15)
        np.testing.assert_array_equal(q[0][...,:3],t)
    def test_malformed(self):
        t=np.full((4,4,3),.5)
        for bad in [np.zeros((4,4,3),np.uint8),np.full((4,4,3),np.nan),np.full((4,4,3),1.1),np.zeros((4,4,4))]:
            with self.assertRaises(ValueError):rectangle_mean(bad,[0,0,1,1])
        for bad in [(1,0,10),(0,0,10),(0,1,0),(0,np.inf,10),(0,1,1.5)]:
            with self.assertRaises(ValueError):periodic_weights(*bad)
        with self.assertRaises(ValueError):normalize_material(t,[[0,0,1,1]],[.99,.2,.3])
        with self.assertRaises(ValueError):normalize_material(t,[[0,0,1,1]],[.4,.2,.3],areas=[0])
        with self.assertRaises(ValueError):linear_box_mips(np.ones((3,4,3)))
if __name__=='__main__':unittest.main()
