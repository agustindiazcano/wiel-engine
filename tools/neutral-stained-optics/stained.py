"""Original tabletop leaded-glass art exhibit; static neutral decorative object.
RGB dielectric/absorption approximation, not spectral historical reconstruction."""
import bpy, math, numpy as np, pathlib, json, sys, time,hashlib
from mathutils import Vector
from mathutils.geometry import tessellate_polygon
from collections import Counter
P=pathlib.Path(__file__).resolve().parent;O=P/'renders';O.mkdir(exist_ok=True)
args=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
arm=next((a for a in ('opaque','naive','volume','off') if a in args),'volume')
pilot='pilot' in args
bpy.ops.wm.read_factory_settings(use_empty=True)
rng=np.random.default_rng(31429)
R=.158;Z=.185;IOR=1.52;d0=.003
palette={
 'amber':(.76,.31,.035),'teal':(.035,.35,.51),'cobalt':(.026,.069,.54),
 'ruby':(.58,.022,.040),'pale':(.78,.65,.41),'olive':(.24,.45,.055),
 'aqua':(.105,.52,.49),'coral':(.68,.14,.05)
}
def glass_material(name,T,rough):
 mat=bpy.data.materials.new(name);mat.use_nodes=True;nd=mat.node_tree.nodes;nd.clear();lk=mat.node_tree.links;out=nd.new('ShaderNodeOutputMaterial')
 if arm=='opaque':
  bs=nd.new('ShaderNodeBsdfPrincipled');bs.inputs['Base Color'].default_value=(*T,1);bs.inputs['Roughness'].default_value=.36;bs.inputs['IOR'].default_value=IOR;lk.new(bs.outputs['BSDF'],out.inputs['Surface'])
 else:
  bs=nd.new('ShaderNodeBsdfGlass');bs.inputs['IOR'].default_value=IOR;bs.inputs['Roughness'].default_value=rough
  bs.inputs['Color'].default_value=(*T,1) if arm=='naive' else (1,1,1,1)
  lk.new(bs.outputs['BSDF'],out.inputs['Surface'])
  if arm!='naive':
   sig=-np.log(np.asarray(T))/d0;den=float(sig.max());vol=nd.new('ShaderNodeVolumeAbsorption');vol.inputs['Density'].default_value=den;vol.inputs['Color'].default_value=(*map(float,1-sig/den),1)
   # Illustrative spatial dye concentration, not emission or image overlay.
   # Positive bounded extinction multiplier, elongated strokes in glass plane.
   geo=nd.new('ShaderNodeNewGeometry');vv=nd.new('ShaderNodeVectorMath');vv.operation='MULTIPLY';vv.inputs[1].default_value=(1.65,.12,.50);lk.new(geo.outputs['Position'],vv.inputs[0])
   noise=nd.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=92;noise.inputs['Detail'].default_value=2.3;noise.inputs['Roughness'].default_value=.62;lk.new(vv.outputs[0],noise.inputs['Vector'])
   scale=nd.new('ShaderNodeMath');scale.operation='MULTIPLY';scale.inputs[1].default_value=1.12*den;lk.new(noise.outputs['Fac'],scale.inputs[0])
   offset=nd.new('ShaderNodeMath');offset.operation='ADD';offset.inputs[1].default_value=.44*den;lk.new(scale.outputs[0],offset.inputs[0]);lk.new(offset.outputs[0],vol.inputs['Density'])
   lk.new(vol.outputs[0],out.inputs['Volume'])
 return mat
def mat_pbr(name,color,metal,rough):
 m=bpy.data.materials.new(name);m.use_nodes=True;s=m.node_tree.nodes['Principled BSDF'];s.inputs['Base Color'].default_value=(*color,1);s.inputs['Metallic'].default_value=metal;s.inputs['Roughness'].default_value=rough;return m
