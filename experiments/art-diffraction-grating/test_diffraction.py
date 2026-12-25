import unittest
import numpy as np
from diffraction import array_factor,direct,spectrum,lookup,Y
class Diffraction(unittest.TestCase):
    def test_integer_limits_and_zeros(self):
        for n in (2,3,12,47):
            np.testing.assert_allclose(array_factor(np.arange(-8,9),n),1,atol=1e-14)
            np.testing.assert_allclose(array_factor(np.arange(1,n)/n,n),0,atol=1e-14)
    def test_complex_amplitudes(self):
        q=np.random.default_rng(2027).uniform(-10,10,16384)
        for n in (2,5,12,31):
            np.testing.assert_allclose(array_factor(q,n),direct(q,n),atol=1e-12,rtol=1e-12)
            np.testing.assert_allclose(array_factor(q,n),array_factor(-q,n),atol=1e-14)
    def test_spectrum(self):
        q=np.random.default_rng(2028).uniform(0,1500,4096)
        rgb,lum=spectrum(q)
        self.assertTrue(np.min(rgb)>-1e-12)
        np.testing.assert_allclose(rgb@Y,lum,atol=4e-7,rtol=1e-6)
        table=spectrum(np.linspace(0,1500,8192))[0].astype(np.float32)
        self.assertLess(np.max(abs(lookup(q,table)-rgb)),.001)
        np.testing.assert_allclose(lookup(-q,table),lookup(q,table),atol=1e-14)
if __name__=='__main__': unittest.main()
