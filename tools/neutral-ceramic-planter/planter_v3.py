"""Neutral static decorative ceramic study, no game/runtime. Blender 4.3.
Original procedural geometry/material; visual reference only Poly Haven Planter Pot Clay CC0.
"""
import bpy, math, json, pathlib, sys, time, numpy as np
from mathutils import Vector
from collections import Counter
P=pathlib.Path(__file__).resolve().parent
O=P/'renders-v3';O.mkdir(exist_ok=True)
args=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
bpy.ops.wm.read_factory_settings(use_empty=True)
# Metric closed meridian. Cubic Bezier segments, bottom hole -> underside -> outer face -> rolled lip -> interior -> hole.
segments=[
[(.009,.006),(.040,.006),(.071,.003),(.087,.003)],
[(.087,.003),(.095,.003),(.099,.006),(.099,.013)],
[(.099,.013),(.100,.022),(.101,.026),(.103,.029)],
[(.103,.029),(.113,.045),(.137,.072),(.148,.116)],
[(.148,.116),(.158,.158),(.162,.203),(.147,.246)],
[(.147,.246),(.140,.265),(.137,.273),(.140,.279)],
[(.140,.279),(.145,.281),(.148,.284),(.148,.289)],
[(.148,.289),(.148,.295),(.144,.298),(.139,.298)],
[(.139,.298),(.134,.298),(.130,.294),(.130,.289)],
[(.130,.289),(.130,.283),(.132,.280),(.131,.275)],
[(.131,.275),(.128,.268),(.132,.257),(.138,.240)],
[(.138,.240),(.151,.201),(.149,.157),(.138,.119)],
[(.138,.119),(.128,.083),(.111,.059),(.101,.042)],
[(.101,.042),(.096,.032),(.090,.023),(.079,.021)],
[(.079,.021),(.045,.020),(.021,.019),(.009,.019)],
[(.009,.019),(.009,.015),(.009,.010),(.009,.006)],
]
S=np.asarray(segments,float)
def bez(i,t):
 t=np.asarray(t);a=1-t
 return a[...,None]**3*S[i,0]+3*(a*a*t)[...,None]*S[i,1]+3*(a*t*t)[...,None]*S[i,2]+t[...,None]**3*S[i,3]
def sample(tol):
 pts=[];keys=[]
 def recurse(i,a,b,pa,pb,depth=0):
  mid=(a+b)/2; m=bez(i,mid);q=bez(i,np.array([(3*a+b)/4,(a+3*b)/4]))
  edge=pb-pa
  def dist(x):
   f=np.clip(np.sum((x-pa)*edge,axis=-1)/max(np.dot(edge,edge),1e-18),0,1);return np.linalg.norm(x-pa-f[...,None]*edge,axis=-1)
  if depth<16 and max(float(dist(m)),float(np.max(dist(q))))>tol:
   recurse(i,a,mid,pa,m,depth+1);recurse(i,mid,b,m,pb,depth+1)
  else:pts.append(pa);keys.append((i,a,b))
 for i in range(len(S)):recurse(i,0.,1.,bez(i,0.),bez(i,1.))
 err=0.
 for i,a,b in keys:
  p=bez(i,a);q=bez(i,b);x=bez(i,np.linspace(a,b,65));v=q-p;f=np.clip((x-p)@v/max(v@v,1e-18),0,1);err=max(err,float(np.linalg.norm(x-p-f[:,None]*v,axis=1).max()))
 return np.array(pts),err
# A thin hand-thrown shape imperfection, common across all resolutions.
def xyz(r,z,a):
 amp=.00045*(.25+.75*np.sin(np.pi*z/.30)**2)
 r=r+amp*(.7*np.sin(3*a+.4)+.3*np.sin(7*a-2*z/.30))
 return (r*np.cos(a),r*np.sin(a),z)