lead=mat_pbr('Aged dark lead came',(.025,.029,.030),.66,.58);nd=lead.node_tree.nodes;lk=lead.node_tree.links;bs=nd['Principled BSDF'];tex=nd.new('ShaderNodeTexCoord');noise=nd.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=620;noise.inputs['Detail'].default_value=2;lk.new(tex.outputs['Object'],noise.inputs['Vector']);bump=nd.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.16;bump.inputs['Distance'].default_value=.00010;lk.new(noise.outputs['Fac'],bump.inputs['Height']);lk.new(bump.outputs['Normal'],bs.inputs['Normal'])
rim=mat_pbr('Dark patinated brass housing',(.042,.029,.015),.78,.40)
wood=mat_pbr('Blackened oak display base',(.035,.022,.014),0,.54)
def rad(k,a):
 if k==0:return 0.
 if k==1:return .034+.0014*math.sin(10*a+.3)
 if k==2:return .080+.006*math.sin(10*a+.3)
 if k==3:return .119+.009*math.sin(10*a+.3)
 if k==4:return .145+.0018*math.sin(5*a+.6)
 if k==5:return .158
 raise ValueError(k)
twist=[0.,-.21,-.075,.14,.23,.23]
def xy(k,t,a):
 r=(1-t)*rad(k,a)+t*rad(k+1,a);ang=a+(1-t)*twist[k]+t*twist[k+1]
 return r*math.cos(ang),Z+r*math.sin(ang)
glass_objects=[];metrics=[]
def make_closed(name,v,faces,smooth,mat,check=True):
 # Ensure positive oriented volume by closed triangulation signed volume.
 a=np.asarray(v,np.float64)
 def tr(q):return [(q[0],q[j],q[j+1]) for j in range(1,len(q)-1)]
 ff=np.asarray([t for q in faces for t in tr(q)],np.int32)
 vol=float(np.sum(np.einsum('ij,ij->i',a[ff[:,0]],np.cross(a[ff[:,1]],a[ff[:,2]])))/6)
 if vol<0:faces=[tuple(reversed(q)) for q in faces];ff=ff[:,::-1];vol=-vol
 if check:
  edge=Counter(tuple(sorted((int(i),int(j)))) for t in ff for i,j in zip(t,np.roll(t,-1)))
  assert all(n==2 for n in edge.values()) and vol>0,name
  area=np.linalg.norm(np.cross(a[ff[:,1]]-a[ff[:,0]],a[ff[:,2]]-a[ff[:,0]]),axis=1)
  assert area.min()>1e-12,name
 m=bpy.data.meshes.new(name);m.from_pydata(v,[],faces);m.update();o=bpy.data.objects.new(name,m);bpy.context.collection.objects.link(o);m.materials.append(mat)
 for p,b in zip(m.polygons,smooth):p.use_smooth=b
 m.calc_loop_triangles()
 return o,vol,len(m.loop_triangles)
def closed_shell(nv,front):
 # Build back with opposite winding; bridge directed front boundary loops.
 f=list(front)+[tuple(i+nv for i in reversed(q)) for q in front];sm=[True]*len(f)
 cnt=Counter();orient={}
 for q in front:
  for a,b in zip(q,np.roll(q,-1)):
   key=tuple(sorted((int(a),int(b))));cnt[key]+=1;orient[key]=(int(a),int(b))
 for k,c in cnt.items():
  if c==1:
   a,b=orient[k];f.append((b,a,a+nv,b+nv));sm.append(False)
 return f,sm
def piece(name,coords,faces,color):
 phase=rng.uniform(0,2*math.pi,4);T=np.asarray(palette[color])*rng.uniform(.91,1.07,3);T=np.clip(T,.018,.95);rough=float(rng.uniform(.020,.052))
 # Smooth shallow hand-made sheet waviness, same fixed geometry in every arm.
 thickness=[];front=[];back=[]
 for x,z in coords:
  d=d0+.00032*math.sin(2*math.pi*x/.039+phase[0])*math.cos(2*math.pi*z/.063+phase[1])
  # Hand-rolled waviness, geometric and physically affects refraction, not an overlay.
  mid=.00046*math.sin(2*math.pi*x/.025+phase[2])*math.sin(2*math.pi*z/.041+phase[3])
  mid+=.00013*math.sin(2*math.pi*(x+.31*z)/.012+phase[1])
  thickness.append(d);front.append((x,mid-d/2,z));back.append((x,mid+d/2,z))
 ff,sm=closed_shell(len(coords),faces)
 o,vol,tri=make_closed(name,front+back,ff,sm,glass_material(name,T.tolist(),rough))
 glass_objects.append(o);metrics.append({'name':name,'color':color,'internal_T_RGB':T.tolist(),'sigma_per_m':(-np.log(T)/d0).tolist(),'roughness':rough,'thickness_range_m':[min(thickness),max(thickness)],'volume_ml':vol*1e6,'triangles':tri,'closed':True})
