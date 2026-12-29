import unittest
import numpy as np
from transport import solve,relight,corner_radiance,scene_fingerprint
from bake_corners import bake

class DiffuseTransport(unittest.TestCase):
    def test_two_surface_closed_analytic(self):
        c=np.array([[0,100],[100,0]])
        E=np.array([[1.,2.,3.],[0.,0.,0.]])
        rho=np.broadcast_to([.3,.4,.5],(2,3))
        res=solve(c,[1,1],rho,E,100)
        oracle=np.stack([E[0]/(1-rho[0]**2),rho[0]*E[0]/(1-rho[0]**2)])
        np.testing.assert_allclose(res.radiosity,oracle,rtol=1e-9,atol=1e-9)
        self.assertLess(max(res.metrics['closure_relative']),1e-9)
        np.testing.assert_array_equal(res.unresolved,[0,0])
    def test_open_sink_no_fake_energy(self):
        c=np.array([[0,40],[20,0]])
        res=solve(c,[2,1],np.full((2,3),.5),np.ones((2,3)),100)
        self.assertTrue(np.all(res.form_factors.sum(axis=1)<=c.sum(axis=1)/100+1e-9))
        np.testing.assert_allclose(res.exchange,res.exchange.T,atol=1e-12)
        self.assertGreater(min(res.metrics['unresolved_power']),0)
        self.assertLess(max(res.metrics['closure_relative']),1e-8)
    def test_zero_row_stays_zero(self):
        res=solve(np.array([[0,4],[0,0]]),[1,1],np.full((2,3),.3),np.ones((2,3)),10)
        np.testing.assert_array_equal(res.form_factors,np.zeros((2,2)))
        np.testing.assert_array_equal(res.unresolved,np.ones(2))
    def test_changes_to_source_reuse_transport(self):
        c=np.array([[0,10],[10,0]]);r=np.full((2,3),.4);e=np.array([[2.,1.,3.],[0.,0.,0.]])
        a=solve(c,[1,1],r,e,10);b=relight(a,r,e*2)
        self.assertIs(a.form_factors,b.form_factors)
        self.assertFalse(a.form_factors.flags.writeable)
        np.testing.assert_array_equal(a.form_factors,b.form_factors)
        np.testing.assert_allclose(b.radiosity,a.radiosity*2,rtol=1e-9)
    def test_rgb_corner_conversion(self):
        p=np.array([[0,1,0]]);inc=np.array([[1.,2.,3.],[2.,3.,4.]])
        rgb=np.full((1,3,3),.5)
        np.testing.assert_allclose(corner_radiance(inc,np.zeros_like(inc),p,rgb),inc[p]*.5/np.pi)
    def test_dim_and_mixed_channels_preserve_energy(self):
        c=np.array([[0,100],[100,0]])
        rho=np.full((2,3),.9); E=np.array([[1.,1e-12,1e-30],[0.,0.,0.]])
        a=solve(c,[1,1],rho,E,100)
        exact=np.stack([E[0]/(1-.9**2),.9*E[0]/(1-.9**2)])
        np.testing.assert_allclose(a.radiosity/exact,1.,rtol=2e-9,atol=2e-9)
        self.assertLess(max(a.metrics['closure_relative']),1e-9)
        b=relight(a,rho,E*1e-8)
        np.testing.assert_allclose(b.radiosity/(exact*1e-8),1.,rtol=2e-9,atol=2e-9)
    def test_corner_identity_and_overflow(self):
        scene=dict(vertices=np.array([[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]]),
            triangles=np.array([[0,1,2]]),front_patch=np.array([0]),back_patch=np.array([-1]),
            reflectance=np.array([[.5,.5,.5]]),emission=np.array([[0.,0.,0.]]))
        data=dict(scene_sha256=np.array(scene_fingerprint(scene)),direct_incident=np.ones((1,3)),full_incident=np.ones((1,3)))
        result=bake(scene,data)
        np.testing.assert_allclose(result['full_front'],.5/np.pi)
        self.assertTrue(np.all(result['full_back']==0))
        changed={**scene,'vertices':scene['vertices']+1}
        with self.assertRaises(ValueError):bake(changed,data)
        with self.assertRaises(ValueError):bake(scene,{**data,'full_incident':np.full((1,3),1e100)})
        modified={**scene,'corner_rgb':np.ones((1,3,3))}
        with self.assertRaises(ValueError):bake(modified,{**data,'scene_sha256':np.array(scene_fingerprint(modified))})
    def test_malformed(self):
        r=np.full((2,3),.4);e=np.ones((2,3));c=np.array([[0,10],[10,0]])
        for bad in [np.array([[0,11],[10,0]]),np.array([[0,-1],[0,1]]),c.astype(float)]:
            with self.assertRaises(ValueError):solve(bad,[1,1],r,e,10)
        with self.assertRaises(ValueError):solve(c,[1,0],r,e,10)
        with self.assertRaises(ValueError):solve(c,[1,1],np.ones((2,3)),e,10)
        with self.assertRaises(ValueError):solve(c,[1,1],r,np.full((2,3),np.nan),10)

if __name__=='__main__':unittest.main()