def mesh(label,n,tol):
 pr,err=sample(tol);k=len(pr)
 v=[xyz(r,z,2*np.pi*j/n) for r,z in pr for j in range(n)]
 f=[(i*n+j,i*n+(j+1)%n,((i+1)%k)*n+(j+1)%n,((i+1)%k)*n+j) for i in range(k) for j in range(n)]
 m=bpy.data.meshes.new(label);m.from_pydata(v,[],f);m.update();o=bpy.data.objects.new(label,m);bpy.context.collection.objects.link(o)
 for p in m.polygons:p.use_smooth=True
 m.calc_loop_triangles();vv=np.array(v);ff=np.array([t.vertices[:] for t in m.loop_triangles],np.int32)
 cross=np.cross(vv[ff[:,1]]-vv[ff[:,0]],vv[ff[:,2]]-vv[ff[:,0]])
 vol=float(np.sum(np.einsum('ij,ij->i',vv[ff[:,0]],np.cross(vv[ff[:,1]],vv[ff[:,2]])))/6)
 ed=Counter(tuple(sorted((int(a),int(b)))) for x in ff for a,b in zip(x,np.roll(x,-1)))
 assert min(np.linalg.norm(cross,axis=1))>1e-12 and all(x==2 for x in ed.values()) and vol>0
 np.savez_compressed(P/f'{label}-v3-geometry.npz',vertices_m=vv,faces=ff,profile_m=pr)
 return o,dict(vertices=len(v),triangles=len(ff),meridian_rings=k,azimuth=n,meridian_sample_error_mm=err*1000,radial_sagitta_mid_mm=float(pr[:,0].max()*(1-np.cos(np.pi/n))*1000),volume_ml=vol*1e6,manifold_edges=len(ed),min_face_area_mm2=float(np.linalg.norm(cross,axis=1).min()/2*1e6),bbox=[vv.min(0).tolist(),vv.max(0).tolist()])