# Central golden cabochon disk with genuine shallow waviness; no emission.
N=96;nr=9;coords=[(0,Z)]
for j in range(1,nr+1):
 t=j/nr
 for i in range(N):
  a=2*math.pi*i/N;r=t*(rad(1,a)-.0014);ang=a+twist[1]
  coords.append((r*math.cos(ang),Z+r*math.sin(ang)))
ff=[(0,1+i,1+(i+1)%N) for i in range(N)]
for j in range(nr-1):
 for i in range(N):
  a=1+j*N+i;b=1+j*N+(i+1)%N;ff.append((a,a+N,b+N,b))
piece('Central amber glass',coords,ff,'amber')
# Petal rings subtly twisted, with lead cames covering 1.35mm inset each side.
bands=[
 (1,10,['amber','coral','pale','amber','ruby','amber','coral','pale','amber','ruby']),
 (2,10,['teal','aqua','olive','teal','cobalt','teal','aqua','olive','teal','cobalt']),
 (3,20,['cobalt','teal','aqua','teal','cobalt','amber','cobalt','teal','aqua','teal','cobalt','amber','cobalt','teal','aqua','teal','cobalt','amber','cobalt','teal']),
 (4,20,['cobalt','cobalt','amber','cobalt','teal','cobalt','cobalt','amber','cobalt','teal','cobalt','cobalt','amber','cobalt','teal','cobalt','cobalt','amber','cobalt','teal'])
]
for k,count,colors in bands:
 for j in range(count):
  a0=2*math.pi*j/count;a1=2*math.pi*(j+1)/count;na=18 if count==10 else 10;nt=10 if k<3 else 5
  coords=[]
  for l in range(nt+1):
   t=l/nt
   for i in range(na+1):
    u=i/na;a=a0+(a1-a0)*u
    r0,r1=rad(k,a),rad(k+1,a);tt=(.00135+t*(r1-r0-.00270))/(r1-r0)
    r=(1-tt)*r0+tt*r1;da=.00135/max(r,.014)
    a=a0+da+(a1-a0-2*da)*u;coords.append(xy(k,tt,a))
  ff=[];w=na+1
  for l in range(nt):
   for i in range(na):
    a=l*w+i;ff.append((a,a+w,a+w+1,a+1))
  piece(f'Glass ring{k} cell{j:02d}',coords,ff,colors[j])
# Lead came centerline swept elliptical cross section, dark rounded surface.
def tube(name,pts,w=.00305,dep=.00315,closed=False,mat=lead):
 N=len(pts);web=.00085;fl=.00105;be=.00018
 # Rounded/chamfered H came cross section. Wide opaque front/back flanges,
 # narrower central web; glass edges sit under the flange.
 profile=[(-w,-dep),(w,-dep),(w,-dep+fl),(web,-dep+fl),
 (web,dep-fl),(w,dep-fl),(w,dep),(-w,dep),(-w,dep-fl),
 (-web,dep-fl),(-web,-dep+fl),(-w,-dep+fl)]
 sides=len(profile);v=[];f=[]
 for i,(x,z) in enumerate(pts):
  a=np.array(pts[(i-1)%N] if closed or i>0 else pts[0]);b=np.array(pts[(i+1)%N] if closed or i<N-1 else pts[-1]);t=b-a;t/=np.linalg.norm(t);n=np.array([-t[1],t[0]])
  for side,yy in profile:
   v.append((x+n[0]*side,yy,z+n[1]*side))
 for i in range(N if closed else N-1):
  for j in range(sides):
   a=i*sides+j;b=i*sides+(j+1)%sides;ii=(i+1)%N;f.append((a,b,ii*sides+(j+1)%sides,ii*sides+j))
 sm=[True]*len(f)
 if not closed:
  # Exact triangulation of three connected rectangular H-profile regions.
  cap=[(0,1,2),(0,2,3),(0,3,10),(0,10,11),(3,4,9),(3,9,10),
       (6,7,8),(6,8,9),(6,9,4),(6,4,5)]
  f.extend([tuple(reversed(q)) for q in cap]);sm.extend([False]*len(cap))
  f.extend([tuple((N-1)*sides+i for i in q) for q in cap]);sm.extend([False]*len(cap))
 return make_closed(name,v,f,sm,mat)[0]
