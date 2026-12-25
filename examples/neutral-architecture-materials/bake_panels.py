"""Standalone neutral architectural corner with existing COLOR_0-only glTF format."""
from pathlib import Path
from PIL import Image
from scipy.ndimage import gaussian_filter
import numpy as np,json,struct,hashlib
P=Path(__file__).parent
specs=[{'name':'TerracottaFloor','asset':'floor','tile_m':2.1,'width':3.2,'height':2.4,'nx':145,'ny':109,'origin':[-1.6,0,1.2],'u':[1,0,0],'v':[0,0,-1],'normal':[0,1,0]},
       {'name':'BrickWall','asset':'wall','tile_m':2.0,'width':3.2,'height':2.4,'nx':145,'ny':109,'origin':[-1.6,0,-1.2],'u':[1,0,0],'v':[0,1,0],'normal':[0,0,1]}]
def read(name):
    a=np.asarray(Image.open(P/'reference'/(name+'-diff.jpg')).convert('RGB'),dtype=np.float64)/255
    return np.where(a<=.04045,a/12.92,((a+.055)/1.055)**2.4)
def bilerp(a,u,v):
    H,W=a.shape[:2];x=(u%1)*W-.5;y=((1-v)%1)*H-.5
    i=np.floor(x).astype(int);j=np.floor(y).astype(int);fx=(x-i)[:,None];fy=(y-j)[:,None]
    return (1-fx)*(1-fy)*a[j%H,i%W]+fx*(1-fy)*a[j%H,(i+1)%W]+(1-fx)*fy*a[(j+1)%H,i%W]+fx*fy*a[(j+1)%H,(i+1)%W]
def axis(a,extent,tile,N,k,adaptive):
    if not adaptive:return np.linspace(0,extent,N)
    lum=a@np.array([.2126,.7152,.0722]);g=np.abs(np.roll(lum,-1,axis=k)-lum)
    prof=g.mean(axis=1-k)
    # regular floor with bounded gradient-adaptive density; physical extent may repeat.
    t=np.linspace(0,extent,8193);u=(t/tile)%1
    if k==0:u=(1-u)%1
    src=np.interp(u*len(prof),np.arange(len(prof)+1),np.r_[prof,prof[0]])
    norm=max(1e-6,np.quantile(src,.88))
    den=1+2.4*np.clip(src/norm,0,3.5)
    c=np.cumsum(np.r_[0,((den[:-1]+den[1:])/2)]);c=c/c[-1]
    return np.interp(np.linspace(0,1,N),c,t)
def make(s,adaptive):
    raw=read(s['asset']);filt=gaussian_filter(raw,sigma=(1.5,1.5,0),mode='wrap')
    x=axis(filt,s['width'],s['tile_m'],s['nx'],1,adaptive)
    y=axis(filt,s['height'],s['tile_m'],s['ny'],0,adaptive)
    X,Y=np.meshgrid(x,y,indexing='xy');q=np.column_stack([X.ravel(),Y.ravel()])
    p=np.asarray(s['origin'])+q[:,0,None]*np.asarray(s['u'])+q[:,1,None]*np.asarray(s['v'])
    n=np.repeat(np.asarray(s['normal'])[None,:],len(p),axis=0)
    m=s['nx'];tris=[]
    for j in range(s['ny']-1):
      for i in range(m-1):
        a=j*m+i;tris.extend([(a,a+1,a+m+1),(a,a+m+1,a+m)])
    tri=np.asarray(tris,dtype=np.uint16)
    # orientation chosen +Y floor and +Z wall
    cr=np.cross(p[tri[:,1]]-p[tri[:,0]],p[tri[:,2]]-p[tri[:,0]])
    assert (cr@np.asarray(s['normal'])>0).all()
    linear=bilerp(filt,q[:,0]/s['tile_m'],q[:,1]/s['tile_m'])
    col=np.round(np.clip(linear,0,1)*255).astype(np.uint8)
    # fixed physical-region mean based on actual source, independent of sample density.
    u0,v0=np.meshgrid(np.linspace(0,s['width'],401),np.linspace(0,s['height'],301))
    mean=bilerp(filt,u0.ravel()/s['tile_m'],v0.ravel()/s['tile_m']).mean(0)
    # evaluate actual triangular interpolation at 4 interior locations/face,
    # area weighted, vs continuous filtered and unfiltered source.
    B=np.array([[1/3]*3,[.6,.2,.2],[.2,.6,.2],[.2,.2,.6]])
    xy=np.einsum('sj,tjc->tsc',B,q[tri]).reshape(-1,2)
    pred=np.einsum('sj,tjc->tsc',B,col[tri]/255).reshape(-1,3)
    truth=bilerp(filt,xy[:,0]/s['tile_m'],xy[:,1]/s['tile_m'])
    raw_truth=bilerp(raw,xy[:,0]/s['tile_m'],xy[:,1]/s['tile_m'])
    area=np.linalg.norm(cr,axis=1)*.5;w=np.repeat(area/4,4);w=w/w.sum()
    err=lambda a,b:float(np.sum(np.abs(a-b).mean(1)*w))
    st={'samples':len(xy),'baked_mae_vs_filtered':err(pred,truth),'baked_mae_vs_raw':err(pred,raw_truth),'uniform_color_mae_vs_filtered':err(np.round(mean*255)/255,truth),'max_edge_spacing_m':[float(np.diff(x).max()),float(np.diff(y).max())],'min_edge_spacing_m':[float(np.diff(x).min()),float(np.diff(y).min())]}
    return p.astype('<f4'),n.astype('<f4'),tri,col,mean,st
