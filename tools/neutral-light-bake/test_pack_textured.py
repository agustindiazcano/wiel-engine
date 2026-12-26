import unittest
import numpy as np
from transport import scene_fingerprint
from pack_textured import pack,HEADER,texture_payload

def fixture():
    scene=dict(vertices=np.array([[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[1.,1.,0.]]),triangles=np.array([[0,1,2],[1,3,2]]),
        front_patch=np.array([0,0]),back_patch=np.array([1,1]),reflectance=np.array([[.4,.4,.4],[.5,.5,.5]]),emission=np.zeros((2,3)))
    f=scene_fingerprint(scene)
    corners={k:np.ones((2,3,3))*.25 for k in ("direct_front","direct_back","full_front","full_back")}
    corners["scene_sha256"]=np.array(f)
    norms=np.ones((16,4));norms[:,3]=0;norms[1,:]=[.5,.5,.5,.5]
    mapping=dict(scene_sha256=np.array(f),textures=np.full((1,512,512,3),128,np.uint8),norms=norms,layers=np.zeros(16,np.int32),
        uv=np.array([[[0.,0.],[1.,0.],[0.,1.]],[[1.,0.],[1.,1.],[0.,1.]]]),material=np.array([1,1]))
    return scene,corners,mapping

class PackTextured(unittest.TestCase):
    def test_exact_uv_seams_and_mips(self):
        s,c,m=fixture();mesh,atlas,norms,stat=pack(s,c,m)
        self.assertEqual(HEADER.unpack_from(mesh),(b"NTL1",1,56,4,6,2,0));self.assertEqual(len(atlas),1398100);self.assertEqual(len(norms),512)
        self.assertEqual(stat["texture_layers"],1);self.assertEqual(atlas[:4],bytes([128,128,128,255]))
        self.assertEqual(atlas[-4:],atlas[:4])
        m["uv"][1,0,0]+=.5
        self.assertEqual(pack(s,c,m)[3]["vertices"],5)
        m["material"][1]=0
        self.assertEqual(pack(s,c,m)[3]["vertices"],6)
    def test_reject_bad_identity_or_emitter(self):
        s,c,m=fixture();m["scene_sha256"]=np.array("bad")
        with self.assertRaises(ValueError):pack(s,c,m)
        s,c,m=fixture();s["emission"][1,0]=.1;c["scene_sha256"]=m["scene_sha256"]=np.array(scene_fingerprint(s))
        with self.assertRaisesRegex(ValueError,"emitting"):pack(s,c,m)
    def test_reject_headroom_invalid_atlas(self):
        s,c,m=fixture();m["norms"][1,:]=[.05,.05,.05,1.]
        with self.assertRaisesRegex(ValueError,"reflectance"):pack(s,c,m)
        s,c,m=fixture();m["layers"][1]=1
        with self.assertRaises(ValueError):pack(s,c,m)
        s,c,m=fixture();m["uv"][0,0,0]=np.nan
        with self.assertRaises(ValueError):pack(s,c,m)
        s,c,m=fixture();m["textures"]=m["textures"].astype(float)/255.
        with self.assertRaises(ValueError):pack(s,c,m)
if __name__=="__main__":unittest.main()
