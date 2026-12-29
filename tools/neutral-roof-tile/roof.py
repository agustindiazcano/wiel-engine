"""Neutral original static clay tile roofing presentation, not construction design or game.
Blender 4.3, CPU. Procedural colors/roughness illustrative; no external image used."""
import bpy, math, json, pathlib, sys, time, os, numpy as np
from mathutils import Vector, Matrix
from collections import Counter
P=pathlib.Path(__file__).resolve().parent;O=P/'renders';O.mkdir(exist_ok=True)
args=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
arm=next((a for a in ('coarse','linked','unique') if a in args),'linked')
pilot='pilot' in args
label=arm+'-procedural' if 'procedural' in args else arm
bpy.ops.wm.read_factory_settings(use_empty=True)
rng=np.random.default_rng(827)
L=.410;pitch=.300;dx=.188;rows=7;cols=8;types=5;angle=math.radians(24)
rot=Matrix.Rotation(angle,4,'X')
def transform(v):return rot@Vector(v)
# Closed thin shells with physically coherent overlap, nominal dimensions based
# on manufacturer dimensional reference (not installation specification).
def tile_mesh(kind,k,nt,ny):
 # Smooth small deterministic variations common to all quality arms.
 seed=np.random.default_rng(11013+111*k+33*(kind=='cap'))
 width_j=seed.uniform(-.0012,.0012);length_j=seed.uniform(-.0015,.0015)
 phase=seed.uniform(0,2*np.pi);bow=seed.uniform(-.001,.001)
 length=L+length_j
 def point(a,q,shell):
  # q=0 downhill mouth, q=1 uphill tail. Width narrows uphill.
  base=(.085 if kind=='channel' else .073)*(1-q)+(.074 if kind=='channel' else .065)*q+width_j
  th=.0108+.0007*np.cos(4*a+phase)*np.cos(np.pi*q)
  # Hand-made slight rim warping only; no discontinuous random displacement.
  amp=(.00085+.00012*k)*(math.sin(a)**6)
  wave=amp*math.sin(2*np.pi*q+phase)+bow*math.sin(np.pi*q)
  # Small kiln-edge irregularity (millimetres), no fabricated severe damage.
  nick_angle=(-.72+.34*k)*(1 if kind=='cap' else -1)
  nick=.0022*math.exp(-((a-nick_angle)/.16)**2)
  y=q*length+(.0017*math.sin(3*a+phase)+nick)*(1-q)**7
  z0=(.039 if kind=='channel' else .045)-.029*q+wave
  # shell=0 inner, shell=1 outer; same center for exact curved thickness.
  r=base+shell*th
  amax=math.radians(70 if kind=='channel' else 82)
  x=r*math.sin(a)
  if kind=='channel':z=z0+base-r*math.cos(a)
  else:z=z0+1.28*(r*math.cos(a)-base*math.cos(amax))
  return x,y,z
 amax=math.radians(70 if kind=='channel' else 82)
 AA=np.linspace(-amax,amax,nt+1);QQ=np.linspace(0,1,ny+1)
 v=[point(float(a),float(q),s) for s in (0,1) for q in QQ for a in AA]
 stride=nt+1;plane=(ny+1)*stride
 f=[];smooth=[]
 # Surface winding (later verify signed volume and reverse all if needed).
 for s in (0,1):
  for j in range(ny):
   for i in range(nt):
    a=s*plane+j*stride+i
    q=(a,a+1,a+1+stride,a+stride)
    if s==0:q=q[::-1]
    f.append(q);smooth.append(True)
 # Join each boundary ring with an oriented wall; derive direction via
 # directed boundary of skin0. Skin faces have consistent orientation.
 edges=Counter();orient={}
 for q in f[:nt*ny]:
  for a,b in zip(q,np.roll(q,-1)):
   key=tuple(sorted((int(a),int(b))));edges[key]+=1;orient[key]=(int(a),int(b))
 for key,n in edges.items():
  if n==1:
   a,b=orient[key];f.append((b,a,a+plane,b+plane));smooth.append(False)
 vv=np.asarray(v);tri=np.array([t for q in f for t in ((q[0],q[1],q[2]),(q[0],q[2],q[3]))],np.int32)
 volume=float(np.sum(np.einsum('ij,ij->i',vv[tri[:,0]],np.cross(vv[tri[:,1]],vv[tri[:,2]])))/6)
 if volume<0:f=[q[::-1] for q in f];tri=tri[:,::-1];volume=-volume
 edge=Counter(tuple(sorted((int(a),int(b)))) for t in tri for a,b in zip(t,np.roll(t,-1)))
 assert all(n==2 for n in edge.values()) and volume>0
 ar=np.linalg.norm(np.cross(vv[tri[:,1]]-vv[tri[:,0]],vv[tri[:,2]]-vv[tri[:,0]]),axis=1)/2
 assert ar.min()>1e-10
 m=bpy.data.meshes.new(f'{kind}-{k}');m.from_pydata(v,[],f);m.update()
 for p,s in zip(m.polygons,smooth):p.use_smooth=s
 uv=m.uv_layers.new(name='PhotoFaceUV')
 for lp in m.loops:
  ix=lp.vertex_index%plane;j,i=divmod(ix,stride)
  # padded atlas: five interior crop patches, source metric-sized.
  u=(k*272+8+.5+(i/nt)*255.)/1360.
  w=(8+.5+(j/ny)*447.)/464.
  uv.data[lp.index].uv=(u,w)
 m.calc_loop_triangles()
 data={'vertices':len(v),'triangles':len(m.loop_triangles),'edges':len(m.edges),'loops':len(m.loops),'volume_ml':volume*1e6,'min_face_area_mm2':float(ar.min()*1e6),'arc_segments':nt,'longitudinal_segments':ny,'angle_deg':math.degrees(amax)*2,'nominal_outer_sagitta_mm':float((.0965 if kind=='channel' else .0845)*(1-math.cos(amax/nt))*1000)}
 # Native Blender's actual triangulation and exact corner normals (for portable export).
 native=np.array([t.vertices[:] for t in m.loop_triangles],np.int32)
 ls=np.array([t.loops[:] for t in m.loop_triangles],np.int32)
 cn=np.array([n.vector[:] for n in m.corner_normals],np.float32)
 np.savez_compressed(P/f'{arm}-{kind}-{k}.npz',vertices_m=vv,faces=native,corner_normals=cn[ls],corner_uv=np.array([a.uv[:] for a in uv.data],np.float32)[ls])
 return m,data
