"""Static civilian product-art paint witness, no runtime. Blender 4.3 CPU."""
import bpy,math,sys,pathlib,time,json,hashlib,argparse,numpy as np
from mathutils import Vector
HERE=pathlib.Path(__file__).resolve().parent
ap=argparse.ArgumentParser();ap.add_argument('arm',choices=['solid','layer','peel','authored']);ap.add_argument('view',choices=['overview','detail','rear','macro']);ap.add_argument('--source',type=pathlib.Path,default=HERE.parent/'wiel-civilian-car-lod/source/CarConcept.glb');ap.add_argument('--output',type=pathlib.Path,default=HERE);ap.add_argument('--seed',type=int,default=97);ap.add_argument('--samples',type=int,default=None);ap.add_argument('--final',action='store_true');a=ap.parse_args(sys.argv[sys.argv.index('--')+1:]);arm=a.arm;view=a.view;src=a.source.resolve();P=a.output.resolve();P.mkdir(parents=True,exist_ok=True)
sha='c272098089d78c5cd9fd9f24ff50ee8acf8d932c55f2d55fc10adb6c8998966b';assert hashlib.sha256(src.read_bytes()).hexdigest()==sha
final=a.final;suffix=('final' if final else 'pilot')+('' if a.seed==97 else '-seed'+str(a.seed))
bpy.ops.wm.read_factory_settings(use_empty=True);bpy.ops.import_scene.gltf(filepath=str(src));bpy.context.view_layer.update()
objs=sorted([o for o in bpy.context.scene.objects if o.type=='MESH'],key=lambda o:o.name);assert len(objs)==97
# Reuse equal photographic presentation neutralizations from LOD study, no logos.
mat=bpy.data.materials.new('Neutral unbranded inset');mat.use_nodes=True;bs=mat.node_tree.nodes['Principled BSDF'];bs.inputs['Base Color'].default_value=(.09,.095,.10,1);bs.inputs['Roughness'].default_value=.55
for o in objs:
 if o.name in ('License Plate','InteriorSteeringEmblem'):
  o.data=o.data.copy()
  for i in range(len(o.data.materials)):o.data.materials[i]=mat
  for p in o.data.polygons:p.material_index=0
m=bpy.data.materials.get('Tireside')
if m:
 nt=m.node_tree;bs=next(n for n in nt.nodes if n.type=='BSDF_PRINCIPLED')
 for k in ('Base Color','Normal'):
  for l in list(bs.inputs[k].links):nt.links.remove(l)
 bs.inputs['Base Color'].default_value=(.013,.014,.016,1);bs.inputs['Roughness'].default_value=.48
 tex=nt.nodes.new('ShaderNodeTexCoord');center=nt.nodes.new('ShaderNodeVectorMath');center.operation='SUBTRACT';center.inputs[1].default_value=(.5,.5,0);nt.links.new(tex.outputs['UV'],center.inputs[0]);rad=nt.nodes.new('ShaderNodeVectorMath');rad.operation='LENGTH';nt.links.new(center.outputs[0],rad.inputs[0]);sc=nt.nodes.new('ShaderNodeMath');sc.operation='MULTIPLY';sc.inputs[1].default_value=500.;nt.links.new(rad.outputs['Value'],sc.inputs[0]);w=nt.nodes.new('ShaderNodeMath');w.operation='SINE';nt.links.new(sc.outputs[0],w.inputs[0]);bump=nt.nodes.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.22;bump.inputs['Distance'].default_value=.00018;nt.links.new(w.outputs[0],bump.inputs['Height']);nt.links.new(bump.outputs[0],bs.inputs['Normal'])
target='Paint 1 Carmine'
# Exact geometry fingerprint independent of material arm. Nonbody slots equal.
def snapshot():
 hh=hashlib.sha256();slots=[]
 for o in objs:
  m=o.data;m.calc_loop_triangles();hh.update(o.name.encode());hh.update(np.array(o.matrix_world,dtype='<f8').tobytes());hh.update(np.array([v.co[:] for v in m.vertices],dtype='<f4').tobytes());hh.update(np.array([t.vertices[:] for t in m.loop_triangles],dtype='<i4').tobytes());hh.update(np.array([t.material_index for t in m.loop_triangles],dtype='<i2').tobytes());hh.update(np.array([n.vector[:] for n in m.corner_normals],dtype='<f4').tobytes())
  for l in m.uv_layers:hh.update(np.array([u.uv[:] for u in l.data],dtype='<f4').tobytes())
  slots.append([o.name,[q.name for q in m.materials]])
 return hh.hexdigest(),slots
