"""Isolated immutable V4 optical art comparison. Blender 4.3, CPU."""
import bpy,sys,math,pathlib,time,hashlib,json,os,numpy as np
from collections import Counter
from mathutils import Vector
P=pathlib.Path(__file__).resolve().parent
args=sys.argv[sys.argv.index('--')+1:]
arm=args[0];assert arm in ('baseline','dense','adaptive','bevel','shade','chamfer','crown2')
view='overview' if 'overview' in args else 'macro'
final='final' in args;diagnostic='seam' in args;opened='open' in args
base=(pathlib.Path(os.environ.get('NEUTRAL_OPTICAL_BASE',str(P.parent.parent/'neutral-stained-optics'))).resolve()/'Stained-Glass-Art.blend')
if pathlib.Path(bpy.data.filepath).resolve()!=base:raise ValueError('load the declared immutable optical baseline')
s=bpy.context.scene
def is_lead(o):return o.name.startswith(('Lead ring ','Lead radial ','Solder junction '))
def digest_nonlead():
 h=hashlib.sha256()
 for o in sorted(s.objects,key=lambda q:q.name):
  if is_lead(o) or o.name=='Unified H came':continue
  h.update(o.name.encode());h.update(o.type.encode())
  h.update(np.array(o.matrix_world,dtype='<f8').tobytes())
  if o.type=='MESH':
   m=o.data;m.calc_loop_triangles()
   h.update(np.array([v.co[:] for v in m.vertices],dtype='<f4').tobytes())
   h.update(np.array([t.vertices[:] for t in m.loop_triangles],dtype='<i4').tobytes())
   h.update(repr([m.name for m in m.materials]).encode())
  elif o.type=='LIGHT':h.update(repr((o.data.energy,o.data.color[:])).encode())
 return h.hexdigest()
before=digest_nonlead();removed=[o for o in s.objects if is_lead(o)];assert removed
oldtris=0
for o in removed:o.data.calc_loop_triangles();oldtris+=len(o.data.loop_triangles)
counts={'old_objects':len(removed),'old_triangles':oldtris,'new_objects':len(removed),'new_triangles':oldtris}
if arm!='baseline':
 input_name='adaptive' if arm in ('adaptive','bevel','shade') else arm
 d=np.load(P/(input_name+'.npz'),allow_pickle=False);v=d['vertices'];f=d['faces'];assert v.ndim==2 and v.shape[1]==3 and f.ndim==2 and f.shape[1]==3 and np.isfinite(v).all() and f.min()>=0 and f.max()<len(v)
 # Input (horizontal,vertical,depth) maps to (x,-depth,z), determinant +1.
 xyz=np.column_stack((v[:,0],-v[:,2],v[:,1]));me=bpy.data.meshes.new('Unified H geometry');me.from_pydata(xyz.tolist(),[],f.tolist());me.update()
 assert not me.validate(verbose=False), 'Native validation unexpectedly modified input'
 ob=bpy.data.objects.new('Unified H came',me);s.collection.objects.link(ob);me.materials.append(bpy.data.materials['Aged dark lead came'])
 # Smooth only across edges below 35 degrees; flat coplanar caps unchanged.
 for p in me.polygons:p.use_smooth=True
 me.set_sharp_from_angle(angle=math.radians(35))
 for o in removed:bpy.data.objects.remove(o,do_unlink=True)
 if arm=='shade':
  mat=me.materials[0].copy();mat.name='Aged dark lead came / shading bevel';me.materials[0]=mat;n=mat.node_tree.nodes;bv=n.new('ShaderNodeBevel');bv.samples=4;bv.inputs['Radius'].default_value=.00035;bn=next(x for x in n if x.bl_idname=='ShaderNodeBump');mat.node_tree.links.new(bv.outputs['Normal'],bn.inputs['Normal']);counts['shade_bevel_radius_m']=.00035;counts['shade_bevel_scope']='Cycles normal approximation only, geometry identical'
 if arm=='bevel':
  b=ob.modifiers.new('Small physical edge bevel','BEVEL');b.width=.00010;b.segments=2;b.limit_method='ANGLE';b.angle_limit=math.radians(35);b.use_clamp_overlap=True
  bpy.context.view_layer.objects.active=ob;ob.select_set(True);bpy.ops.object.modifier_apply(modifier=b.name)
  me=ob.data;me.set_sharp_from_angle(angle=math.radians(35))
 me.calc_loop_triangles();assert min(p.area for p in me.polygons)>0
 edges=Counter((min(a,b),max(a,b)) for p in me.polygons for a,b in p.edge_keys);assert set(edges.values())=={2}, "native boundary/nonmanifold edge";vv=np.array([v.co[:] for v in me.vertices],np.float64);ff=np.array([t.vertices[:] for t in me.loop_triangles]);tri=vv[ff];vol=float(np.einsum("ij,ij->i",tri[:,0],np.cross(tri[:,1],tri[:,2])).sum()/6);assert vol>0;counts.update(native_signed_volume_m3=vol,native_aabb_m=[vv.min(0).tolist(),vv.max(0).tolist()],native_edge_incidence_all_2=True)
 counts.update(new_objects=1,new_triangles=len(me.loop_triangles),new_vertices=len(me.vertices),min_native_face_area_m2=min(p.area for p in me.polygons))
 bpy.context.view_layer.update();assert digest_nonlead()==before
counts.update(arm=arm,source_path_name=base.name,nonlead_geometry_and_light_digest=before)
if 'save' in args and not diagnostic:
 s.camera.location=(.25,-.64,.40);s.camera.rotation_euler=(Vector((0,.005,.177))-s.camera.location).to_track_quat('-Z','Y').to_euler();s.camera.data.ortho_scale=.46
 bpy.ops.wm.save_as_mainfile(filepath=str(P/'Stained-Glass-Art-V5.blend'))
if diagnostic:
 black=bpy.data.materials.new('Diagnostic opaque black');black.use_nodes=True;n=black.node_tree.nodes;n.clear();d=n.new('ShaderNodeBsdfDiffuse');d.inputs['Color'].default_value=(0,0,0,1);o=n.new('ShaderNodeOutputMaterial');black.node_tree.links.new(d.outputs[0],o.inputs['Surface'])
 for o in s.objects:
  if o.type=='MESH' and not o.name.startswith('Actual rear diffuser'):
   o.data.materials.clear();o.data.materials.append(black)
  elif o.type=='LIGHT':o.data.energy=0
 s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=0
 if opened:next(o for o in s.objects if o.name.startswith('Central amber glass')).hide_render=True
cam=s.camera
if view=='overview':pos=(.25,-.64,.40);aim=(0,.005,.177);scale=.46
else:pos=(-.20,-.57,.32);aim=(.010,.002,.218);scale=.235
cam.location=pos;cam.rotation_euler=(Vector(aim)-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.ortho_scale=scale
s.cycles.samples=16 if diagnostic else 80 if final else 24;s.render.resolution_x=s.render.resolution_y=720 if diagnostic else 900 if final else 540
s.render.threads_mode='FIXED';s.render.threads=2;s.cycles.seed=61
tag=arm+'-'+view+('-seam-open' if opened else '-seam' if diagnostic else '-final' if final else '-pilot')
s.render.filepath=str(P/(tag+'.png'));t=time.perf_counter();bpy.ops.render.render(write_still=True);counts['render_seconds']=time.perf_counter()-t;counts['samples']=s.cycles.samples;counts['resolution']=s.render.resolution_x
(P/(tag+'.json')).write_text(json.dumps(counts,indent=2));print(counts,flush=True)