# Physically plausible coat over pigmented diffuse matrix. Illustrative parameters not specimen fit.
def ceramic(name,glazed):
 mat=bpy.data.materials.new(name);mat.use_nodes=True
 nd=mat.node_tree.nodes;lk=mat.node_tree.links;bs=nd.get('Principled BSDF')
 bs.inputs['IOR'].default_value=1.49;bs.inputs['Metallic'].default_value=0.
 tex=nd.new('ShaderNodeTexCoord');sep=nd.new('ShaderNodeSeparateXYZ');lk.new(tex.outputs['Object'],sep.inputs['Vector'])
 # Object coordinates in metres; subtle rough mineral/clay heterogeneity.
 def noise(scale,detail):
  t=nd.new('ShaderNodeTexNoise');t.inputs['Scale'].default_value=scale;t.inputs['Detail'].default_value=detail;lk.new(tex.outputs['Object'],t.inputs['Vector']);return t
 coarse=noise(35,2); fine=noise(720,2); pores=noise(2300,1)
 stretch=nd.new('ShaderNodeVectorMath');stretch.operation='MULTIPLY';stretch.inputs[1].default_value=(1,1,.46);lk.new(tex.outputs['Object'],stretch.inputs[0]);lk.new(stretch.outputs[0],coarse.inputs['Vector'])
 def mathnode(op,a,b):
  n=nd.new('ShaderNodeMath');n.operation=op
  for x,s in [(a,n.inputs[0]),(b,n.inputs[1])]:
   if isinstance(x,(float,int)):s.default_value=x
   else:lk.new(x,s)
  return n.outputs[0]
 # Height mask including uneven application edge, transition ~2mm.
 off=mathnode('MULTIPLY',mathnode('SUBTRACT',coarse.outputs['Fac'],.5),.006)
 z=mathnode('ADD',sep.outputs['Z'],off)
 mask=nd.new('ShaderNodeMapRange');mask.clamp=True;mask.interpolation_type='SMOOTHERSTEP';mask.inputs['From Min'].default_value=.050;mask.inputs['From Max'].default_value=.053;lk.new(z,mask.inputs['Value'])
 def ramp(sock,c0,c1):
  n=nd.new('ShaderNodeValToRGB');n.color_ramp.elements[0].position=.20;n.color_ramp.elements[0].color=(*c0,1);n.color_ramp.elements[1].position=.80;n.color_ramp.elements[1].color=(*c1,1);lk.new(sock,n.inputs[0]);return n.outputs[0]
 # Sparse mineral inclusions (procedural proxy, not sample reconstruction).
 grain=nd.new('ShaderNodeTexVoronoi');grain.voronoi_dimensions='3D';grain.feature='F1';grain.inputs['Scale'].default_value=750;lk.new(tex.outputs['Object'],grain.inputs['Vector'])
 spot=nd.new('ShaderNodeValToRGB');spot.color_ramp.elements[0].position=.085;spot.color_ramp.elements[0].color=(1,1,1,1);spot.color_ramp.elements[1].position=.155;spot.color_ramp.elements[1].color=(0,0,0,1);lk.new(grain.outputs['Distance'],spot.inputs['Fac'])
 cell=nd.new('ShaderNodeSeparateColor');lk.new(grain.outputs['Color'],cell.inputs['Color'])
 sparse=mathnode('MULTIPLY',spot.outputs['Color'],mathnode('GREATER_THAN',cell.outputs['Red'],.72))
 clay=ramp(fine.outputs['Fac'],(.115,.052,.022),(.245,.115,.055))
 claymix=nd.new('ShaderNodeMixRGB');lk.new(sparse,claymix.inputs[0]);lk.new(clay,claymix.inputs[1]);claymix.inputs[2].default_value=(.075,.028,.011,1);clay=claymix.outputs[0]
 body=ramp(coarse.outputs['Fac'],(.104,.205,.150),(.129,.245,.177))
 # Some tiny warm inclusions visible through transparent glaze, not dirt.
 inmix=nd.new('ShaderNodeMixRGB');lk.new(sparse,inmix.inputs[0]);lk.new(body,inmix.inputs[1]);inmix.inputs[2].default_value=(.19,.115,.047,1);body=inmix.outputs[0]
 mix=nd.new('ShaderNodeMixRGB');lk.new(mask.outputs[0],mix.inputs[0]);lk.new(clay,mix.inputs[1]);lk.new(body,mix.inputs[2]);lk.new(mix.outputs[0],bs.inputs['Base Color'])
 rough=mathnode('ADD',.57,mathnode('MULTIPLY',fine.outputs['Fac'],.13));lk.new(rough,bs.inputs['Roughness'])
 bump=nd.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.28;bump.inputs['Distance'].default_value=.00025;# Low-amplitude circumferential throw marks, same in all arms.
 phase=mathnode('ADD',mathnode('MULTIPLY',sep.outputs['Z'],2*math.pi/.0026),mathnode('MULTIPLY',coarse.outputs['Fac'],1.8))
 rings=nd.new('ShaderNodeMath');rings.operation='SINE';lk.new(phase,rings.inputs[0])
 relief=mathnode('ADD',mathnode('MULTIPLY',pores.outputs['Fac'],.72),mathnode('MULTIPLY',rings.outputs[0],.065))
 lk.new(relief,bump.inputs['Height']);lk.new(bump.outputs['Normal'],bs.inputs['Normal'])
 if glazed:
  lk.new(mask.outputs[0],bs.inputs['Coat Weight']);bs.inputs['Coat IOR'].default_value=1.52
  # Illustrative 85–225um variable film, darker pooling immediately under rolled lip.
  # Beer–Lambert color transfer through nominal two-pass thickness,
  # used as tint proxy; not calibrated or full directional slab transport.
  dz=mathnode('SUBTRACT',sep.outputs['Z'],.274)
  q=mathnode('DIVIDE',mathnode('MULTIPLY',dz,dz),.00005)
  pool=mathnode('POWER',math.e,mathnode('MULTIPLY',q,-1.))
  thickness=mathnode('ADD',.000085,mathnode('ADD',mathnode('MULTIPLY',coarse.outputs['Fac'],.000040),mathnode('MULTIPLY',pool,.00010)))
  tint=nd.new('ShaderNodeCombineColor')
  for j,kappa in enumerate((950.,130.,520.)):
   trans=mathnode('POWER',math.e,mathnode('MULTIPLY',thickness,-2*kappa));lk.new(trans,tint.inputs[j])
  lk.new(tint.outputs['Color'],bs.inputs['Coat Tint'])
  r=mathnode('ADD',.105,mathnode('MULTIPLY',coarse.outputs['Fac'],.055));lk.new(r,bs.inputs['Coat Roughness'])
  coatb=nd.new('ShaderNodeBump');coatb.inputs['Strength'].default_value=.22;coatb.inputs['Distance'].default_value=.000045;lk.new(mathnode('ADD',mathnode('MULTIPLY',fine.outputs['Fac'],.6),mathnode('MULTIPLY',rings.outputs[0],.045)),coatb.inputs['Height']);lk.new(coatb.outputs['Normal'],bs.inputs['Coat Normal'])
 return mat