for k in range(1,6):
 pts=[(rad(k,a)*math.cos(a+twist[k]),Z+rad(k,a)*math.sin(a+twist[k])) for a in np.linspace(0,2*math.pi,240,endpoint=False)]
 tube('Lead ring '+str(k),pts,closed=True)
solder_seen=set()
for k,count,colors in bands:
 for j in range(count):
  a=2*math.pi*j/count;pts=[xy(k,t,a) for t in np.linspace(0,1,36)]
  tube(f'Lead radial {k}-{j}',pts)
  for x,z in (pts[0],pts[-1]):
   key=(round(x,7),round(z,7))
   if key in solder_seen:continue
   solder_seen.add(key)
   # Actual opaque solder pad at came intersections: flattened small rounded
   # bead spanning flange depth, no emissive or painted junction.
   bpy.ops.mesh.primitive_uv_sphere_add(segments=12,ring_count=8,radius=1,location=(x,0,z))
   pad=bpy.context.object;pad.name=f'Solder junction {k}-{j}';pad.scale=(.0031,.00320,.0031);bpy.ops.object.transform_apply(location=False,rotation=False,scale=True);pad.data.materials.append(lead)
   for poly in pad.data.polygons:poly.use_smooth=True
# Cast outer circular housing (neutral decorative light box, not architecture).
def ring_mesh(name,r0,r1,y0,y1,mat):
 N=192;v=[(r*math.cos(a),y,Z+r*math.sin(a)) for y,r in [(y0,r0),(y0,r1),(y1,r0),(y1,r1)] for a in np.linspace(0,2*math.pi,N,endpoint=False)]
 f=[]
 for i in range(N):
  j=(i+1)%N;f.extend([(i,j,N+j,N+i),(2*N+i,3*N+i,3*N+j,2*N+j),(i,2*N+i,2*N+j,j),(N+i,N+j,3*N+j,3*N+i)])
 return make_closed(name,v,f,[True]*len(f),mat)[0]
ring_mesh('Patinated brass ring front',.1565,.166,-.0055,.0045,rim)
ring_mesh('Dark case side',.158,.166,.0045,.035,rim)
# Diffuser actually emits light behind glass; when off, emission=0.
# The glass material itself has no emission in any arm.
diff=bpy.data.materials.new('Neutral backlight diffuser');diff.use_nodes=True;nd=diff.node_tree.nodes;nd.clear();lk=diff.node_tree.links;out=nd.new('ShaderNodeOutputMaterial');bs=nd.new('ShaderNodeBsdfPrincipled');bs.inputs['Base Color'].default_value=(.76,.76,.73,1);bs.inputs['Roughness'].default_value=.84
bs.inputs['Emission Color'].default_value=(.97,.98,1,1)
if arm=='off':bs.inputs['Emission Strength'].default_value=0.
else:
 # Actual rear frosted diffuser with broad off-axis lamp brightness and subtle
 # shallow ribbing (illustrative optical texture located behind the glass).
 geo=nd.new('ShaderNodeNewGeometry');sep=nd.new('ShaderNodeSeparateXYZ');lk.new(geo.outputs['Position'],sep.inputs['Vector'])
 def mth(op,a,b):
  q=nd.new('ShaderNodeMath');q.operation=op
  for k,s in [(a,q.inputs[0]),(b,q.inputs[1])]:
   if isinstance(k,(float,int)):s.default_value=k
   else:lk.new(k,s)
  return q.outputs[0]
 x=mth('ADD',sep.outputs['X'],.045);z=mth('SUBTRACT',sep.outputs['Z'],.22)
 rr=mth('ADD',mth('MULTIPLY',x,x),mth('MULTIPLY',z,z))
 falloff=mth('POWER',math.e,mth('MULTIPLY',rr,-28.))
 wave=nd.new('ShaderNodeTexWave');wave.wave_type='BANDS';wave.bands_direction='X';wave.inputs['Scale'].default_value=6;wave.inputs['Distortion'].default_value=.65;lk.new(geo.outputs['Position'],wave.inputs['Vector'])
 # The pattern is actual emitter radiance, neutral and behind the panes.
 val=mth('ADD',.48,mth('ADD',mth('MULTIPLY',falloff,.44),mth('MULTIPLY',wave.outputs['Fac'],.36)))
 lk.new(val,bs.inputs['Emission Strength'])
