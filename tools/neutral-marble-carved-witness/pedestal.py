"""Standalone neutral carved stone optical art. Blender4.3 CPU."""
import bpy,sys,math,pathlib,time,json,hashlib,argparse,numpy as np
from mathutils import Vector
P=pathlib.Path(__file__).resolve().parent
ap=argparse.ArgumentParser();ap.add_argument('arm',choices=['uv','solid','triplanar']);ap.add_argument('view',choices=['overview','macro','heldout']);ap.add_argument('--final',action='store_true');ap.add_argument('--analytic-normals',action='store_true');ap.add_argument('--normal-audit',action='store_true');ap.add_argument('--mesh-grid',type=pathlib.Path);ap.add_argument('--reference-report',type=pathlib.Path);ap.add_argument('--source',type=pathlib.Path,default=P/'source');ap.add_argument('--output',type=pathlib.Path,default=P);a=ap.parse_args(sys.argv[sys.argv.index('--')+1:]);S=a.source.resolve();O=a.output.resolve();O.mkdir(exist_ok=True,parents=True)
src=json.loads((P/'source-manifest.json').read_text());W,H=src['crop_physical_m']
for k,v in src['crop_sha256'].items():assert hashlib.sha256((S/k).read_bytes()).hexdigest()==v
bpy.ops.wm.read_factory_settings(use_empty=True)
# Continuous shape-preserving cubic meridian. All coordinates in meters.
kn=np.array([(0,.104),(.004,.110),(.010,.113),(.020,.113),(.024,.108),(.030,.097),(.036,.082),(.044,.072),(.052,.069),(.060,.073),(.069,.082),(.076,.084),(.083,.076),(.093,.066),(.105,.064),(.125,.065),(.185,.068),(.235,.066),(.247,.065),(.253,.069),(.259,.078),(.265,.081),(.272,.075),(.282,.078),(.293,.092),(.305,.106),(.315,.113),(.322,.111),(.327,.104),(.335,.114),(.343,.119),(.353,.119),(.360,.114),(.366,.106)],float)
z,r=kn.T;h=np.diff(z);d=np.diff(r)/h;m=np.zeros_like(z)
for j in range(1,len(z)-1):
 if d[j-1]*d[j]>0:
  a0=2*h[j]+h[j-1];b0=h[j]+2*h[j-1];m[j]=(a0+b0)/(a0/d[j-1]+b0/d[j])
def meridian(t):
 j=np.minimum(np.searchsorted(z,t,side='right')-1,len(z)-2);q=(t-z[j])/h[j]
 return (2*q**3-3*q*q+1)*r[j]+(-2*q**3+3*q*q)*r[j+1]+(q**3-2*q*q+q)*h[j]*m[j]+(q**3-q*q)*h[j]*m[j+1]
# Denser in short mouldings, ~1.5mm shaft step. 192 angular points support 12 flutes.
zz=np.concatenate([np.linspace(z[j],z[j+1],max(4,int(math.ceil(h[j]/.0014)))+1)[:-1] for j in range(len(h))]+[[z[-1]]]);nt=192
ang=np.arange(nt)*2*math.pi/nt
if a.mesh_grid:
 assert a.reference_report is not None,'adaptive grid requires frozen dense mapping reference'
 dd=np.load(a.mesh_grid,allow_pickle=False);zz=np.asarray(dd['z'],float);ang=np.asarray(dd['theta'],float);nt=len(ang)
 assert zz.ndim==ang.ndim==1 and 3<=len(zz)<=1024 and 24<=nt<=1024 and np.isfinite(zz).all() and np.isfinite(ang).all() and np.all(np.diff(zz)>0) and np.all(np.diff(ang)>0) and abs(zz[0]-z[0])<1e-10 and abs(zz[-1]-z[-1])<1e-10 and abs(ang[0])<1e-10 and ang[-1]<2*math.pi
