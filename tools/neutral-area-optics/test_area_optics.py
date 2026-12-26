import unittest
import tempfile
from pathlib import Path
import numpy as np
from directional_albedo import build_directional_albedo, DirectionalAlbedo, load_table
from area_optics import AreaLight, area_direct, pack_case, validated_points, clipped_nodes, adaptive_orders
from reference_rectangle import Rectangle, polygon_formfactor, axis_exact, rotation

def unit(v):
    a=np.asarray(v,float);return a/np.linalg.norm(a,axis=-1,keepdims=True)
def point(p=(0.,0.,0.),v=(0.,1.,0.),n=(0.,1.,0.),g=(0.,1.,0.),rho=(.2,.4,.6),r=.4):
    a=np.zeros((1,5,4));a[0,0,:3]=p;a[0,1,:3]=unit(v);a[0,2,:3]=unit(n);a[0,3,:3]=unit(g);a[0,4,:3]=rho;a[0,4,3]=r
    return a
def rect(c=(0,3,0),u=(.9,0,0),v=(0,0,.7),le=(5.,4.,3.)):
    return AreaLight(c,u,v,le)
class TestArea(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.t=build_directional_albedo()
    def test_rect_exact_lambert(self):
        p=point();l=rect();r=area_direct(p,l,self.t,32)
        expected=axis_exact(.9,.7,3)*l.radiance*p[0,4,:3]/np.pi
        np.testing.assert_allclose(r[0,2],expected,rtol=1e-12)
        self.assertTrue((r>=0).all());self.assertTrue((r[:,0]>=r[:,1]).all())
        black=point(rho=(0,0,0))
        q=area_direct(black,l,self.t,16)
        np.testing.assert_array_equal(q[:,0],q[:,1]);np.testing.assert_array_equal(q[:,2],0)
    def test_transform_invariance(self):
        p=point(p=(.4,0,-.1),v=(.1,1,.3),n=(.1,1,-.2),r=.31)
        l=rect(c=(.7,4,-.5));a=area_direct(p,l,self.t,16)
        R=rotation([1.,2.,-3.],1.19);shift=np.array([1.2,-.3,4.])
        q=p.copy();q[:,0,:3]=p[:,0,:3]@R.T+shift
        q[:,1:4,:3]=p[:,1:4,:3]@R.T
        m=rect(c=l.center@R.T+shift,u=l.half_u@R.T,v=l.half_v@R.T,le=l.radiance)
        np.testing.assert_allclose(area_direct(q,m,self.t,16),a,rtol=1e-12,atol=1e-14)
        twice=rect(c=l.center,u=l.half_u,v=l.half_v,le=2*l.radiance)
        np.testing.assert_allclose(area_direct(p,twice,self.t,16),2*a,rtol=1e-13,atol=1e-14)
    def test_backside_zero_and_geometry_horizon(self):
        p=point();l=rect(v=(0,0,-.7))
        np.testing.assert_array_equal(area_direct(p,l,self.t,16),0)
        np.testing.assert_array_equal(area_direct(p,rect(le=(0,0,0)),self.t,16),0)
        # Visible normal points toward light, geometric horizon excludes all.
        p=point(v=(1,1,0),n=(1,.1,0),g=(0,1,0))
        l=rect(c=(4,-3,0),u=(.8,0,0),v=(0,0,-.5))
        np.testing.assert_array_equal(area_direct(p,l,self.t,16),0)
    def test_fixed_order_and_horizon_reference(self):
        p=point(n=(.45,1,.2),v=(0,1,.2),r=.34)
        l=rect(c=(1.,2.8,-.4),u=(.6,.15,0),v=(0,0,.5))
        ref=Rectangle(l.center,l.half_u,l.half_v,l.radiance)
        a=area_direct(p,l,self.t,48)
        exact=polygon_formfactor(ref,p[0,0,:3],p[0,2,:3])*p[0,4,:3]/np.pi
        np.testing.assert_allclose(a[0,2],exact,rtol=1e-9)
        b=area_direct(p,l,self.t,0)
        self.assertLess(np.linalg.norm(b-a)/np.linalg.norm(a),.005)
        # Deliberate receiver-horizon crossing: convergence is not smooth.
        p=point(n=(-1,1,0),v=(0,1,0))
        l=rect(c=(1.2,.8,0),u=(.9,0,0),v=(0,0,.7))
        ref=Rectangle(l.center,l.half_u,l.half_v,l.radiance)
        exact=polygon_formfactor(ref,p[0,0,:3],p[0,2,:3])*p[0,4,:3]/np.pi
        a=area_direct(p,l,self.t,48)
        np.testing.assert_allclose(a[0,2],exact,rtol=.003,atol=1e-6)
    def test_two_plane_clipping_exact_area(self):
        l=rect()
        for coeff in ([(0,1,0),(0,0,1)],[(0,1,1),(0,1,-1)]):
            q,w=clipped_nodes(l,8,coeff)
            # Both intersections have parameter-space area one.
            self.assertAlmostEqual(float(w.sum()),l.jacobian,places=14)
            self.assertTrue((w>=0).all())
            uv=np.stack([(q-l.center)@l.half_u/np.dot(l.half_u,l.half_u),(q-l.center)@l.half_v/np.dot(l.half_v,l.half_v)],axis=1)
            for a,b,c in coeff:self.assertTrue((a+b*uv[:,0]+c*uv[:,1]>=-1e-13).all())
        q,w=clipped_nodes(l,8,[(-2,1,0),(0,0,1)])
        self.assertEqual(len(q),0);self.assertEqual(len(w),0)
    def test_analytic_horizon_clipping_convergence(self):
        p=point(n=(-1,1,0),v=(0,1,0))
        l=rect(c=(1.2,.8,0),u=(.9,0,0),v=(0,0,.7))
        exact=polygon_formfactor(Rectangle(l.center,l.half_u,l.half_v,l.radiance),p[0,0,:3],p[0,2,:3])*p[0,4,:3]/np.pi
        old=area_direct(p,l,self.t,8,clip_horizon=False)[0,2]
        new=area_direct(p,l,self.t,8)[0,2]
        self.assertLess(np.linalg.norm(new-exact)/np.linalg.norm(exact),5e-6)
        self.assertLess(np.linalg.norm(new-exact),np.linalg.norm(old-exact)*.01)
    def test_targeted_narrow_specular_peak(self):
        v=unit([.9,.4,.1]);l=rect(c=(0,3.01,0),u=(1,0,0),v=(0,0,.75))
        n=unit(v+np.array([0.,1.,0.]));p=point(v=v,n=n,g=n,r=.186)
        self.assertEqual(int(adaptive_orders(p,l)[0]),32)
        ref=area_direct(p,l,self.t,48);a=area_direct(p,l,self.t,0);old=area_direct(p,l,self.t,12)
        self.assertLess(np.linalg.norm(a-ref)/np.linalg.norm(ref),.0015)
        self.assertLess(np.linalg.norm(a-ref),np.linalg.norm(old-ref)*.2)
    def test_near_and_invalid_inputs(self):
        p=point();l=rect(c=(0,.3,0))
        with self.assertRaises(ValueError):area_direct(p,l,self.t,0)
        self.assertTrue(np.isfinite(area_direct(p,l,self.t,48)).all())
        with self.assertRaises(ValueError):area_direct(p,rect(c=(0,.01,0)),self.t,48)
        for change in [(0,0,np.nan),(0,3,1.),(2,1,0.),(4,0,-.01),(4,3,.1),(4,3,1.0)]:
            q=p.copy();i,j,x=change;q[0,i,j]=x
            with self.assertRaises(ValueError):validated_points(q,rect(),16)
        for kwargs in [{'u':(0,0,0)},{'le':(-1,1,1)},{'u':(.9,0,.2)},{'c':(np.inf,0,0)}]:
            with self.assertRaises(ValueError):rect(**kwargs)
        with self.assertRaises(ValueError):area_direct(p,rect(),self.t,True)
        with self.assertRaises(ValueError):area_direct(point(v=(1,.01,0),n=(-1,.01,0)),rect(),self.t,16)
    def test_pack_abi(self):
        with tempfile.TemporaryDirectory() as folder:
            path=Path(folder)/'case';pack_case(point(),rect(),self.t,4,path)
            self.assertEqual((path/'points.bin').stat().st_size,80)
            self.assertEqual((path/'light.bin').stat().st_size,64)
            self.assertEqual((path/'albedo.bin').stat().st_size,(65*193+65)*4)
            self.assertEqual((path/'cpu.bin').stat().st_size,48)
            with self.assertRaises(FileExistsError):pack_case(point(),rect(),self.t,4,path)
if __name__=='__main__':unittest.main()
