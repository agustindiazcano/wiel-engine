import unittest
import numpy as np
from scipy.stats import qmc
from directional_albedo import (build_directional_albedo,DirectionalAlbedo,fresnel_dielectric,cosine_average,specular_directional_albedo,save_table,load_table,TABLE_VERSION,IOR)
class TestAlbedo(unittest.TestCase):
    @classmethod
    def setUpClass(cls):cls.table=build_directional_albedo()
    def test_fresnel(self):
        np.testing.assert_allclose(fresnel_dielectric([0.,1.]),[1.,.04],atol=2e-16)
        self.assertAlmostEqual(float(fresnel_dielectric(np.cos(np.pi/3))),.08918671280221274,places=14)
    def test_exact_interpolant_average(self):
        u=np.array([0.,.1,.7,1.]);a=.2+.5*u
        self.assertAlmostEqual(float(cosine_average(u,a)),.2+1./3.,places=15)
        x,w=np.polynomial.legendre.leggauss(12);t=self.table
        for r in [.196,.5137,.965]:
            integral=0.
            for l,h in zip(t.view_cosine[:-1],t.view_cosine[1:]):
                z=(l+h)/2+(h-l)/2*x;a,ab=t.lookup(r,z);integral+=np.sum(a*z*w)*(h-l)
            self.assertAlmostEqual(integral,float(ab[0]),places=13)
    def test_heldout_furnace(self):
        t=self.table;u=np.array([0.,.0001,.001,.005,.01,.02,.035,.05,.1,.2,.3,.4,.5,.6,.7,.8,.9,.95,1.]);maxerr=0.
        for r in [.18,.196,.207,.241,.312,.417,.547,.713,.835,.965,.98]:
            ref=specular_directional_albedo(r,u,order_mu=256,order_phi=512);a,ab=t.lookup(r,u)
            for rho in [0.,.3,1.]:
                expected=(1.-a)+rho*a;actual=ref+rho*a;maxerr=max(maxerr,float(np.max(abs(actual-expected))))
                self.assertLessEqual(float(actual.max()),1.+1e-4)
        print('heldout furnace maximum abs error',maxerr);self.assertLess(maxerr,1e-4)
    def test_independent_vndf(self):
        q=qmc.Sobol(2,scramble=True,seed=2027).random_base2(18)
        def unit(x):return x/np.linalg.norm(x,axis=-1,keepdims=True)
        for r,mu in [(.196,0.),(.196,.05),(.196,.9),(.965,.005),(.965,.5)]:
            a=r*r;v=np.array([np.sqrt(1-mu*mu),0.,mu]);vh=unit(v*np.array([a,a,1.]));z=1-q[:,0]*(1+vh[2]);phi=2*np.pi*q[:,1];rad=np.sqrt(np.maximum(0,1-z*z))
            m=unit((np.stack((rad*np.cos(phi),rad*np.sin(phi),z),-1)+vh)*np.array([a,a,1.]));vm=m@v;l=np.maximum(2*vm*m[:,2]-mu,0);g1=2*l/(l+np.sqrt(a*a+(1-a*a)*l*l))
            ref=np.mean(fresnel_dielectric(np.clip(vm,0,1))*g1);actual=float(specular_directional_albedo(r,mu,order_mu=256,order_phi=512));self.assertLess(abs(actual-ref),8e-6)
    def test_determinism_and_nodes(self):
        a=build_directional_albedo(rough_nodes=5,view_nodes=7,order_mu=32,order_phi=64);b=build_directional_albedo(rough_nodes=5,view_nodes=7,order_mu=32,order_phi=64)
        np.testing.assert_array_equal(a.remaining,b.remaining);np.testing.assert_array_equal(a.abar,b.abar)
        r,u=np.meshgrid(a.roughness,a.view_cosine,indexing='ij');out,avg=a.lookup(r,u);np.testing.assert_array_equal(out,a.remaining);self.assertFalse(a.remaining.flags.writeable)
    def test_serialization(self):
        import io
        buf=io.BytesIO();save_table(self.table,buf);buf.seek(0);t=load_table(buf);np.testing.assert_array_equal(t.remaining,self.table.remaining);np.testing.assert_array_equal(t.abar,self.table.abar)
        bad=io.BytesIO();np.savez_compressed(bad,version=np.array(TABLE_VERSION),ior=np.array(IOR),roughness=t.roughness,view_cosine=t.view_cosine,remaining=t.remaining,abar=t.abar*.9);bad.seek(0)
        with self.assertRaises(ValueError):load_table(bad)
    def test_validation(self):
        for r,u in [(.179,.5),(.981,.5),(.5,-.1),(.5,1.1),(.5,np.nan)]:
            with self.assertRaises(ValueError):self.table.lookup(r,u)
        with self.assertRaises(ValueError):fresnel_dielectric(1.01)
        with self.assertRaises(ValueError):build_directional_albedo(order_mu=512,order_phi=2048)
        with self.assertRaises(ValueError):DirectionalAlbedo([.18,.98],[0.,.8],np.full((2,2),.8))
if __name__=='__main__':unittest.main()