def graph_hash():
 h=hashlib.sha256();materials=sorted({m for o in objs for m in o.data.materials if m and m.name!=target},key=lambda m:m.name)
 def val(x):
  try:return list(x) if not isinstance(x,(str,int,float,bool)) else x
  except TypeError:return str(x)
 for m in materials:
  h.update(m.name.encode());nt=m.node_tree
  if nt is None:continue
  for n in sorted(nt.nodes,key=lambda n:n.name):
   row=[n.name,n.bl_idname,[(q.name,val(q.default_value)) for q in n.inputs if hasattr(q,'default_value')],[(k,val(getattr(n,k))) for k in ('operation','interpolation','extension','projection','space','uv_map') if hasattr(n,k)]]
   if n.type=='TEX_IMAGE' and n.image:
    im=n.image;row.append([im.name,im.colorspace_settings.name,im.size[:],hashlib.sha256(im.packed_file.data).hexdigest() if im.packed_file else 'not-packed'])
   h.update(json.dumps(row,sort_keys=True,default=str).encode())
  h.update(json.dumps(sorted((l.from_node.name,l.from_socket.identifier,l.to_node.name,l.to_socket.identifier) for l in nt.links)).encode())
 return h.hexdigest()
nonbody0=graph_hash();g0,sl0=snapshot();paint=bpy.data.materials[target]
body=[o.name for o in objs if any(m==paint for m in o.data.materials)];assert body
# Same underlying linear pigment in every arm, including optional recolored authored material.
pigment=(.006,.022,.070,1)
wave_report=None
if arm=='authored':
 bs=next(n for n in paint.node_tree.nodes if n.type=='BSDF_PRINCIPLED');bs.inputs['Base Color'].default_value=pigment
else:
 paint.use_nodes=True;nt=paint.node_tree;nt.nodes.clear();bs=nt.nodes.new('ShaderNodeBsdfPrincipled');out=nt.nodes.new('ShaderNodeOutputMaterial');nt.links.new(bs.outputs[0],out.inputs['Surface'])
 bs.inputs['Base Color'].default_value=pigment;bs.inputs['IOR'].default_value=1.5
 bs.inputs['Metallic'].default_value=0 if arm=='solid' else .38
 bs.inputs['Roughness'].default_value=.27 if arm=='solid' else .42
 bs.inputs['Coat Weight'].default_value=0 if arm=='solid' else 1
 bs.inputs['Coat Roughness'].default_value=.075;bs.inputs['Coat IOR'].default_value=1.50
 # Subpixel flakes are represented as an aggregate base response, not visible
 # isolated dots. The longer-scale coat surface has a reproducible smooth
 # band-limited field. Height amplitude only a few micrometers.
 # Spatial frequency selected from millimeter-long orange-peel waves.
 if arm=='peel':
  # Actual coherent noise scalar sampled on three orthogonal SI planes by
  # noise_calibrate.py. Scale and approximate distance calibrated to the
  # illustrative 3um RMS height target, not measured automotive coating.
  pos=nt.nodes.new('ShaderNodeNewGeometry').outputs['Position'];q=nt.nodes.new('ShaderNodeTexNoise');q.noise_dimensions='3D';q.inputs['Scale'].default_value=350;q.inputs['Detail'].default_value=0;q.inputs['Roughness'].default_value=.5;nt.links.new(pos,q.inputs['Vector'])
  cal=json.loads((HERE/'noise-calibration.json').read_text());amp=cal['chosen_distance_m'];assert cal['scale_per_m']==350 and cal['detail']==0 and 1e-6<amp<1e-4
  wave_report=cal
  b=nt.nodes.new('ShaderNodeBump');b.inputs['Strength'].default_value=1;b.inputs['Distance'].default_value=amp;nt.links.new(q.outputs['Fac'],b.inputs['Height']);nt.links.new(b.outputs[0],bs.inputs['Coat Normal'])