data=[];metrics={}
for s in specs:
    a=make(s,True);u=make(s,False)
    # choose in-domain better texture approximation, evaluate native same selected geometry.
    selected='adaptive' if a[-1]['baked_mae_vs_raw']<u[-1]['baked_mae_vs_raw'] else 'regular'
    d=a if selected=='adaptive' else u
    metrics[s['asset']]={'title':s['name'],'selected_grid':selected,'adaptive':a[-1],'regular':u[-1],'vertices':len(d[0]),'triangles':len(d[2]),'tile_m':s['tile_m'],'width_m':s['width'],'height_m':s['height'],'linear_mean':d[4].tolist(),'source_sha256':hashlib.sha256((P/'reference'/(s['asset']+'-diff.jpg')).read_bytes()).hexdigest()}
    data.append((s,*d[:5]))
def write(path,baked):
    chunks=[];views=[];acc=[];meshes=[];nodes=[]
    def attr(a,ctype,typ,target,normalized=False,position=False):
        b=a.tobytes();o=sum(len(x) for x in chunks);views.append({'buffer':0,'byteOffset':o,'byteLength':len(b),'target':target})
        ac={'bufferView':len(views)-1,'componentType':ctype,'count':len(a),'type':typ}
        if normalized:ac['normalized']=True
        if position:ac.update(min=a.min(0).tolist(),max=a.max(0).tolist())
        acc.append(ac);chunks.append(b+b'\0'*((-len(b))%4));return len(acc)-1
    for s,p,n,tri,col,mean in data:
        c=col if baked else np.repeat(np.round(mean*255).astype(np.uint8)[None,:],len(p),axis=0)
        c=np.column_stack((c,np.full(len(p),255,np.uint8)))
        ids=[attr(p,5126,'VEC3',34962,position=True),attr(n,5126,'VEC3',34962),attr(c,5121,'VEC4',34962,True),attr(tri.ravel(),5123,'SCALAR',34963)]
        meshes.append({'primitives':[{'attributes':{'POSITION':ids[0],'NORMAL':ids[1],'COLOR_0':ids[2]},'indices':ids[3],'material':0}]});nodes.append({'name':s['name'],'mesh':len(meshes)-1})
    buf=b''.join(chunks)
    doc={'asset':{'version':'2.0','generator':'Neutral architectural asset vertex-color study'},'buffers':[{'byteLength':len(buf)}],'bufferViews':views,'accessors':acc,'materials':[{'name':'plain.gallery','pbrMetallicRoughness':{'baseColorFactor':[1,1,1,1],'metallicFactor':0,'roughnessFactor':.85}}],'meshes':meshes,'nodes':nodes,'scenes':[{'nodes':list(range(len(nodes)))}],'scene':0}
    j=json.dumps(doc,separators=(',',':')).encode();j+=b' '*((-len(j))%4)
    path.write_bytes(struct.pack('<4sII',b'glTF',2,12+8+len(j)+8+len(buf))+struct.pack('<I4s',len(j),b'JSON')+j+struct.pack('<I4s',len(buf),b'BIN\0')+buf)
    return len(buf)
metrics['glb_bin_bytes']={'uniform':write(P/'uniform.glb',False),'baked':write(P/'baked.glb',True)}
metrics['file_bytes']={k:(P/(k+'.glb')).stat().st_size for k in ('uniform','baked')}
metrics['note']='Same geometry/normal/material ID and buffer length. Existing texture-free vertex-color format; no fine normal/roughness/height, no hardware throughput claim. Adaptive grids evaluated vs regular before choosing. Pre-filtered diffuse 1.5 texture pixels, spatial sampling still coarse.'
(P/'bake-metrics.json').write_text(json.dumps(metrics,indent=2));print(json.dumps(metrics,indent=2))
