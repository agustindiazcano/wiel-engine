import unittest
import numpy as np
from scipy.stats import qmc
from directional_albedo import specular_directional_albedo,build_directional_albedo
from indirect_partition import nonemissive_exitance,indirect_irradiance,vndf_directions,indirect_glossy_from_exitance,compose_indirect
class TestPartition(unittest.TestCase):
    @classmethod
    def setUpClass(cls):cls.t=build_directional_albedo()
    def test_exclude_emission_and_direct(self):
        np.testing.assert_array_equal(nonemissive_exitance([[5,3,1]],[[4,2,0]]),[[1,1,1]])
        np.testing.assert_array_equal(indirect_irradiance([[5,3,1]],[[4,2,0]]),[[1,1,1]])
        with self.assertRaises(ValueError):nonemissive_exitance([[1,1,1]],[[2,1,1]])
        with self.assertRaises(ValueError):indirect_irradiance([[1,1,1]],[[2,1,1]])
    def test_vndf_unit_furnace(self):
        q=qmc.Sobol(2,scramble=True,seed=719).random_base2(15)
        r=np.array([.196,.42,.965]);mu=np.array([.05,.6,.98])
        v=np.stack([np.sqrt(1-mu*mu),mu,np.zeros_like(mu)],axis=1);n=np.tile([0.,1.,0.],(3,1))
        dirs,w=vndf_directions(v,n,n,r,np.repeat(q[None],3,axis=0))
        np.testing.assert_allclose(np.linalg.norm(dirs,axis=-1),1,atol=1e-12)
        B=np.full((*w.shape,3),np.pi);x=indirect_glossy_from_exitance(w,B)
        ref=np.array([float(specular_directional_albedo(a,b,order_mu=256,order_phi=512)) for a,b in zip(r,mu)])
        np.testing.assert_allclose(x[:,0],ref,rtol=0,atol=1e-4)
        # No renormalization of missed draws.
        a=indirect_glossy_from_exitance([[1.,0.]],[[(np.pi,np.pi,np.pi),(np.pi,np.pi,np.pi)]])
        np.testing.assert_allclose(a,.5)
    def test_indirect_energy_partition(self):
        c=np.array([[.2,.5,.7]]);r=np.array([.4]);v=np.array([.7]);A,ab=self.t.lookup(r,v)
        H=np.ones((1,3))*np.pi;K=H*ab[:,None];S=np.repeat((1-A)[:,None],3,axis=1)
        z=compose_indirect(c,r,v,K,H,S,self.t)
        np.testing.assert_allclose(z[:,0],c*A[:,None]+S,atol=1e-13)
        np.testing.assert_allclose(z[:,1],c,atol=1e-13)
        with self.assertRaises(ValueError):compose_indirect(c,r,v,H*2,H,S,self.t)
if __name__=="__main__":unittest.main()
