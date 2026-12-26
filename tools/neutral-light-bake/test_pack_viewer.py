import unittest
import numpy as np
from transport import scene_fingerprint
from pack_viewer import pack,HEADER
from bake_corners import bake

def fixture():
    s=dict(vertices=np.array([[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[1.,1.,0.]]),
      triangles=np.array([[0,1,2],[1,3,2]]),front_patch=np.array([0,0]),back_patch=np.array([1,1]),
      reflectance=np.array([[.4,.4,.4],[.5,.5,.5]]),emission=np.zeros((2,3)))
    b=dict(scene_sha256=np.array(scene_fingerprint(s)),direct_incident=np.ones((2,3)),full_incident=np.ones((2,3))*2)
    return s,bake(s,b)
class Pack(unittest.TestCase):
    def test_identity_and_exact_duplicate_reconstruction(self):
        s,c=fixture()
        for half in (False,True):
            raw,_=pack(s,c,half,False);packed,m=pack(s,c,half,True)
            magic,ver,stride,nv,ni,width,res=HEADER.unpack_from(packed)
            self.assertEqual((magic,ver,nv,ni,width,res),(b"NLB1",1,4,6,2,0))
            v=np.frombuffer(packed[HEADER.size:HEADER.size+nv*stride],dtype=np.uint8).reshape(nv,stride)
            i=np.frombuffer(packed[HEADER.size+nv*stride:],dtype="<u2")
            self.assertEqual(v[i].tobytes(),raw)
    def test_shared_position_with_different_side_not_merged(self):
        s,c=fixture();c['full_back'][1,0,0]+=.2
        _,m=pack(s,c,False,True);self.assertEqual(m['vertices'],5)
    def test_invalid_identity_or_range(self):
        s,c=fixture();d={**c,"scene_sha256":np.array("x"*64)}
        with self.assertRaises(ValueError):pack(s,d)
        d={**c,"full_front":np.ones((2,3,3))*1e10}
        with self.assertRaises(ValueError):pack(s,d,True)
        with self.assertRaises(ValueError):pack(s,{**c,"full_back":np.ones((2,3,3))*np.nan})
    def test_half_precision_bound_and_zero(self):
        s,c=fixture();_,m=pack(s,c,True);self.assertLess(m['relative_linear_l2'],.001)
        for k in ('direct_front','direct_back','full_front','full_back'):c[k][...]=0.
        _,m=pack(s,c,True);self.assertEqual(m['relative_linear_l2'],0)
if __name__=="__main__":unittest.main()