R=meridian(zz)
def smoothstep(q):q=np.clip(q,0,1);return q*q*(3-2*q)
win=smoothstep((zz-.098)/.023)*smoothstep((.255-zz)/.024)
petal=smoothstep((zz-.275)/.018)*smoothstep((.328-zz)/.018)
mould=(.0090*win[:,None]+.0040*petal[:,None])*(.5+.5*np.cos(12*ang))**1.10
rad=R[:,None]-mould
verts=np.stack((rad*np.cos(ang),rad*np.sin(ang),np.broadcast_to(zz[:,None],rad.shape)),axis=-1).reshape(-1,3)
faces=[]
for j in range(len(zz)-1):
 for i in range(nt):
  q=j*nt+i;k=j*nt+(i+1)%nt;faces.append((q,k,k+nt,q+nt))
nb=len(verts);verts=np.vstack((verts,[0,0,z[0]],[0,0,z[-1]]))
for i in range(nt):faces.append((nb,(i+1)%nt,i));faces.append((nb+1,(len(zz)-1)*nt+i,(len(zz)-1)*nt+(i+1)%nt))
me=bpy.data.meshes.new('Closed carved decorative stone');me.from_pydata(verts.tolist(),[],faces);me.update();assert not me.validate();obj=bpy.data.objects.new('Carved marble pedestal',me);bpy.context.scene.collection.objects.link(obj)
for poly in me.polygons:poly.use_smooth=poly.index<(len(zz)-1)*nt
me.set_sharp_from_angle(angle=math.radians(40))
if a.analytic_normals:
 # Exact differential normal to the common parameterized surface. Separate caps.
 j=np.minimum(np.searchsorted(z,zz,side='right')-1,len(z)-2);t=(zz-z[j])/h[j]
 Rp=((6*t*t-6*t)*(r[j]-r[j+1])+(3*t*t-4*t+1)*h[j]*m[j]+(3*t*t-2*t)*h[j]*m[j+1])/h[j]
 def sp(u):
  u=np.clip(u,0.,1.);return 6*u*(1-u)
 def band_deriv(start,rise,end,fall):
  u=(zz-start)/rise;v=(end-zz)/fall
  return sp(u)/rise*smoothstep(v)-smoothstep(u)*sp(v)/fall
 A=.0090*win+.0040*petal
 Ap=.0090*band_deriv(.098,.023,.255,.024)+.0040*band_deriv(.275,.018,.328,.018)
 phase=.5+.5*np.cos(12*ang);F=phase**1.10;Fp=-.5*12*1.10*np.sin(12*ang)*phase**.10
 rz=Rp[:,None]-Ap[:,None]*F[None,:];rt=-A[:,None]*Fp[None,:]
 Nx=rad*np.cos(ang)+rt*np.sin(ang);Ny=rad*np.sin(ang)-rt*np.cos(ang);Nz=-rad*rz
 nn=np.stack((Nx,Ny,Nz),axis=-1).reshape(-1,3);nn/=np.linalg.norm(nn,axis=1,keepdims=True)
 nn=np.vstack((nn,[0,0,-1],[0,0,1]))
 loop_normals=np.empty((len(me.loops),3),float)
 for face in me.polygons:
  if face.index<(len(zz)-1)*nt:
   loop_normals[face.loop_start:face.loop_start+face.loop_total]=nn[np.array(face.vertices)]
  else:
   loop_normals[face.loop_start:face.loop_start+face.loop_total]=[0,0,-1 if nb in face.vertices else 1]
 me.normals_split_custom_set(loop_normals.tolist())
