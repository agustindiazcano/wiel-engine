import unittest
import numpy as np
from downsample import filter_map


class FilterTests(unittest.TestCase):
    def test_linear_color(self):
        a=np.array([[0,255],[255,0]],np.uint8)
        rgb=np.repeat(a[...,None],3,axis=2)
        np.testing.assert_array_equal(filter_map(rgb,color=True),np.array([[[188,188,188]]],np.uint8))
    def test_scalar(self):
        a=np.array([[0,255],[255,0]],np.uint8)
        np.testing.assert_array_equal(filter_map(a,color=False),np.array([[128]],np.uint8))
    def test_odd_dimensions_rejected(self):
        with self.assertRaises(ValueError):filter_map(np.zeros((3,2),np.uint8),color=False)

if __name__=='__main__':unittest.main()