def clay_material():
 mat=bpy.data.materials.new('Illustrative fired clay');mat.use_nodes=True
 nd=mat.node_tree.nodes;lk=mat.node_tree.links;bs=nd.get('Principled BSDF');bs.inputs['Metallic'].default_value=0;bs.inputs['IOR'].default_value=1.48
 geo=nd.new('ShaderNodeNewGeometry');pos=geo.outputs['Position'];tex=nd.new('ShaderNodeTexCoord');ob=nd.new('ShaderNodeObjectInfo')
 def mathn(op,a,b):
  t=nd.new('ShaderNodeMath');t.operation=op
  for x,s in [(a,t.inputs[0]),(b,t.inputs[1])]:
   if isinstance(x,(int,float)):s.default_value=x
   else:lk.new(x,s)
  return t.outputs[0]
 def noise(scale,detail,coords):
  n=nd.new('ShaderNodeTexNoise');n.inputs['Scale'].default_value=scale;n.inputs['Detail'].default_value=detail;lk.new(coords,n.inputs['Vector']);return n.outputs['Fac']
 def ramp(sock,c0,c1,p0=.2,p1=.8):
  r=nd.new('ShaderNodeValToRGB');r.color_ramp.elements[0].position=p0;r.color_ramp.elements[0].color=(*c0,1);r.color_ramp.elements[1].position=p1;r.color_ramp.elements[1].color=(*c1,1);lk.new(sock,r.inputs[0]);return r.outputs[0]
 def mix(f,a,b):
  m=nd.new('ShaderNodeMixRGB')
  for val,inp in [(f,m.inputs[0]),(a,m.inputs[1]),(b,m.inputs[2])]:
   if isinstance(val,(int,float)):inp.default_value=val
   elif isinstance(val,tuple):inp.default_value=val
   else:lk.new(val,inp)
  return m.outputs[0]
 # World-space noise breaks repeated archetype texture. Metric scale set in 1/m.
 broad=noise(18,3,pos);fine=noise(330,3,pos);micro=noise(1250,2,pos)
 # Per-tile deterministic color from object color, with kiln variation.
 color=ob.outputs['Color']
 base=mix(.14,color,ramp(broad,(.055,.010,.004),(.32,.125,.041)))
 # Local kiln oxidation variation and downward weather streaks.
 stretch=nd.new('ShaderNodeVectorMath');stretch.operation='MULTIPLY';stretch.inputs[1].default_value=(3.4,.44,2.1);lk.new(pos,stretch.inputs[0])
 streak=noise(16,2,stretch.outputs[0]);streakr=ramp(streak,(.055,.021,.011),(.30,.13,.055),.15,.86)
 base=mix(.19,base,streakr)
 # Deposited dark oxide and dirt slightly concentrated near down-slope edges,
 # illustrative weathering, not ambient-occlusion baked or painted black gaps.
 sep=nd.new('ShaderNodeSeparateXYZ');lk.new(tex.outputs['Object'],sep.inputs['Vector'])
 edge=mathn('SUBTRACT',1.,mathn('MINIMUM',1.,mathn('MULTIPLY',sep.outputs['Y'],26.)))
 weather=mathn('MULTIPLY',mathn('ADD',.055,mathn('MULTIPLY',edge,.48)),mathn('MULTIPLY',broad,fine))
 base=mix(weather,base,(.041,.026,.016,1))
 base=mix(.17,base,ramp(fine,(.075,.019,.010),(.36,.16,.079)))
 if (P/'source/roof-face-diff.png').exists() and (P/'source/roof-face-rough.png').exists() and 'procedural' not in args:
  uv=nd.new('ShaderNodeUVMap');uv.uv_map='PhotoFaceUV'
  im=nd.new('ShaderNodeTexImage');im.image=bpy.data.images.load(str(P/'source/roof-face-diff.png'),check_existing=True);im.extension='EXTEND';lk.new(uv.outputs['UV'],im.inputs['Vector'])
  # Photo-derived hue/mineral patterns with procedural kiln tone still present.
  base=mix(.77,base,im.outputs['Color'])
  roughtex=nd.new('ShaderNodeTexImage');roughtex.image=bpy.data.images.load(str(P/'source/roof-face-rough.png'),check_existing=True);roughtex.image.colorspace_settings.name='Non-Color';roughtex.extension='EXTEND';lk.new(uv.outputs['UV'],roughtex.inputs['Vector'])
  rough=mathn('ADD',mathn('MULTIPLY',roughtex.outputs['Color'],.77),mathn('MULTIPLY',mathn('ADD',.55,mathn('MULTIPLY',fine,.26)),.23))
 else:rough=mathn('ADD',.55,mathn('MULTIPLY',fine,.26))
 lk.new(base,bs.inputs['Base Color']);lk.new(rough,bs.inputs['Roughness'])
 bump=nd.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.46;bump.inputs['Distance'].default_value=.0011
 relief=mathn('ADD',mathn('MULTIPLY',fine,.7),mathn('MULTIPLY',micro,.3));lk.new(relief,bump.inputs['Height']);lk.new(bump.outputs['Normal'],bs.inputs['Normal'])
 return mat