if a.normal_audit:
 assert a.analytic_normals
 bpy.context.view_layer.update()
 actual_normals=np.array([x.vector[:] for x in me.corner_normals],float)
 assert actual_normals.shape==loop_normals.shape
 actual_normals/=np.linalg.norm(actual_normals,axis=1,keepdims=True)
 expected=loop_normals/np.linalg.norm(loop_normals,axis=1,keepdims=True)
 angle=np.degrees(np.arctan2(np.linalg.norm(np.cross(actual_normals,expected),axis=1),np.sum(actual_normals*expected,axis=1)))
 result=dict(loops=len(angle),vertices=len(me.vertices),max_angle_deg=float(angle.max()),p99_angle_deg=float(np.quantile(angle,.99)),median_angle_deg=float(np.median(angle)),actual_normal_sha256=hashlib.sha256(actual_normals.astype(np.float32).tobytes()).hexdigest())
 (O/(('adaptive' if a.mesh_grid else 'dense')+'-normal-audit.json')).write_text(json.dumps(result,indent=2));print(result,flush=True);sys.exit(0)
me.calc_loop_triangles();tr=np.array([t.vertices[:] for t in me.loop_triangles],np.int32);actual=np.array([v.co[:] for v in me.vertices],np.float32)
from collections import Counter
edges=Counter((min(i,j),max(i,j)) for f in me.polygons for i,j in f.edge_keys);assert set(edges.values())=={2};tv=actual[tr].astype(float);vol=float(np.einsum('ij,ij->i',tv[:,0],np.cross(tv[:,1],tv[:,2])).sum()/6);assert vol>0
geo=hashlib.sha256(actual.tobytes()+tr.tobytes()).hexdigest()
# Conventional cylindrical UV with physical u length at nominal shaft radius.
# Explicit seam split on last side face; same actual cropped source tile repeated.
uv=me.uv_layers.new(name='Conventional cylindrical')
for p in me.polygons:
 if p.index<(len(zz)-1)*nt:
  j,i=divmod(p.index,nt);u0=ang[i]*.082/W;u1=(ang[i+1] if i+1<nt else 2*math.pi)*.082/W;vals=[(u0,(zz[j]-.015)/H),(u1,(zz[j]-.015)/H),(u1,(zz[j+1]-.015)/H),(u0,(zz[j+1]-.015)/H)]
 else:vals=[(actual[k,0]/W+.5,actual[k,1]/H+.5) for k in p.vertices]
 for i,q in enumerate(vals):uv.data[p.loop_start+i].uv=q
# A continuous oblique lifted photographic slice, gently sheared across depth.
# Globally defined world field; no actual volume scan or recovered veins.
U=np.array([.8660254037844386,.5,0]);V=np.array([-.19,.3290896534,math.sqrt(1-.38**2)]);V/=np.linalg.norm(V);D=np.cross(U,V);D/=np.linalg.norm(D)
def coords(X):
 d=X@D;u=X@U+.005*np.sin(2*math.pi*d/.19)+.06*d;v=X@V-.04*d
 return np.stack((u,v),axis=-1)
q=coords(actual.astype(float));center=(q.max(0)+q.min(0))/2
if a.reference_report:
 ref=json.loads(a.reference_report.read_text());assert ref['source_crop_sha']==src['crop_sha256'];center=np.asarray(ref['solid_center_m'],float);assert center.shape==(2,) and np.isfinite(center).all()
bounds=(q-center)/np.array([W,H])+.5;assert bounds.min()>=0 and bounds.max()<=1,bounds.min(axis=0)
# Common material surface model, only mapping changes.
mat=bpy.data.materials.new('Illustrative polished beige marble');mat.use_nodes=True;ntree=mat.node_tree;n=ntree.nodes;l=ntree.links;n.clear();bs=n.new('ShaderNodeBsdfPrincipled');out=n.new('ShaderNodeOutputMaterial');l.new(bs.outputs[0],out.inputs['Surface']);obj.data.materials.append(mat)
bs.inputs['Metallic'].default_value=0;bs.inputs['IOR'].default_value=1.5
bs.inputs['Subsurface Weight'].default_value=.055;bs.inputs['Subsurface Radius'].default_value=(1,.65,.47);bs.inputs['Subsurface Scale'].default_value=.003
p=n.new('ShaderNodeNewGeometry').outputs['Position'];normal=n.new('ShaderNodeNewGeometry').outputs['Normal']
def dot(vec,v):
 q=n.new('ShaderNodeVectorMath');q.operation='DOT_PRODUCT';q.inputs[1].default_value=v;l.new(vec,q.inputs[0]);return q.outputs['Value']
