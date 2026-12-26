"""Generate a neutral closed diffuse room + two decorative plinths.
Usage: python make_fixture.py output_directory [--resolution 10] [--power 11]
"""
import argparse
from pathlib import Path
import numpy as np
from scipy.stats import qmc

def make(n):
    V=[];F=[];front=[];rho=[];E=[]
    lo=np.array([-2.4,0.,-1.8]);hi=np.array([2.4,2.8,1.8])
    def face(axis,value,sign,L,H,reflectance,name):
        uv=[i for i in range(3) if i!=axis]
        nn=np.maximum(2,np.round((H[uv]-L[uv])*n/4.8).astype(int));step=(H[uv]-L[uv])/nn
        for i in range(nn[0]):
            for j in range(nn[1]):
                a=np.array(L[uv])+np.array([i,j])*step;points=[]
                for u,v in [(0,0),(1,0),(1,1),(0,1)]:
                    p=np.zeros(3);p[axis]=value;p[uv]=a+np.array([u,v])*step;points.append(p)
                p,q,r,s=points
                if np.cross(q-p,r-p)[axis]*sign<0:q,s=s,q
                c=(p+r)/2;is_light=name=='ceiling' and abs(c[0])<.82 and abs(c[2]+.30)<.63
                at=len(V);V.extend([p,q,r,s]);F.extend([[at,at+1,at+2],[at,at+2,at+3]])
                front.extend([len(rho)]*2);rho.append([0,0,0] if is_light else reflectance);E.append([16,14.8,12.8] if is_light else [0,0,0])
    for axis,names in enumerate([('left','right'),('floor','ceiling'),('back','front')]):
        for k,name in enumerate(names):
            refl={'left':(.20,.40,.58),'right':(.67,.48,.32),'floor':(.37,.25,.15),'ceiling':(.74,.74,.74),'back':(.73,.70,.64),'front':(.65,.67,.69)}[name]
            face(axis,[lo,hi][k][axis],1 if k==0 else -1,lo,hi,refl,name)
    for L,H,refl in [(np.array([-1.35,.025,-.92]),np.array([-.40,.96,.31]),(.76,.74,.70)),(np.array([.48,.025,-1.18]),np.array([1.39,1.44,-.29]),(.68,.70,.71))]:
        for axis in range(3):
            for side in (0,1):face(axis,[L,H][side][axis],-1 if side==0 else 1,L,H,refl,'plinth')
    return dict(vertices=np.array(V),triangles=np.array(F,dtype=np.int32),front_patch=np.array(front,np.int32),back_patch=np.full(len(F),-1,np.int32),reflectance=np.array(rho),emission=np.array(E))

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('out',type=Path);p.add_argument('--resolution',type=int,default=10);p.add_argument('--power',type=int,default=11);a=p.parse_args()
    if not 4<=a.resolution<=18 or not 6<=a.power<=14:raise ValueError("fixture bounds")
    a.out.mkdir(parents=True,exist_ok=True);np.savez_compressed(a.out/'scene.npz',**make(a.resolution));np.save(a.out/'rays.npy',qmc.Sobol(5,scramble=True,seed=813).random_base2(a.power))
