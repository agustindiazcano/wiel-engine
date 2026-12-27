"""Standalone decorative tile GLB packer, core glTF 2.0 only.
Original tile geometry is separate from CC0 photo atlas. The pure glTF
material intentionally omits Cycles world-space pigment and bump nodes.
"""
import hashlib, io, json, math, struct, sys
from pathlib import Path
import numpy as np
from PIL import Image

def read_glb(p):
    blob=Path(p).read_bytes()
    magic,version,size=struct.unpack_from('<4sII',blob)
    assert (magic,version,size)==(b'glTF',2,len(blob))
    jn,jt=struct.unpack_from('<I4s',blob,12); assert jt==b'JSON'
    end=20+jn; bn,bt=struct.unpack_from('<I4s',blob,end);assert bt==b'BIN\0' and end+8+bn==len(blob)
    return json.loads(blob[20:end]),blob[end+8:]

def pack(src,out,shared=True,layout=None):
    src,out=Path(src),Path(out)
    report=json.loads(Path(layout or src/'linked-geometry.json').read_text())
    C=np.array([[1,0,0],[0,0,1],[0,-1,0]],np.float32)
    theta=math.radians(24)
    protos={}
    for k,m in report['prototype_meshes'].items():
        d=np.load(src/f'linked-{k}.npz',allow_pickle=False)
        v=d['vertices_m'].astype(np.float32);f=d['faces'];n=d['corner_normals'].astype(np.float32)
        nt,ny=m['arc_segments'],m['longitudinal_segments']
        plane=(nt+1)*(ny+1)
        assert len(v)==2*plane
        q,i=np.divmod(np.arange(len(v))%plane,nt+1)
        var=int(k.rsplit('-',1)[1])
        uv=np.stack(((var*272+8.5+(i/nt)*255)/1360,1-(8.5+(q/ny)*447)/464),axis=1).astype(np.float32)
        native_uv=d['corner_uv'].astype(np.float32).copy();native_uv[...,1]=1-native_uv[...,1]
        np.testing.assert_allclose(native_uv,uv[f],atol=1.2e-7,rtol=0)
        packed=np.concatenate((v[f].reshape(-1,3)@C.T,n.reshape(-1,3)@C.T,native_uv.reshape(-1,2)),axis=1)
        unique,inv=np.unique(packed,axis=0,return_inverse=True)
        protos[k]=(np.ascontiguousarray(unique[:,:3],dtype='<f4'),np.ascontiguousarray(unique[:,3:6],dtype='<f4'),np.ascontiguousarray(unique[:,6:],dtype='<f4'),np.ascontiguousarray(inv,dtype='<u2' if len(unique)<65536 else '<u4'))
    g={'asset':{'version':'2.0','generator':'Original neutral decorative roof PBR witness'},'scene':0,'scenes':[{'nodes':list(range(len(report['placements'])))}],'nodes':[],'meshes':[],'buffers':[],'bufferViews':[],'accessors':[]}
    buf=bytearray()
    def view(blob,target=None):
        while len(buf)%4:buf.append(0)
        j=len(g['bufferViews']);d={'buffer':0,'byteOffset':len(buf),'byteLength':len(blob)}
        if target is not None:d['target']=target
        g['bufferViews'].append(d);buf.extend(blob);return j
    def accessor(a,target,typ,ct):
        j=len(g['accessors']);g['accessors'].append({'bufferView':view(a.tobytes(),target),'componentType':ct,'count':len(a),'type':typ,'min':a.min(0).reshape(-1).tolist(),'max':a.max(0).reshape(-1).tolist()});return j
    diff=(src/'source/roof-face-diff.png').read_bytes()
    rough=np.asarray(Image.open(src/'source/roof-face-rough.png').convert('L'))
    mr=np.empty((*rough.shape,3),np.uint8);mr[:,:,0]=255;mr[:,:,1]=rough;mr[:,:,2]=0
    png=io.BytesIO();Image.fromarray(mr).save(png,format='PNG')
    g['images']=[{'bufferView':view(diff),'mimeType':'image/png','name':'CC0 Roof09 face atlas'},{'bufferView':view(png.getvalue()),'mimeType':'image/png','name':'R=unused G=roughness B=0 dielectric'}]
    g['samplers']=[{'magFilter':9729,'minFilter':9987,'wrapS':33071,'wrapT':33071}]
    g['textures']=[{'sampler':0,'source':0},{'sampler':0,'source':1}]
    g['materials']=[{'name':'Roof09 ceramic (portable PBR approximation)','pbrMetallicRoughness':{'baseColorTexture':{'index':0},'metallicRoughnessTexture':{'index':1},'roughnessFactor':1.0,'metallicFactor':1.0}}]
    meshmap={}
    def mesh(k):
        if shared and k in meshmap:return meshmap[k]
        pos,nrm,uv,ix=protos[k]
        p={'attributes':{'POSITION':accessor(pos,34962,'VEC3',5126),'NORMAL':accessor(nrm,34962,'VEC3',5126),'TEXCOORD_0':accessor(uv,34962,'VEC2',5126)},'indices':accessor(ix,34963,'SCALAR',5123 if ix.dtype.itemsize==2 else 5125),'material':0,'mode':4}
        j=len(g['meshes']);g['meshes'].append({'name':k,'primitives':[p]});meshmap[k]=j;return j
    for p in report['placements']:
        x,y=p['x_m'],p['y_m']
        g['nodes'].append({'name':p['name'],'mesh':mesh(p['prototype']),'translation':[x,y*math.sin(theta),-y*math.cos(theta)],'rotation':[math.sin(theta/2),0,0,math.cos(theta/2)]})
    while len(buf)%4:buf.append(0)
    g['buffers']=[{'byteLength':len(buf)}]
    j=json.dumps(g,separators=(',',':')).encode();j+=b' '*((-len(j))%4)
    blob=struct.pack('<4sII',b'glTF',2,12+8+len(j)+8+len(buf))+struct.pack('<I4s',len(j),b'JSON')+j+struct.pack('<I4s',len(buf),b'BIN\0')+buf
    out.write_bytes(blob)
    return {'bytes':len(blob),'meshes':len(g['meshes']),'nodes':len(g['nodes']),'sha256':hashlib.sha256(blob).hexdigest()}

