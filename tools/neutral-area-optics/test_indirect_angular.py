import unittest
import numpy as np
from directional_albedo import build_directional_albedo
from indirect_angular import AngularBins,compress_indirect,evaluate_weighted,evaluate_queries,save_bins,load_bins

def unit(x):
    x=np.asarray(x,float);return x/np.linalg.norm(x,axis=-1,keepdims=True)

class TestIndirectAngular(unittest.TestCase):
    @classmethod
    def setUpClass(cls):cls.t=build_directional_albedo()
    def test_single_direction_and_zero_channel(self):
        D=np.array([[[0.,1.,0.]]*4]);pdf=np.full((1,4),1/(2*np.pi));hits=np.array([[0,0,0,-1]])
        B=np.array([[2.,1.,.5]]);H=np.array([[.3,0.,.12]])
        a=compress_indirect(D,pdf,hits,B,H,storage="f16")
        W,M=a.decode();K,h=evaluate_weighted(W,M,[[0,1,0]],[.4],self.t)
        A,_=self.t.lookup(.4,1.)
        np.testing.assert_allclose(h,H,atol=1e-14);np.testing.assert_allclose(K,H*A,atol=1e-14)
        self.assertFalse(a.weights.flags.writeable)
    def test_flat_moment_exact_and_quantized(self):
        rng=np.random.default_rng(18);D=unit(rng.normal(size=(4,1024,3)));D[:,:,1]=abs(D[:,:,1])
        pdf=np.full(D.shape[:2],1/(2*np.pi));hits=rng.integers(0,5,size=D.shape[:2]);B=rng.random((5,3));H=rng.random((4,3));H[2,1]=0
        for storage in ('f16','f32','f64'):
            a=compress_indirect(D,pdf,hits,B,H,storage=storage);W,M=a.decode()
            self.assertLessEqual(float(np.max(np.linalg.norm(M,axis=-1)-W)),1e-12)
            _,h=evaluate_weighted(W,M,np.tile([0.,1.,0.],(4,1)),[.2,.4,.6,.8],self.t)
            np.testing.assert_allclose(h,H,rtol=0,atol=1e-13)
    def test_independent_nonlinear_reference(self):
        rng=np.random.default_rng(311)
        # Uniform hemisphere directions and nonconstant RGB ray radiance.
        mu=rng.random((1,4096));phi=rng.uniform(0,2*np.pi,mu.shape)
        D=np.stack([np.sqrt(1-mu*mu)*np.cos(phi),mu,np.sqrt(1-mu*mu)*np.sin(phi)],axis=-1)
        pdf=np.full(mu.shape,1/(2*np.pi));hits=rng.integers(0,16,size=mu.shape);B=rng.random((16,3))
        wt=B[hits]/(np.pi*pdf[...,None]*D.shape[1]);H=np.einsum("prc,pr->pc",wt,D[...,1])
        coarse=compress_indirect(D,pdf,hits,B,H,ny=4,nphi=8,storage="f64");fine=compress_indirect(D,pdf,hits,B,H,ny=12,nphi=24,storage="f16")
        normals=unit(np.stack([rng.uniform(-.45,.45,48),np.ones(48),rng.uniform(-.45,.45,48)],axis=1));rough=rng.uniform(.19,.95,48)
        uu=np.clip(D[0]@normals.T,0,1);a,_=self.t.lookup(rough[None,:],uu);exact=(uu*a).T@wt[0]
        def prediction(b):
            W,M=b.decode();return evaluate_weighted(np.broadcast_to(W,(len(normals),*W.shape[1:])),np.broadcast_to(M,(len(normals),*M.shape[1:])),normals,rough,self.t)[0]
        e0=np.linalg.norm(prediction(coarse)-exact)/np.linalg.norm(exact);e1=np.linalg.norm(prediction(fine)-exact)/np.linalg.norm(exact)
        print("synthetic angular compression coarse/fine",e0,e1)
        self.assertLess(e1,.003);self.assertLess(e1,e0*.5)
    def test_slanted_direction_and_specialized_query_lookup(self):
        D=np.array([[[np.sqrt(.75),.5,0.]]*4]);pdf=np.full((1,4),1/(2*np.pi));hits=np.zeros((1,4),int);B=np.ones((1,3));H=np.array([[.3,.7,0.]])
        a=compress_indirect(D,pdf,hits,B,H,storage="f64");W,M=a.decode()
        n=unit([[0,1,0],[.2,1,0]]);r=np.array([.32,.67])
        K,Q=evaluate_queries(a,n,r,self.t)
        mu=n@D[0,0];A,_=self.t.lookup(r,mu)
        # Quantization perturbs shortened directions slightly; heldout tilted
        # control bounded, flat closure exact.
        np.testing.assert_allclose(Q[0,0],H[0],atol=1e-13)
        np.testing.assert_allclose(K[0,0],H[0]*A[0],rtol=1e-13,atol=1e-13)
        np.testing.assert_allclose(Q[0,1],2*H[0]*mu[1],rtol=.002,atol=1e-8)
        k,h=evaluate_weighted(np.repeat(W,2,axis=0),np.repeat(M,2,axis=0),n,r,self.t)
        np.testing.assert_allclose(k,K[0],rtol=1e-13,atol=1e-13);np.testing.assert_allclose(h,Q[0],rtol=1e-13,atol=1e-13)
        a16=compress_indirect(D,pdf,hits,B,H,storage="f16");K16,Q16=evaluate_queries(a16,n,r,self.t)
        np.testing.assert_allclose(Q16[0,0],H[0],atol=1e-13)
        np.testing.assert_allclose(K16,K,rtol=.002,atol=1e-7)
    def test_serialization_and_fingerprint(self):
        import tempfile
        from pathlib import Path
        D=np.array([[[0.,1.,0.]]]);pdf=np.array([[1/(2*np.pi)]]);ix=np.array([[0]]);B=np.ones((1,3));H=np.ones((1,3))
        a=compress_indirect(D,pdf,ix,B,H);h="a"*64
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp)/"bins.npz";save_bins(p,a,h)
            b,hash0=load_bins(p,h);self.assertEqual(h,hash0);np.testing.assert_array_equal(a.weights,b.weights)
            with self.assertRaises(ValueError):load_bins(p,"b"*64)
            with self.assertRaises(FileExistsError):save_bins(p,a,h)
            bad=Path(tmp)/"bad.npz";np.savez_compressed(bad,version=np.array("wrong"),source_sha256=np.array(h),weights=a.weights,moments=a.moments,irradiance=a.irradiance,ny=np.array(12),nphi=np.array(24))
            with self.assertRaises(ValueError):load_bins(bad)
    def test_invalid_contract(self):
        D=np.array([[[0.,1.,0.]]]);pdf=np.array([[1/(2*np.pi)]]);ix=np.array([[0]]);B=np.ones((1,3));H=np.ones((1,3))
        with self.assertRaises(ValueError):compress_indirect(D,pdf,np.array([[-1]]),B,H)
        with self.assertRaises(ValueError):compress_indirect(-D,pdf,ix,B,H)
        with self.assertRaises(ValueError):compress_indirect(D,np.zeros_like(pdf),ix,B,H)
        with self.assertRaises(ValueError):compress_indirect(D,pdf,ix,-B,H)
        with self.assertRaises(ValueError):compress_indirect(D,pdf,ix,B,H,ny=0)
        with self.assertRaises(ValueError):compress_indirect(D,pdf,ix,B,H*1e308)
        with self.assertRaises(ValueError):compress_indirect(D,pdf,ix,B,H,ny=64,nphi=128)
        a=compress_indirect(D,pdf,ix,B,H);W=a.weights.copy();M=a.moments.copy()
        M*=2
        with self.assertRaises(ValueError):AngularBins(W,M,H,12,24)
        W,M=a.decode()
        with self.assertRaises(ValueError):evaluate_weighted(W,M,[[0,-1,0]],[.5],self.t)
if __name__=="__main__":unittest.main()