mat=clay_material()
nt,ny=(5,3) if arm=='coarse' else (24,10)
protos={};meta={}
for kind in ('channel','cap'):
 for k in range(types):
  m,j=tile_mesh(kind,k,nt,ny);m.materials.append(mat);protos[kind,k]=m;meta[f'{kind}-{k}']=j
# Static placement exactly shared across arms. Tiles have tiny long/width offsets
# and variations, no independently arbitrary z offsets that create gaps.
objects=[];placements=[]
for course in range(rows):
 for kind,ncol in [('channel',cols),('cap',cols-1)]:
  for col in range(ncol):
   k=int(rng.integers(types))
   x=(col-(cols-1)/2)*dx+(dx/2 if kind=='cap' else 0)+rng.uniform(-.0012,.0012)
   y=course*pitch+rng.uniform(-.0014,.0014)
   # No yaw jitter: maintain near-perfect overlapping channel alignment.
   m=protos[kind,k].copy() if arm=='unique' else protos[kind,k]
   name=f'{kind}-{course:02d}-{col:02d}';o=bpy.data.objects.new(name,m);bpy.context.collection.objects.link(o)
   o.matrix_world=rot@Matrix.Translation((float(x),float(y),0.))
   # Fired clay families, warm but subdued. Linear RGB values.
   palette=[(.27,.068,.029),(.40,.145,.069),(.17,.039,.016),(.315,.092,.039),(.225,.052,.024)]
   colr=np.array(palette[int(rng.integers(len(palette)))])*rng.uniform(.87,1.13)
   o.color=(*map(float,colr),1.)
   objects.append(o);placements.append({'name':name,'prototype':f'{kind}-{k}','x_m':float(x),'y_m':float(y),'color':o.color[:]})
if arm=='unique':
 for m in list(protos.values()):
  if m.users==0:bpy.data.meshes.remove(m)
# Resident memory after mesh/placements, before stage, from process RSS.
def rss():
 try:return int(next(x for x in open('/proc/self/status') if x.startswith('VmRSS:')).split()[1])*1024
 except Exception:return None