def mathnode(op,a,b=None):
 q=n.new('ShaderNodeMath');q.operation=op
 for j,t in enumerate([a,b]):
  if t is None:continue
  if isinstance(t,(float,int,np.floating)):q.inputs[j].default_value=float(t)
  else:l.new(t,q.inputs[j])
 return q.outputs[0]
def comb(u,v):
 q=n.new('ShaderNodeCombineXYZ');l.new(u,q.inputs['X']);l.new(v,q.inputs['Y']);return q.outputs[0]
def scale_coord(u,v,cu,cv):
 return comb(mathnode('ADD',mathnode('DIVIDE',mathnode('SUBTRACT',u,cu),W),.5),mathnode('ADD',mathnode('DIVIDE',mathnode('SUBTRACT',v,cv),H),.5))
C=bpy.data.images.load(str(S/'stone-color.png'));G=bpy.data.images.load(str(S/'stone-roughness.png'));G.colorspace_settings.name='Non-Color'
def im(image,p,extension='EXTEND'):
 q=n.new('ShaderNodeTexImage');q.image=image;q.extension=extension;q.interpolation='Linear';l.new(p,q.inputs['Vector']);return q.outputs['Color']
if a.arm=='uv':
 q=n.new('ShaderNodeTexCoord').outputs['UV'];color=im(C,q,'REPEAT');rough=im(G,q,'REPEAT')
elif a.arm=='solid':
 d=dot(p,D);u=mathnode('ADD',dot(p,U),mathnode('ADD',mathnode('MULTIPLY',mathnode('SINE',mathnode('MULTIPLY',d,2*math.pi/.19)),.005),mathnode('MULTIPLY',d,.06)));v=mathnode('SUBTRACT',dot(p,V),mathnode('MULTIPLY',d,.04));q=scale_coord(u,v,center[0],center[1]);color=im(C,q);rough=im(G,q)
else:
 # Optional normal-weighted triplanar comparison. World scale preserved,
 # no UV seam; potential ghosting from independent projections.
 vectors=[scale_coord(dot(p,np.array([0,1,0])),dot(p,np.array([0,0,1])),0,z[-1]/2),scale_coord(dot(p,np.array([1,0,0])),dot(p,np.array([0,0,1])),0,z[-1]/2),scale_coord(dot(p,np.array([1,0,0])),dot(p,np.array([0,1,0])),0,0)]
 sn=n.new('ShaderNodeSeparateXYZ');l.new(normal,sn.inputs[0]);weights=[mathnode('POWER',mathnode('ABSOLUTE',sn.outputs[k]),4.) for k in ('X','Y','Z')];total=mathnode('ADD',mathnode('ADD',weights[0],weights[1]),weights[2]);weights=[mathnode('DIVIDE',w,total) for w in weights]
 def blend(img):
  vv=[]
  for q,w in zip(vectors,weights):
   c=im(img,q);v=n.new('ShaderNodeVectorMath');v.operation='SCALE';l.new(c,v.inputs[0]);l.new(w,v.inputs['Scale']);vv.append(v.outputs[0])
  cur=vv[0]
  for x in vv[1:]:
   q=n.new('ShaderNodeVectorMath');q.operation='ADD';l.new(cur,q.inputs[0]);l.new(x,q.inputs[1]);cur=q.outputs[0]
  return cur
 color=blend(C);rough=blend(G)