lk.new(bs.outputs['BSDF'],out.inputs['Surface'])
# Actual rear diffuser disc, facing front. Frame masks all edges.
def disc(name,r,y,mat):
 N=192;v=[(0,y,Z)]+[(r*math.cos(a),y,Z+r*math.sin(a)) for a in np.linspace(0,2*math.pi,N,endpoint=False)]
 f=[(0,1+i,1+(i+1)%N) for i in range(N)]
 m=bpy.data.meshes.new(name);m.from_pydata(v,[],f);m.update();o=bpy.data.objects.new(name,m);bpy.context.collection.objects.link(o);m.materials.append(mat);return o
disc('Actual rear diffuser - no emission in glass',.164,.012,diff)
disc('Opaque rear case',.165,.036,rim)
def block(name,loc,dims,mat,bevel=.001):
 bpy.ops.mesh.primitive_cube_add(size=1,location=loc);o=bpy.context.object;o.name=name;o.scale=dims;bpy.ops.object.transform_apply(location=False,rotation=False,scale=True);o.data.materials.append(mat);md=o.modifiers.new('Soft manufactured edges','BEVEL');md.width=bevel;md.segments=3;md.affect='EDGES';o.modifiers.new('Weighted normal','WEIGHTED_NORMAL');return o
block('Wood display plinth',(0,.018,.0085),(.255,.105,.017),wood,.004)
block('Brass inset pedestal',(0,.017,.018),(.190,.065,.008),rim,.002)
# Small side brackets and rear support, no external wires or construction claim.
block('Rear support',(0,.043,.050),(.018,.012,.080),rim,.002)
bpy.ops.mesh.primitive_plane_add(size=40,location=(0,0,-.0001));floor=bpy.context.object;floor.data.materials.append(mat_pbr('Neutral warm studio',(.095,.084,.073),0,.72))
# Finite front illumination and warm rim, no fake bright markings.
def area(name,loc,target,sx,sy,power,color):
 d=bpy.data.lights.new(name,'AREA');d.shape='RECTANGLE';d.size=sx;d.size_y=sy;d.energy=power;d.color=color;o=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
area('Soft front key',(-.38,-.42,.46),(0,0,.18),.22,.48,5.2,(1,.93,.84))
area('Narrow cool edge',(.45,-.18,.35),(0,0,.18),.055,.40,3.3,(.83,.92,1))
area('Rear rim',(-.12,.40,.49),(0,0,.20),.23,.30,3.8,(1,.94,.85))
s=bpy.context.scene;s.world=bpy.data.worlds.new('Neutral studio world');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Color'].default_value=(.33,.37,.45,1);s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=.09
camd=bpy.data.cameras.new('Camera');cam=bpy.data.objects.new('Camera',camd);bpy.context.collection.objects.link(cam);s.camera=cam;camd.type='ORTHO'
def camera(view):
 if view=='overview':pos=(.25,-.64,.40);aim=(0,.005,.177);camd.ortho_scale=.46
 elif view=='macro':pos=(-.20,-.57,.32);aim=(.010,.002,.218);camd.ortho_scale=.235
 elif view=='front':pos=(0,-.66,.185);aim=(0,0,.185);camd.ortho_scale=.40
 else:raise ValueError(view)
 cam.location=pos;cam.rotation_euler=(Vector(aim)-cam.location).to_track_quat('-Z','Y').to_euler()
# Exact deterministic full mesh scene fingerprint, excluding shaders/light choices.
bpy.context.view_layer.update()
scene_hash=hashlib.sha256();scene_entries=[]
for ob in sorted((o for o in bpy.context.scene.objects if o.type=='MESH'),key=lambda x:x.name):
 me=ob.data;me.calc_loop_triangles();hh=hashlib.sha256()
 # Compare source polygons independent of BMesh primitive vertex/order; exact
 # material and transform same for pads; nanometer quantization stated explicitly.
 world=np.array([tuple(ob.matrix_world@v.co) for v in me.vertices],dtype=np.float64)
 q=np.round(world/1e-8).astype(np.int64)
 verts=np.unique(q,axis=0);hh.update(verts.astype('<i8').tobytes())
 polygons=[]
 for poly in me.polygons:
  rows=[tuple(q[i]) for i in poly.vertices];forms=[tuple(rows[k:]+rows[:k]) for k in range(len(rows))]
  polygons.append(min(forms))
 for face in sorted(polygons):hh.update(np.array(face,dtype='<i8').tobytes()+b'\0')
 digest=hh.hexdigest();scene_hash.update(ob.name.encode()+b'\0'+digest.encode())
 scene_entries.append([ob.name,len(me.vertices),len(me.loop_triangles),digest])
