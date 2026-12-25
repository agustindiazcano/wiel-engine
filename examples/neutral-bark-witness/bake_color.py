"""Offline decorative bark diffuse bake for the accompanying neutral GLB.
The input GLB must have a single primitive with float32 POSITION/NORMAL
and normalized uint8 RGBA COLOR_0 laid out as contiguous accessors.
No runtime renderer or material changes. Use CC0 Tree Bark 03 diffuse.
"""
import argparse, json, struct
from pathlib import Path
import numpy as np
from PIL import Image

def bake(src:Path,image:Path,out:Path):
 data=bytearray(src.read_bytes())
 magic,ver,total=struct.unpack_from('<4sII',data,0)
 if (magic,ver,total)!=(b'glTF',2,len(data)):raise ValueError('Expected GLB2')
 jlen,jtype=struct.unpack_from('<I4s',data,12); doc=json.loads(data[20:20+jlen]);blen,btype=struct.unpack_from('<I4s',data,20+jlen);off=28+jlen
 if jtype!=b'JSON' or btype!=b'BIN\0' or off+blen!=len(data):raise ValueError('Unsupported GLB chunks')
 prim=doc['meshes'][0]['primitives'][0]
 def read(name,typ,ctype,dtype,components):
  ac=doc['accessors'][prim['attributes'][name]];vw=doc['bufferViews'][ac['bufferView']]
  if ac['type']!=typ or ac['componentType']!=ctype or 'sparse'in ac or 'byteStride'in vw or vw['buffer']!=0:raise ValueError(name)
  start=off+vw.get('byteOffset',0)+ac.get('byteOffset',0);a=np.frombuffer(data,dtype=dtype,count=ac['count']*components,offset=start).reshape(-1,components)
  return a,start
 p,_=read('POSITION','VEC3',5126,'<f4',3);n,_=read('NORMAL','VEC3',5126,'<f4',3);c,offset=read('COLOR_0','VEC4',5121,np.uint8,4)
 if len(p)!=len(n) or len(p)!=len(c):raise ValueError('Mismatched attribute lengths')
 img=np.asarray(Image.open(image).convert('RGB'),dtype=np.float64)/255
 img=np.where(img<=.04045,img/12.92,((img+.055)/1.055)**2.4)
 def bilerp(u,v):
  H,W=img.shape[:2];x=(u%1)*W-.5;y=((1-v)%1)*H-.5
  i=np.floor(x).astype(int);j=np.floor(y).astype(int);fx=(x-i)[...,None];fy=(y-j)[...,None]
  return ((1-fx)*(1-fy)*img[j%H,i%W]+fx*(1-fy)*img[j%H,(i+1)%W]+(1-fx)*fy*img[(j+1)%H,i%W]+fx*fy*img[(j+1)%H,(i+1)%W])
 weights=np.abs(n.astype(np.float64))**6;weights/=weights.sum(1)[:,None]
 x,y,z=p.T
 linear=np.sum(np.stack([bilerp(-z+.29,y+.09),bilerp(x+.29,z+.09),bilerp(x+.29,y+.09)],axis=1)*weights[...,None],axis=1)
 c[:, :3]=np.round(np.clip(linear,0,1)*255).astype(np.uint8)
 out.write_bytes(data)
if __name__=='__main__':
 a=argparse.ArgumentParser();a.add_argument('input',type=Path);a.add_argument('diffuse',type=Path);a.add_argument('output',type=Path);q=a.parse_args();bake(q.input,q.diffuse,q.output)