l.new(color,bs.inputs['Base Color']);ramp=n.new('ShaderNodeMapRange');ramp.inputs['From Min'].default_value=0;ramp.inputs['From Max'].default_value=1;ramp.inputs['To Min'].default_value=.20;ramp.inputs['To Max'].default_value=.34;l.new(rough,ramp.inputs['Value']);l.new(ramp.outputs[0],bs.inputs['Roughness'])
# Same neutral art-studio composition and reflection cues.
bpy.ops.mesh.primitive_plane_add(size=12,location=(0,0,-.0002));floor=bpy.context.object;fm=bpy.data.materials.new('Neutral slate studio');fm.use_nodes=True;fbs=fm.node_tree.nodes['Principled BSDF'];fbs.inputs['Base Color'].default_value=(.055,.063,.070,1);fbs.inputs['Roughness'].default_value=.72;floor.data.materials.append(fm)
def area(name,loc,aim,size,sy,pow,color):
 d=bpy.data.lights.new(name,'AREA');d.shape='RECTANGLE';d.size=size;d.size_y=sy;d.energy=pow;d.color=color;o=bpy.data.objects.new(name,d);bpy.context.scene.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(aim)-o.location).to_track_quat('-Z','Y').to_euler()
area('Large window key',(-.45,-.55,.67),(0,0,.2),.30,.50,23,(1,.97,.93));area('Narrow raking strip',(.40,-.18,.42),(0,0,.22),.065,.44,12,(.92,.96,1));area('Rear soft rim',(.12,.48,.55),(0,0,.20),.22,.44,15,(1,.94,.88))
s=bpy.context.scene;s.world=bpy.data.worlds.new('Neutral studio');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Color'].default_value=(.35,.39,.45,1);s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=.11
c=bpy.data.cameras.new('Product camera');cam=bpy.data.objects.new('Product camera',c);s.collection.objects.link(cam);s.camera=cam;c.type='ORTHO'
if a.view=='overview':loc=(.55,-.78,.43);aim=(0,0,.176);ortho=.51
elif a.view=='heldout':loc=(-.62,.72,.52);aim=(0,0,.18);ortho=.51
else:loc=(.42,-.65,.40);aim=(.014,-.045,.285);ortho=.19
cam.location=loc;cam.rotation_euler=(Vector(aim)-cam.location).to_track_quat('-Z','Y').to_euler();c.ortho_scale=ortho
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=96 if a.final else 24;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=True;s.cycles.adaptive_threshold=.025;s.cycles.seed=71;s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=800 if a.final else 540;s.render.resolution_y=1000 if a.final else 675;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.view_settings.view_transform='AgX';s.view_settings.exposure=-.65
tag=('analytic-' if a.analytic_normals else '')+('adaptive-' if a.mesh_grid else '')+f'{a.arm}-{a.view}-'+('final' if a.final else 'pilot');s.render.filepath=str(O/(tag+'.png'));t=time.perf_counter();bpy.ops.render.render(write_still=True);sec=time.perf_counter()-t
report=dict(arm=a.arm,view=a.view,analytic_normals=bool(a.analytic_normals),source_crop_sha=src['crop_sha256'],geometry_sha256=geo,vertices=len(actual),triangles=len(tr),closed_edge_incidence2=True,signed_volume_m3=vol,bbox_m=[actual.min(0).tolist(),actual.max(0).tolist()],crop_dimensions_m=[W,H],solid_uv_min=bounds.min(0).tolist(),solid_uv_max=bounds.max(0).tolist(),solid_basis=[U.tolist(),V.tolist(),D.tolist()],solid_center_m=center.tolist(),render_seconds=sec,ortho_width_m=ortho,sample_count=s.cycles.samples,scope='Original standalone carved pedestal, same geometry/light/optical settings, actual cropped CC0 beige stone photo, illustrative mapped material not a 3D scan or measured polished BRDF.')
(O/(tag+'.json')).write_text(json.dumps(report,indent=2));print('RENDER',tag,sec,flush=True)
if a.arm=='solid' and a.view=='overview':np.savez_compressed(O/('adaptive-geometry.npz' if a.mesh_grid else 'geometry.npz'),vertices=actual,faces=tr,solid_uv=bounds)
