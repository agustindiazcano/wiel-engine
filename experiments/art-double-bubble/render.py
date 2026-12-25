"""Matched decorative soap-film exhibits. No game content or external assets."""
import bpy,sys,math,argparse
from mathutils import Vector
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--input',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--mode',choices=['fine','compact','separate'],required=True);p.add_argument('--size',type=int,default=900);p.add_argument('--samples',type=int,default=64);a=p.parse_args(sys.argv[sys.argv.index('--')+1:])
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
scene=bpy.context.scene;scene.render.engine='CYCLES';scene.cycles.device='CPU';scene.cycles.samples=a.samples;scene.cycles.use_denoising=False;scene.cycles.caustics_reflective=False;scene.cycles.caustics_refractive=False;scene.cycles.max_bounces=10;scene.cycles.transmission_bounces=8;scene.cycles.transparent_max_bounces=10;scene.cycles.seed=37
scene.render.resolution_x=a.size;scene.render.resolution_y=round(a.size*.72);scene.render.resolution_percentage=100;scene.render.image_settings.file_format='PNG';scene.render.filepath=str(a.out);scene.world.color=(.05,.05,.05);scene.view_settings.view_transform='AgX';scene.view_settings.look='AgX - Medium High Contrast'
def material():
 m=bpy.data.materials.new('Single thin film — authored thickness');m.use_nodes=True;n=m.node_tree.nodes;l=m.node_tree.links;bs=n.get('Principled BSDF');bs.inputs['Base Color'].default_value=(1,1,1,1);bs.inputs['Roughness'].default_value=.012;bs.inputs['IOR'].default_value=1.001;bs.inputs['Transmission Weight'].default_value=1;bs.inputs['Thin Film IOR'].default_value=1.333
 tex=n.new('ShaderNodeNewGeometry');sep=n.new('ShaderNodeSeparateXYZ');l.new(tex.outputs['Position'],sep.inputs[0]);noise=n.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=3.3;noise.inputs['Detail'].default_value=2.2;noise.inputs['Roughness'].default_value=.48;l.new(tex.outputs['Position'],noise.inputs['Vector']);mix=n.new('ShaderNodeMath');mix.operation='MULTIPLY';mix.inputs[1].default_value=100;l.new(noise.outputs['Fac'],mix.inputs[0]);grad=n.new('ShaderNodeMath');grad.operation='MULTIPLY';grad.inputs[1].default_value=-210;l.new(sep.outputs['Z'],grad.inputs[0]);add=n.new('ShaderNodeMath');add.operation='ADD';l.new(grad.outputs[0],add.inputs[0]);l.new(mix.outputs[0],add.inputs[1]);total=n.new('ShaderNodeMath');total.operation='ADD';total.inputs[1].default_value=350;l.new(add.outputs[0],total.inputs[0]);l.new(total.outputs[0],bs.inputs['Thin Film Thickness']);return m
film=material()
def obj_mesh(name,v,n,f):
 mesh=bpy.data.meshes.new(name);mesh.from_pydata(v,[],f);mesh.update();ob=bpy.data.objects.new(name,mesh);bpy.context.collection.objects.link(ob);ob.data.materials.append(film);[[setattr(poly,'use_smooth',True) for poly in mesh.polygons]];mesh.normals_split_custom_set_from_vertices(n);return ob
if a.mode=='separate':
 # Same left/right volumes as the joined equilibrium; small gap between them.
 r1=(3/(4*math.pi))**(1/3);r2=(12/(4*math.pi))**(1/3)
 for i,(r,x) in enumerate(((r1,-r1-.07),(r2,r2+.07))):
  bpy.ops.mesh.primitive_uv_sphere_add(segments=128,ring_count=96,radius=r,location=(x,0,0));o=bpy.context.object;o.name=f'Isolated {i}';o.data.materials.append(film)
  for poly in o.data.polygons:poly.use_smooth=True
else:
 V=[];N=[];name=None;faces=[];offset=0;start=0
 for line in (a.input/(a.mode+'.obj')).read_text().splitlines():
  key,*s=line.split()
  if key=='o':
   if name:obj_mesh(name,V[start:],N[start:],faces)
   name=s[0];start=len(V);faces=[]
  elif key=='v':V.append(tuple(map(float,s)))
  elif key=='vn':N.append(tuple(map(float,s)))
  elif key=='f':faces.append(tuple(int(x.split('/')[0])-1-start for x in s))
 if name:obj_mesh(name,V[start:],N[start:],faces)
# World remains dark, separate emissive softbox shapes provide clear studio reflections.
world=bpy.data.worlds.new('Dark studio');scene.world=world;world.use_nodes=True;world.node_tree.nodes['Background'].inputs[0].default_value=(.16,.19,.24,1);world.node_tree.nodes['Background'].inputs[1].default_value=.70
# Avoid visible studio rectangle in camera: area lights illuminate specular reflection.
def area(name,loc,target,power,size,size_y,col):
 data=bpy.data.lights.new(name,'AREA');data.energy=power;data.shape='RECTANGLE';data.size=size;data.size_y=size_y;data.color=col;o=bpy.data.objects.new(name,data);bpy.context.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
area('Key softbox',(-2,-3,4),(0,0,0),340,2,3,(1,.93,.83));area('Long cool strip',(2.7,-1.7,1.0),(0,0,0),250,.55,3,(.73,.88,1));area('Rear softbox',(.3,3.5,2),(0,0,0),420,2.8,1.15,(1,1,1));area('Low white strip',(0,-2,-2),(0,0,0),80,2.6,.35,(.9,.94,1));

# Neutral emissive background card: studio reference radiance, not simulated ground.
bpy.ops.mesh.primitive_plane_add(size=200,location=(0,4,0),rotation=(math.pi/2,0,0));floor=bpy.context.object;fm=bpy.data.materials.new('Neutral graded studio radiance');fm.use_nodes=True;nn=fm.node_tree.nodes;ll=fm.node_tree.links;nn.clear();out=nn.new('ShaderNodeOutputMaterial');em=nn.new('ShaderNodeEmission');geo=nn.new('ShaderNodeNewGeometry');sep=nn.new('ShaderNodeSeparateXYZ');ll.new(geo.outputs['Position'],sep.inputs[0]);ramp=nn.new('ShaderNodeMapRange');ramp.inputs['From Min'].default_value=-1.5;ramp.inputs['From Max'].default_value=1.5;ramp.inputs['To Min'].default_value=.055;ramp.inputs['To Max'].default_value=.24;ll.new(sep.outputs['Z'],ramp.inputs[0]);ll.new(ramp.outputs[0],em.inputs['Color']);ll.new(em.outputs[0],out.inputs[0]);floor.data.materials.append(fm)
# Camera is orthographic: fixed 4.2 world unit horizontal width, both cases fit.
bpy.ops.object.camera_add(location=(1.8,-6.8,2.5));cam=bpy.context.object;cam.rotation_euler=(Vector((.35,0,0))-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.type='ORTHO';cam.data.ortho_scale=4.2;scene.camera=cam
bpy.ops.render.render(write_still=True)
scene.render.image_settings.file_format='OPEN_EXR';scene.render.image_settings.color_depth='32';bpy.data.images['Render Result'].save_render(str(a.out.with_suffix('.exr')),scene=scene)