g1,sl1=snapshot();assert g0==g1 and sl0==sl1 and graph_hash()==nonbody0
# Stable matched lightboxes; large rectangular source reflections reveal shape.
B=np.array([tuple(o.matrix_world@v.co) for o in objs for v in o.data.vertices]);lo=B.min(0);hi=B.max(0);center=(lo+hi)/2
bpy.ops.mesh.primitive_plane_add(size=50,location=(0,center[1],float(lo[2])-.0007));floor=bpy.context.object
fm=bpy.data.materials.new('Studio neutral graphite')
fm.use_nodes=True;fbs=fm.node_tree.nodes['Principled BSDF'];fbs.inputs['Base Color'].default_value=(.035,.040,.048,1);fbs.inputs['Roughness'].default_value=.72;floor.data.materials.append(fm)
def area(name,loc,aim,size,sy,power,color):
 d=bpy.data.lights.new(name,'AREA');d.shape='RECTANGLE';d.size=size;d.size_y=sy;d.energy=power;d.color=color
 o=bpy.data.objects.new(name,d);bpy.context.scene.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(aim)-o.location).to_track_quat('-Z','Y').to_euler()
aim=(center[0],center[1],center[2]+.1)
area('Large overhead key',(-3,-3,6),aim,6,2,950,(1,.97,.94))
area('Long side reflector',(5,-.3,3.5),aim,.27,7,700,(.90,.95,1))
area('Rear rim',(0,5,4),aim,5,2.8,600,(1,.96,.92))
area('Front card',(-.5,-6,.9),aim,4,.45,170,(.95,.97,1))
area('Hood strip reflector',(1.1,-2.8,2.5),(.65,-1.9,.75),.16,2.8,180,(1,1,1))
s=bpy.context.scene;s.world=bpy.data.worlds.new('Neutral studio world');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Color'].default_value=(.38,.45,.58,1);s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=.12
d=bpy.data.cameras.new('Product');cam=bpy.data.objects.new('Product',d);s.collection.objects.link(cam);s.camera=cam;d.type='ORTHO'
if view=='overview':loc=Vector((6.4,-8.4,2.9));target=Vector((0,-.1,.43));ortho=4.95
elif view=='rear':loc=Vector((-6.4,8,2.7));target=Vector((0,-.1,.4));ortho=4.95
else:loc=Vector((3.2,-3.1,2.1));target=Vector((.78,-1.87,.75));ortho=.65
if view=='macro':
 # Exact ortho framing shift preserves ray direction, recenters measured reflection edge.
 forward=(target-loc).normalized();right=forward.cross(Vector((0,0,1))).normalized();up=right.cross(forward);shift=right*.0609375+up*.065;loc+=shift;target+=shift;ortho=.10
cam.location=loc;cam.rotation_euler=(target-loc).to_track_quat('-Z','Y').to_euler();d.ortho_scale=ortho
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=a.samples if a.samples else 96 if final else 24;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=True;s.cycles.adaptive_threshold=.025;s.cycles.seed=a.seed;s.render.threads_mode='FIXED';s.render.threads=2
s.render.resolution_x=960 if final else 640;s.render.resolution_y=720 if final else 480;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.view_settings.view_transform='AgX';s.view_settings.exposure=-.5
s.render.filepath=str(P/f'{arm}-{view}-{suffix}.png');t=time.perf_counter();bpy.ops.render.render(write_still=True);seconds=time.perf_counter()-t
report=dict(arm=arm,view=view,source_sha256=sha,geometry_sha256=g1,objects=len(objs),triangles=sum(len(o.data.loop_triangles) for o in objs),paint_objects=body,material_slots=sl1,nonbody_graph_sha256=nonbody0,seed=a.seed,source_attribution='©2024 Darmstadt Graphics Group GmbH, Eric Chadwick model/textures, CC BY4.0; original Unity Fan CC0. Branding neutralized equally across arms. Changes limited to original Paint 1 Carmine material and matched neutral presentation.',pigment_linear=pigment,wave_report=wave_report,ortho_width_m=ortho,resolution=[s.render.resolution_x,s.render.resolution_y],samples=s.cycles.samples,render_seconds=seconds)
(P/f'{arm}-{view}-{suffix}.json').write_text(json.dumps(report,indent=2));print('RENDER',arm,view,seconds,flush=True)
