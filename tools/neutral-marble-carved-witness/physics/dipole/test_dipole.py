import math, unittest
import numpy as np
from scipy.integrate import quad
from dipole import *

class Test(unittest.TestCase):
    def test_integral(self):
        for ss,a,n in [(2.62,.0041,1.5),(1.0,0.,1.),(.01,.003,2.5),(100.,.01,1.2),(3.,2.,1.5)]:
            m=create(ss,a,n)
            for lo,hi in [(0.,.001),(.01,1.),(1.,10.),(0.,np.inf),(1.,np.inf)]:
                z=quad(lambda r: 2*np.pi*r*float(density(m,r)),lo,hi,epsabs=1e-11)[0]
                self.assertAlmostEqual(float(annulus(m,lo,hi)),z,places=9)
            self.assertGreater(total(m),0.)
            self.assertLessEqual(total(m),1.)
    def test_partition(self):
        m=create(2.62,.0041)
        x=np.geomspace(1e-10,1e5,500)
        v=annulus(m,x[:-1],x[1:])
        self.assertTrue(np.all(v>=0))
        self.assertAlmostEqual(float(sum(v)+annulus(m,0,x[0])+tail(m,x[-1])),total(m),places=13)
    def test_near_degenerate(self):
        m=create(2.62,.0041);a=1e-6;b=np.nextafter(a,np.inf)
        got=float(annulus(m,a,b))
        ref=2*np.pi*a*float(density(m,a))*(b-a)
        self.assertGreater(got,0.)
        self.assertAlmostEqual(got/ref,1.,places=10)
    def test_sampling(self):
        rng=np.random.default_rng(122)
        for m in [create(2.62,.0041),create(.2,0.,2.5),create(1.,10.,1.1),Dipole(.5,1e-8,1e-2,2e-2,1.5)]:
            u=rng.uniform(.000001,1,10000);r,z=sample_radius(m,rng.random(len(u)),u)
            d=np.hypot(r,z)
            v=np.exp(-m.kappa*(d-z))*z/d
            self.assertLess(np.max(abs(v-u)),2e-11)
    def test_empirical(self):
        m=create(2.62,.0041);rng=np.random.default_rng(884)
        r,z=sample_radius(m,rng.random(200000),rng.uniform(1e-12,1,200000))
        expected=sample_cdf(m,np.array([.5,1,2,5,10,20,40]))
        measured=np.array([np.mean(r<=p) for p in (.5,1,2,5,10,20,40)])
        self.assertLess(np.max(abs(expected-measured)),.005)
    def test_extreme_domain(self):
        self.assertAlmostEqual(create(1e4,1e4,1.5).kappa,math.sqrt(6)*1e4,places=10)
        m=create(1e-5,0.,2.5);r,z=sample_radius(m,.99,1e-12)
        self.assertTrue(np.isfinite(r));self.assertGreater(float(r),1e10)
        self.assertGreater(float(sample_cdf(m,r)),.999999999)
    def test_invalid(self):
        for a in [(-1,1,1.5),(1,-1,1.5),(1,1,.9)]:
            with self.assertRaises(ValueError):create(*a)
        with self.assertRaises(ValueError):annulus(create(1.,.01),2.,1.)
        with self.assertRaises(ValueError):sample_radius(create(1.,.01),1.,.5)

if __name__=='__main__':unittest.main()