unique={o.data.as_pointer():o.data for o in objects};evtri=sum(len(o.data.loop_triangles) for o in objects)
# Explicit simple index/position equivalent byte count, not Blender resident allocation.
def payload(m):return len(m.vertices)*3*4+len(m.loop_triangles)*3*4
report={'arm':arm,'tile_objects':len(objects),'prototype_count':len(protos),'unique_referenced_meshes':len(unique),'unique_vertices':sum(len(m.vertices) for m in unique.values()),'unique_triangles':sum(len(m.loop_triangles) for m in unique.values()),'evaluated_triangles':evtri,'position_index_payload_bytes':sum(payload(m) for m in unique.values()),'prototype_meshes':meta,'placements':placements,'process_rss_bytes_before_stage':rss(),'photo_face_maps':bool((P/'source/roof-face-diff.png').exists() and (P/'source/roof-face-rough.png').exists() and 'procedural' not in args),'scope':'Static architectural art only; mesh count/index payload not GPU memory, draw calls, construction spec or runtime benchmark.'}
(P/f'{label}-geometry.json').write_text(json.dumps(report,indent=2));print('GEOMETRY',arm,{k:v for k,v in report.items() if k not in ('placements','prototype_meshes')},flush=True)
# Neutral architectural mockup backing: warm stucco and dark timber fascia,
# no windows/doors or real building model. Always identical.
def material(name,color,roughness):
 m=bpy.data.materials.new(name);m.use_nodes=True;s=m.node_tree.nodes.get('Principled BSDF');s.inputs['Base Color'].default_value=(*color,1);s.inputs['Roughness'].default_value=roughness;return m
def cube_local(name,center,dims,mat):
 bpy.ops.mesh.primitive_cube_add(size=1);o=bpy.context.object;o.name=name;o.scale=dims;bpy.ops.object.transform_apply(location=False,rotation=False,scale=True);o.matrix_world=rot@Matrix.Translation(center);o.data.materials.append(mat);return o
back=material('Dark underlay',(.072,.051,.033),.78);wood=material('Weathered fascia',(.12,.075,.044),.68);plaster=material('Warm lime plaster',(.47,.40,.30),.8)
length=(rows-1)*pitch+L;width=cols*dx+.015
cube_local('Roof backing slab',(0,length/2,-.032),(width,length+.035,.050),back)
cube_local('Eave fascia',(0,-.021,-.065),(width+.025,.060,.12),wood)
# Architectural fragment supported beneath, clean cutaway.
bpy.ops.mesh.primitive_cube_add(size=1,location=(0,.42,-.29));wall=bpy.context.object;wall.name='Neutral wall fragment';wall.scale=(width-.08,.80,.46);bpy.ops.object.transform_apply(location=False,rotation=False,scale=True);wall.data.materials.append(plaster)
bpy.ops.mesh.primitive_plane_add(size=100,location=(0,0,-.525));floor=bpy.context.object;floor.data.materials.append(material('Neutral studio',(.15,.155,.16),.8))
# Native finite area illumination, matched all arms.
def area(name,loc,target,sx,sy,power,color):
 d=bpy.data.lights.new(name,'AREA');d.shape='RECTANGLE';d.size=sx;d.size_y=sy;d.energy=power;d.color=color;o=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
area('Large daylight key',(-2,-1,3.6),(0,1,.5),1.55,2.0,370,(1,.89,.75))
area('Cool sky fill',(2.6,1.2,3),(0,1,.5),4.2,3.2,165,(.77,.88,1))
area('Long edge reflector',(-1,3.5,3),(0,1,.5),2.4,1.4,125,(1,.95,.87))
s=bpy.context.scene;s.world=bpy.data.worlds.new('Sky studio');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Color'].default_value=(.40,.45,.52,1);s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=.24
camd=bpy.data.cameras.new('Camera');cam=bpy.data.objects.new('Camera',camd);bpy.context.collection.objects.link(cam);s.camera=cam;camd.type='ORTHO'
def camera(view):
 if view=='overview':loc=(2.5,-3.9,3.0);aim=(0,.92,.30);camd.ortho_scale=3.65
 elif view=='macro':loc=(.85,-.55,.78);aim=transform((.08,.48,.045));camd.ortho_scale=.78
 else:loc=(-2.6,2.8,2.8);aim=(0,.96,.48);camd.ortho_scale=3.2
 cam.location=loc;cam.rotation_euler=(Vector(aim)-cam.location).to_track_quat('-Z','Y').to_euler()
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=24 if pilot else 96;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=True;s.cycles.adaptive_threshold=.028;s.cycles.seed=91;s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=640 if pilot else 900;s.render.resolution_y=480 if pilot else 675;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.view_settings.view_transform='AgX';s.view_settings.exposure=-.15
views=[x for x in ('overview','macro','rear') if x in args] or ['overview','macro']
if 'geometry' not in args:
 for v in views:
  camera(v);s.render.filepath=str(O/(f'{label}-{v}'+('.pilot.png' if pilot else '.png')))
  t=time.perf_counter();bpy.ops.render.render(write_still=True);print('RENDER',arm,v,time.perf_counter()-t,flush=True)
