"""Independent ornate porcelain shade, same object/light/camera for comparison."""
import bpy, math, sys
from mathutils import Vector
from pathlib import Path
p=Path(sys.argv[sys.argv.index('--')+1]);mode=sys.argv[sys.argv.index('--')+2];size=int(sys.argv[sys.argv.index('--')+3]);samples=int(sys.argv[sys.argv.index('--')+4])
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene;sc.render.engine='CYCLES';sc.cycles.samples=samples;sc.cycles.seed=35;sc.cycles.use_denoising=False;sc.cycles.max_bounces=10
sc.render.resolution_x=size;sc.render.resolution_y=size;sc.render.resolution_percentage=100
sc.view_settings.view_transform='AgX';sc.view_settings.look='AgX - Medium High Contrast'
sc.world=bpy.data.worlds.new('studio');sc.world.use_nodes=True;sc.world.node_tree.nodes['Background'].inputs[0].default_value=(.10,.12,.16,1);sc.world.node_tree.nodes['Background'].inputs[1].default_value=.13
def mat(name,c,rough):
 m=bpy.data.materials.new(name);m.use_nodes=True;b=m.node_tree.nodes.get('Principled BSDF');b.inputs['Base Color'].default_value=(*c,1);b.inputs['Roughness'].default_value=rough
 return m,b
def mesh(name,v,f,m):
 b=bpy.data.meshes.new(name);b.from_pydata(v,[],f);b.update();o=bpy.data.objects.new(name,b);sc.collection.objects.link(o);o.data.materials.append(m)
 for poly in b.polygons: poly.use_smooth=True
 return o
def aim(o,t):o.rotation_euler=(Vector(t)-o.location).to_track_quat('-Z','Y').to_euler()
def area(name,loc,target,energy,color,size):
 l=bpy.data.lights.new(name,'AREA');l.energy=energy;l.color=color;l.shape='DISK';l.size=size;o=bpy.data.objects.new(name,l);sc.collection.objects.link(o);o.location=loc;aim(o,target)
cer,b=mat('Ivory glaze',(.86,.76,.61),.24)
b.inputs['IOR'].default_value=1.50;b.inputs['Coat Weight'].default_value=.24;b.inputs['Coat Roughness'].default_value=.18
b.inputs['Subsurface Weight'].default_value=1 if mode=='scattering' else 0
b.inputs['Subsurface Radius'].default_value=(1,.62,.34);b.inputs['Subsurface Scale'].default_value=.006
if hasattr(b,'subsurface_method'): b.subsurface_method='RANDOM_WALK'
# Subtle shallow decorative glaze texture; identical both modes.
n=cer.node_tree.nodes; l=cer.node_tree.links;tex=n.new('ShaderNodeTexNoise');tex.inputs['Scale'].default_value=145;tex.inputs['Detail'].default_value=2
bump=n.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.16;bump.inputs['Distance'].default_value=.00018;l.new(tex.outputs['Fac'],bump.inputs['Height']);l.new(bump.outputs['Normal'],b.inputs['Normal'])
N,M=192,136;V=[];F=[]
def radius(u,a):
 return .063+.034*math.sin(math.pi*u)**.78 + .006*u + .0045*math.cos(12*a+1.8*u)*math.sin(math.pi*u)**1.2
def th(u,a):
 # Continuous carved leaf pattern; thickness 2–6 mm, both exterior and interior positive.
 leaf=0.5+0.5*math.cos(6*a+2.4*math.sin(math.pi*u))
 veins=(.5+.5*math.cos(31*u-4*math.cos(6*a)))**4
 return .0018+.0062*(.20+.80*leaf)*(.36+.64*veins)*math.sin(math.pi*u)**2
for inner in (False,True):
 for j in range(M+1):
  u=j/M;z=.025+.235*u+(.004 if inner and j==0 else 0)
  for i in range(N):
   a=2*math.pi*i/N;r=radius(u,a)-(th(u,a) if inner else 0)
   V.append((r*math.cos(a),r*math.sin(a),z))
offset=N*(M+1)
for j in range(M):
 for i in range(N):
  a=j*N+i;c=j*N+(i+1)%N;d=c+N;e=a+N
  F.append((a,c,d,e));F.append((a+offset,e+offset,d+offset,c+offset))
for j in (0,M):
 for i in range(N):
  a=j*N+i;c=j*N+(i+1)%N
  F.append((a,c,c+offset,a+offset) if j==M else (a,a+offset,c+offset,c))
shade=mesh('Carved porcelain lantern',V,F,cer)
wood,_=mat('Dark walnut pedestal',(.06,.032,.019),.37);brass,bb=mat('Brushed brass collar',(.31,.18,.08),.27);bb.inputs['Metallic'].default_value=.8
def cyl(name,r,dep,z,m):
 bpy.ops.mesh.primitive_cylinder_add(vertices=128,radius=r,depth=dep,location=(0,0,z));o=bpy.context.object;o.name=name;o.data.materials.append(m);bev=o.modifiers.new('Soft milled edge','BEVEL');bev.width=.002;bev.segments=3;o.modifiers.new('Weighted normals','WEIGHTED_NORMAL')
cyl('base',.086,.022,.011,wood);cyl('brass ring',.068,.004,.024,brass)
ground,_=mat('blue charcoal',(.030,.045,.062),.43);bpy.ops.mesh.primitive_plane_add(size=4);bpy.context.object.data.materials.append(ground)
# Real interior source plus large neutral external area lights.
li=bpy.data.lights.new('warm interior','POINT');li.energy=1.1;li.color=(1,.62,.29);li.shadow_soft_size=.035;ob=bpy.data.objects.new('warm interior',li);sc.collection.objects.link(ob);ob.location=(0,0,.126)
area('soft key',(.35,-.35,.40),(0,0,.14),2.4,(.78,.87,1),.35)
area('cool rim',(-.26,.20,.34),(0,0,.15),5.0,(.68,.82,1),.25)
area('subtle fill',(-.40,-.30,.15),(0,0,.12),.6,(1,.92,.85),.25)
ca=bpy.data.cameras.new('camera');c=bpy.data.objects.new('camera',ca);sc.collection.objects.link(c);c.location=(.41,-.73,.29);aim(c,(0,0,.133));ca.type='ORTHO';ca.ortho_scale=.39;sc.camera=c
sc.render.image_settings.file_format='OPEN_EXR';sc.render.filepath=str(p/(mode+'-'+str(size)+'.exr'));bpy.ops.render.render(write_still=True)