matte=ceramic('Pigmented uncoated control',False);glaze=ceramic('Pigmented clay with dielectric glaze',True)
spec=[('coarse',24,.0018,matte),('matte',80,.00018,matte),('glazed',80,.00018,glaze),('optimized',56,.00035,glaze),('matte-opt',56,.00035,matte)]
obs={};metrics={}
for name,n,tol,mat in spec:
 o,j=mesh(name,n,tol);o.data.materials.append(mat);obs[name]=o;metrics[name]=j
 print(name,j,flush=True)
(P/'metrics-v3.json').write_text(json.dumps(metrics,indent=2))
# Warm neutral studio with coherent large window-like sources and matte counter.
bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,.0029));floor=bpy.context.object;fm=bpy.data.materials.new('Warm mineral studio');fm.use_nodes=True;fbs=fm.node_tree.nodes['Principled BSDF'];fbs.inputs['Base Color'].default_value=(.115,.112,.102,1);fbs.inputs['Roughness'].default_value=.75;floor.data.materials.append(fm)
def area(name,loc,target,sx,sy,power,color):
 d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='RECTANGLE';d.size=sx;d.size_y=sy;d.color=color;o=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
area('Window key',(-.46,-.34,.52),(0,0,.16),.30,.68,24,(1,.95,.88))
area('Vertical edge strip',(.65,.17,.46),(0,0,.16),.11,.54,7,(.88,.94,1))
area('Back light',(-.05,.45,.62),(0,0,.16),.40,.35,8,(1,.94,.85))
area('Soft fill',(.06,-.65,.25),(0,0,.15),.5,.3,1.6,(.87,.93,1))
s=bpy.context.scene;s.world=bpy.data.worlds.new('Studio');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Color'].default_value=(.40,.45,.50,1);s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=.12
d=bpy.data.cameras.new('Camera');cam=bpy.data.objects.new('Camera',d);bpy.context.collection.objects.link(cam);s.camera=cam;d.type='ORTHO'
def camera(view):
 if view=='overview':pos=(.72,-.94,.67);aim=(0,0,.151);d.ortho_scale=.60
 else:pos=(.42,-.56,.47);aim=(.009,-.018,.245);d.ortho_scale=.24
 cam.location=pos;cam.rotation_euler=(Vector(aim)-cam.location).to_track_quat('-Z','Y').to_euler()
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=32 if 'pilot' in args else 96;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=True;s.cycles.adaptive_threshold=.025;s.cycles.seed=7;s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=720 if 'pilot' in args else 900;s.render.resolution_y=540 if 'pilot' in args else 675;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.view_settings.view_transform='AgX';s.view_settings.exposure=-.35
labels=[x for x in obs if x in args] or list(obs)
views=[x for x in ('overview','macro') if x in args] or ['overview','macro']
if 'geometry' not in args:
 for label in labels:
  for n,o in obs.items():o.hide_render=n!=label
  for view in views:
   camera(view);s.render.filepath=str(O/f'{label}-{view}.png');t=time.perf_counter();bpy.ops.render.render(write_still=True);print('RENDER',label,view,time.perf_counter()-t,flush=True)

if 'saveblend' in args:
 for n,o in obs.items():
  o.hide_render=n!='optimized';o.hide_set(n!='optimized')
 camera('overview');bpy.ops.wm.save_as_mainfile(filepath=str(P/'Planter-v3.blend'))