scene_geometry_sha256=scene_hash.hexdigest()
(P/f'{arm}-scene-geometry.json').write_text(json.dumps(scene_entries,indent=2))
if 'seamtest' in args:
 black=bpy.data.materials.new('Diagnostic opaque black');black.use_nodes=True;dn=black.node_tree.nodes;dn.clear();b=dn.new('ShaderNodeBsdfDiffuse');b.inputs['Color'].default_value=(0,0,0,1);outb=dn.new('ShaderNodeOutputMaterial');black.node_tree.links.new(b.outputs[0],outb.inputs['Surface'])
 for ob in list(bpy.context.scene.objects):
  if ob.type=='MESH' and not ob.name.startswith('Actual rear diffuser'):
   ob.data.materials.clear();ob.data.materials.append(black)
  elif ob.type=='LIGHT':ob.data.energy=0
 s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=0
 if 'opencontrol' in args:glass_objects[0].hide_render=True
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=16 if 'seamtest' in args else 32 if pilot else 80;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=True;s.cycles.adaptive_threshold=.025;s.cycles.seed=62 if 'seed62' in args else 61;s.cycles.max_bounces=16;s.cycles.transmission_bounces=12;s.cycles.volume_bounces=0;s.cycles.volume_step_rate=.1 if 'step01' in args else 1.0;s.cycles.blur_glossy=0;s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=420 if 'linear' in args else 720 if pilot else 900;s.render.resolution_y=s.render.resolution_x;s.render.resolution_percentage=100;s.render.image_settings.file_format='OPEN_EXR' if 'linear' in args else 'PNG';s.render.image_settings.color_depth='32' if 'linear' in args else '8';s.view_settings.view_transform='AgX';s.view_settings.exposure=-.42
report={'arm':arm,'scene_geometry_sha256':scene_geometry_sha256,'unique_solder_junctions':len(solder_seen),'panel_diameter_m':.316,'piece_count':len(metrics),'total_glass_triangles':sum(j['triangles'] for j in metrics),'glass_thickness_minmax_m':[min(j['thickness_range_m'][0] for j in metrics),max(j['thickness_range_m'][1] for j in metrics)],'lead_nominal_width_m':.0061,'lead_nominal_depth_m':.0063,'glass_ior':IOR,'rear_diffuser_emission_strength_range':[0,0] if arm=='off' else [.48,1.28],'volume_density_multiplier_range':[.44,1.56] if arm in ('volume','off') else None,'pieces':metrics,'scope':'Original static decorative art, non-emissive closed RGB absorbing glass, illustrative coefficients; no spectral reconstruction or physical engineering assembly claim.'}
(P/f'{arm}-geometry-optics.json').write_text(json.dumps(report,indent=2))
# Persist original glass actual geometry identity across arms.
data={}
for j,o in enumerate(glass_objects):
 m=o.data;m.calc_loop_triangles();data[f'p{j:02d}_v']=np.array([v.co[:] for v in m.vertices],np.float32);data[f'p{j:02d}_f']=np.array([t.vertices[:] for t in m.loop_triangles],np.int32)
np.savez_compressed(P/f'{arm}-glass-geometry.npz',**data)
views=[x for x in ('overview','macro','front') if x in args] or ['overview','macro']
if 'geometry' not in args:
 for v in views:
  camera(v);suffix=('-seamtest-open' if 'opencontrol' in args else '-seamtest') if 'seamtest' in args else '-step01-linear' if 'linear' in args and 'step01' in args else '-step1-linear' if 'linear' in args else ''
  suffix+=('-seed62' if 'seed62' in args else '')
  ext='.exr' if 'linear' in args else '.pilot.png' if pilot else '.png'
  s.render.filepath=str(O/(f'{arm}-{v}'+suffix+ext));t=time.perf_counter();bpy.ops.render.render(write_still=True);print('RENDER',arm,v,time.perf_counter()-t,flush=True)
if 'saveblend' in args:
 camera('overview');bpy.ops.wm.save_as_mainfile(filepath=str(P/'Stained-Glass-Art.blend'))
