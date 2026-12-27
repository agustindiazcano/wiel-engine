"""Reproducible isolated studio plaster material witness (Blender 4.3)."""
import bpy,sys,json,time,math,os
from pathlib import Path
from mathutils import Vector
mode,shot,od,diff,rough,normal,tw,th,manifest=sys.argv[sys.argv.index('--')+1:]
if mode not in ('matte','photo','mapped'):raise ValueError(mode)
tw,th=float(tw),float(th);assert math.isfinite(tw) and math.isfinite(th) and tw>0 and th>0
out=Path(od);out.mkdir(parents=True,exist_ok=True);meta=json.loads(Path(manifest).read_text());rgb=tuple(meta['linear_mean']);r0=float(meta['mean_roughness']);assert len(rgb)==3 and all(0<=x<=1 for x in rgb) and 0<=r0<=1
bpy.ops.wm.read_factory_settings(use_empty=True);sc=bpy.context.scene;sc.render.engine='CYCLES';sc.cycles.samples=64;sc.cycles.use_denoising=False;sc.cycles.seed=int(os.environ.get("PLASTER_RENDER_SEED","7391"));sc.cycles.max_bounces=7;sc.render.resolution_x=960;sc.render.resolution_y=720;sc.render.resolution_percentage=100;sc.render.image_settings.file_format='PNG';sc.view_settings.view_transform='AgX';sc.view_settings.exposure=-.25
w=bpy.data.worlds.new('Quiet studio');sc.world=w;w.use_nodes=True;bg=w.node_tree.nodes.get('Background');bg.inputs[0].default_value=(.23,.25,.30,1);bg.inputs[1].default_value=.20
def mat(name,col,roughness):
 m=bpy.data.materials.new(name);m.use_nodes=True;p=m.node_tree.nodes.get('Principled BSDF');p.inputs['Base Color'].default_value=(*col,1);p.inputs['Roughness'].default_value=roughness;p.inputs['IOR'].default_value=1.48;return m
wall=mat('Meter-scaled plaster',rgb,r0);n=wall.node_tree.nodes;lk=wall.node_tree.links;p=n.get('Principled BSDF')
if mode!='matte':
 c=n.new('ShaderNodeTexCoord')
 def img(path,linear):
  if path=='-':raise ValueError('Requested map missing')
  t=n.new('ShaderNodeTexImage');t.image=bpy.data.images.load(path,check_existing=True);t.image.colorspace_settings.name='Non-Color' if linear else 'sRGB';t.projection='FLAT';t.extension='REPEAT';lk.new(c.outputs['UV'],t.inputs['Vector']);return t
 lk.new(img(diff,False).outputs['Color'],p.inputs['Base Color'])
 if mode=='mapped':
  if rough!='-':lk.new(img(rough,True).outputs['Color'],p.inputs['Roughness'])
  if normal!='-':
   nm=n.new('ShaderNodeNormalMap');nm.space='TANGENT';nm.inputs['Strength'].default_value=1.;lk.new(img(normal,True).outputs['Color'],nm.inputs['Color']);lk.new(nm.outputs['Normal'],p.inputs['Normal'])
verts=[(-1.20,.25,0),(1.20,.25,0),(1.20,.25,2.30),(-1.20,.25,2.30)];m=bpy.data.meshes.new('Wall surface, metres');m.from_pydata(verts,[],[(0,1,2,3)]);m.update();ob=bpy.data.objects.new('Plaster wall under test',m);sc.collection.objects.link(ob);ob.data.materials.append(wall);ob.pass_index=1
uv=m.uv_layers.new(name='Metric UV')
for loop in m.loops:
 x,y,z=verts[loop.vertex_index];uv.data[loop.index].uv=((x+1.20)/tw,z/th)
def cube(name,loc,dim,material):
 bpy.ops.mesh.primitive_cube_add(size=1,location=loc);o=bpy.context.object;o.name=name;o.dimensions=dim;bpy.ops.object.transform_apply(location=False,rotation=False,scale=True);o.data.materials.append(material);return o
floor=mat('Neutral oak-tone architectural support',(.16,.125,.085),.60);side=mat('Neutral adjacent plaster',(.36,.33,.30),.79)
cube('Room floor',(0,-.96,-.055),(3.3,2.7,.11),floor);cube('Side return',(1.25,-.80,1.15),(.10,2.1,2.30),side);cube('Wall backing',(0,.312,1.15),(2.40,.12,2.30),side)
cube('Skirting',(0,.225,.045),(2.40,.05,.09),mat('Matte painted skirting',(.21,.19,.16),.58))
def area(loc,target,energy,width,height,col):
 bpy.ops.object.light_add(type='AREA',location=loc);a=bpy.context.object;a.data.shape='RECTANGLE';a.data.size=width;a.data.size_y=height;a.data.energy=energy;a.data.color=col;a.rotation_euler=(Vector(target)-a.location).to_track_quat('-Z','Y').to_euler()
area((-1.45,-.44,1.85),(.25,.25,1.1),235,.22,1.40,(1,.92,.80));area((.15,-2.1,2.35),(0,.25,1.1),145,1.4,1.6,(.78,.88,1));area((1.0,-.65,2.1),(.25,.25,1.1),55,.65,.8,(1,.97,.91))
if os.environ.get('PLASTER_LIGHT_RIG')=='grazing':
 # Independent signed-relief check, fixed for all modes; physically uncalibrated studio.
 for light in list(bpy.data.objects):
  if light.type=='LIGHT':bpy.data.objects.remove(light,do_unlink=True)
 bg.inputs[1].default_value=.035
 area((-1.15,-.04,1.32),(.24,.25,1.17),190,.13,.65,(1,.94,.84))
 area((.4,-1.8,1.8),(.24,.25,1.17),13,1.25,1.2,(.83,.9,1))
bpy.ops.object.camera_add();cam=bpy.context.object;sc.camera=cam
if shot=='overview':cam.location=(-1.05,-3.40,1.53);target=(.06,.25,1.15);cam.data.type='PERSP';cam.data.lens=44
elif shot=='oblique':cam.location=(-1.75,-2.55,1.15);target=(.18,.25,1.14);cam.data.type='PERSP';cam.data.lens=49
elif shot=='macro':cam.location=(-.52,-.86,1.27);target=(.24,.25,1.17);cam.data.type='ORTHO';cam.data.ortho_scale=.19
else:raise ValueError(shot)
cam.rotation_euler=(Vector(target)-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.clip_start=.001
sc.render.filepath=str(out/f'{shot}-{mode}.png');t=time.perf_counter();bpy.ops.render.render(write_still=True);s=time.perf_counter()-t
(out/f'{shot}-{mode}.json').write_text(json.dumps(dict(mode=mode,shot=shot,seed=sc.cycles.seed,light_rig=os.environ.get('PLASTER_LIGHT_RIG','standard'),wall_triangles=2,geometry='unchanged wall plane; tangent normal is shading, not surface displacement',repeat_m=[tw,th],source=meta,seconds=s),indent=2))
