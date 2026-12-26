import hashlib,unittest,numpy as np
from collections import Counter
from adaptive_profile import adaptive_knots,cushion,cushion_grid,ellipsoid,chord_distance,FLOOR,PH_CONTACT_BEGIN,PH_FLAT_BEGIN,PI

def digest(a):return hashlib.sha256(np.round(a,12).astype('<f8').tobytes()).hexdigest()

def mesh(th,ph,surface):
 az,nr=len(th),len(ph)-1
 v=np.vstack([surface(0,ph[0]),surface(th[None,:],ph[1:-1,None]).reshape(-1,3),surface(0,ph[-1])]);bot=len(v)-1;faces=[]
 for j in range(az):faces.append((0,1+j,1+(j+1)%az))
 for i in range(nr-2):
  for j in range(az):
   a=1+i*az+j;b=1+i*az+(j+1)%az;c=b+az;d=a+az;faces.extend([(a,d,c),(a,c,b)])
 start=1+(nr-2)*az
 for j in range(az):faces.append((bot,start+(j+1)%az,start+j))
 return v,np.array(faces)

def heldout_chord(surface,k,axis):
 vals=np.linspace(0,1,1025)[1:-1]+.00007;tt=(k[:-1,None]+np.diff(k)[:,None]*vals).ravel();idx=np.repeat(np.arange(len(k)-1),len(vals));cross=np.linspace(.032,PI-.04,53) if axis==0 else np.linspace(.03,2*PI-.033,73)
 if axis==0:P=surface(tt[:,None],cross[None,:]);A=surface(k[idx,None],cross[None,:]);B=surface(k[idx+1,None],cross[None,:])
 else:P=surface(cross[None,:],tt[:,None]);A=surface(cross[None,:],k[idx,None]);B=surface(cross[None,:],k[idx+1,None])
 return float(chord_distance(P,A,B).max())
class Tests(unittest.TestCase):
 def test_exact_cushion_grid(self):
  th,ph=cushion_grid();self.assertEqual((len(th),len(ph)),(96,33));self.assertEqual(digest(th),'040d997e0cf15554d7dc24624d7998a8bc64645b3a92a287a55ea96e629daabe');self.assertEqual(digest(ph),'9d5a17cff0df6d105ca9e9f59a5e756399e46c915993b2b859069dfac0bfae2c');self.assertTrue(all(x in ph for x in [0,PI/2,PH_CONTACT_BEGIN,PH_FLAT_BEGIN,PI]));self.assertTrue(np.all(np.diff(th)>0));self.assertTrue(np.all(np.diff(ph)>0))
  v,f=mesh(th,ph,cushion);self.assertEqual((len(v),len(f)),(2978,5952));self.assertTrue(np.array_equal(v[[0,-1],:2],np.zeros((2,2))));tri=v[f];cross=np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]);areas=np.linalg.norm(cross,axis=-1)/2;self.assertGreater(areas.min(),1e-9)
  edges=Counter((int(a),int(b)) for face in f for a,b in zip(face,np.roll(face,-1)));self.assertTrue(all(n==1 and edges[(b,a)]==1 for (a,b),n in edges.items()));self.assertGreater(np.sum(np.einsum('ij,ij->i',tri[:,0],np.cross(tri[:,1],tri[:,2])))/6,0)
  contact=np.all(abs(tri[:,:,2]-FLOOR)<1e-12,axis=1);self.assertAlmostEqual(float(areas[contact].sum()),.12537955695583042,delta=1e-8);self.assertAlmostEqual(float(v[:,2].min()-.092),.00015,places=12)
 def test_second_surface(self):
  for axis,n,m,f in [(0,32,np.linspace(0,2*PI,5),np.linspace(.021,PI-.021,59)),(1,16,[0,PI/2,PI],np.linspace(0,2*PI,61,endpoint=False))]:
   k=adaptive_knots(ellipsoid,n,m,f,axis);un=np.linspace(m[0],m[-1],n+1);a,b=heldout_chord(ellipsoid,k,axis),heldout_chord(ellipsoid,un,axis);self.assertLessEqual(a,b+1e-12)
   if axis==0:self.assertLess(a/b,.8)
   else:self.assertAlmostEqual(a,b,places=12)
 def test_reject(self):
  for args in [(0,[0,1],[0],0),(8,[0,0],[0],0),(8,[1,0],[0],0),(8,[0,np.nan],[0],0),(8,[0,1],[np.inf],0),(8,[0,1],[0],2),(2,[0,.2,.4,1],[0],0)]:
   with self.assertRaises(ValueError):adaptive_knots(ellipsoid,*args)
  with self.assertRaises(ValueError):adaptive_knots(lambda u,v:np.zeros((3,)),8,[0,1],[0,.2],0)
  with self.assertRaises(ValueError):adaptive_knots(lambda u,v:np.full(np.broadcast_shapes(np.shape(u),np.shape(v))+(3,),np.nan),8,[0,1],[0,.2],0)
  with self.assertRaises(ValueError):adaptive_knots(ellipsoid,4096,[0,1],np.linspace(0,1,1000),0)
if __name__=='__main__':unittest.main()