def audit(a,b):
    def range_bytes(g,buf,view):
        d=g['bufferViews'][view];offset=d.get('byteOffset',0)
        assert offset%4==0 and offset+d['byteLength']<=len(buf)
        return buf[offset:offset+d['byteLength']]
    def decode(g,buf,i):
        a=g['accessors'][i];dt={5126:'<f4',5123:'<u2',5125:'<u4'}[a['componentType']]
        k={'SCALAR':1,'VEC2':2,'VEC3':3}[a['type']]
        v=np.frombuffer(range_bytes(g,buf,a['bufferView']),dtype=dt).reshape(a['count'],k)
        assert np.isfinite(v).all()
        np.testing.assert_array_equal(v.min(0),a['min']);np.testing.assert_array_equal(v.max(0),a['max'])
        return v
    ga,ba=read_glb(a);gb,bb=read_glb(b)
    assert ga['materials']==gb['materials'] and ga['textures']==gb['textures']
    assert len(ga['nodes'])==len(gb['nodes'])
    for da,db in zip(ga['images'],gb['images']):
        assert range_bytes(ga,ba,da['bufferView'])==range_bytes(gb,bb,db['bufferView'])
    triangles=0
    for na,nb in zip(ga['nodes'],gb['nodes']):
        assert {k:v for k,v in na.items() if k!='mesh'}=={k:v for k,v in nb.items() if k!='mesh'}
        pa=ga['meshes'][na['mesh']]['primitives'][0];pb=gb['meshes'][nb['mesh']]['primitives'][0]
        d={}
        for k,i in pa['attributes'].items():
            d[k]=decode(ga,ba,i);np.testing.assert_array_equal(d[k],decode(gb,bb,pb['attributes'][k]))
        ix=decode(ga,ba,pa['indices']).ravel();np.testing.assert_array_equal(ix,decode(gb,bb,pb['indices']).ravel())
        assert ix.max()<len(d['POSITION']) and len(ix)%3==0
        assert np.max(abs(np.linalg.norm(d['NORMAL'],axis=1)-1))<1e-5
        assert np.all((d['TEXCOORD_0']>=0)&(d['TEXCOORD_0']<=1))
        triangles+=len(ix)//3
    return {'exact_per_node_position_normal_uv_indices_transforms':True,'exact_texture_bytes':True,'evaluated_triangles':triangles}
if __name__=='__main__':
    src=Path(sys.argv[1]);dst=Path(sys.argv[2]);dst.mkdir(parents=True,exist_ok=True)
    a,b=dst/'Roof-PBR-Shared.glb',dst/'Roof-PBR-Duplicate.glb'
    result={'shared':pack(src,a,True),'duplicate':pack(src,b,False)}
    result.update(audit(a,b))
    result['size_reduction_pct']=100*(1-result['shared']['bytes']/result['duplicate']['bytes'])
    (dst/'pbr-metrics.json').write_text(json.dumps(result,indent=2));print(json.dumps(result,indent=2))
