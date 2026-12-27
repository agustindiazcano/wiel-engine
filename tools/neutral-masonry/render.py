import bpy,sys,math,time,json,numpy as np
from pathlib import Path
from mathutils import Vector
root=Path(__file__).parent
variant,view=sys.argv[sys.argv.index('--')+1:]
assert variant in ('flat','naive','corrected','dense','matte','filtered')
assert view in ('front','grazing')
bpy.ops.wm.read_factory_settings(use_empty=True);s=bpy.context.scene;s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=32;s.cycles.use_denoising=False;s.cycles.max_bounces=5;s.cycles.seed=6207
s.render.resolution_x=1024;s.render.resolution_y=768;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.view_settings.view_transform='AgX';s.view_settings.exposure=-.2
w=bpy.data.worlds.new('Studio');s.world=w;w.use_nodes=True;w.node_tree.nodes.get('Background').inputs[0].default_value=(.12,.16,.20,1);w.node_tree.nodes.get('Background').inputs[1].default_value=.20
def material(name,base,rough):
 m=bpy.data.materials.new(name);m.use_nodes=True;p=m.node_tree.nodes.get('Principled BSDF');p.inputs['Base Color'].default_value=(*base,1);p.inputs['Roughness'].default_value=rough;return m
wall=material('CC0 Slumped Mortar Brick',(.18,.15,.11),.75)
n=wall.node_tree.nodes;l=wall.node_tree.links;p=n.get('Principled BSDF')
uv=n.new('ShaderNodeTexCoord')
def tex(path,colour=False):
 q=n.new('ShaderNodeTexImage');q.image=bpy.data.images.load(str(path),check_existing=True);q.image.colorspace_settings.name='sRGB' if colour else 'Non-Color';q.extension='REPEAT';l.new(uv.outputs['UV'],q.inputs['Vector']);return q
if variant!='matte':
 l.new(tex(root/'source/diff.jpg',True).outputs['Color'],p.inputs['Base Color'])
 l.new(tex(root/'source/rough.jpg').outputs['Color'],p.inputs['Roughness'])
 mode=n.new('ShaderNodeNormalMap');mode.space='OBJECT' if variant in ('corrected','dense','filtered') else 'TANGENT';mode.inputs['Strength'].default_value=1
 normal_path=root/'results/object-normal.png' if variant in ('corrected','dense','filtered') else root/'source/nor_gl.jpg'
 l.new(tex(normal_path).outputs['Color'],mode.inputs['Color']);l.new(mode.outputs['Normal'],p.inputs['Normal'])
if variant in ('flat','matte'):xs=ys=np.array([0,1024]);z=np.zeros((2,2))
else:
 a=np.load(root/'results'/('uniform257.npz' if variant=='dense' else ('filtered65.npz' if variant=='filtered' else 'uniform65.npz')));xs=a['xs'];ys=a['ys'];z=a['heights']
N=1024;S=1.77;nr,nc=z.shape
verts=[((x/N-.5)*S,(y/N-.5)*S,float(z[i,j])) for i,y in enumerate(ys) for j,x in enumerate(xs)]
faces=[]
for i in range(nr-1):
 for j in range(nc-1):
  a=i*nc+j;faces.extend([(a,a+1,a+nc+1),(a,a+nc+1,a+nc)])
m=bpy.data.meshes.new('Solid decorative facing surface');m.from_pydata(verts,[],faces);m.update();o=bpy.data.objects.new('Masonry tile sample',m);s.collection.objects.link(o);o.rotation_euler[0]=math.pi/2;o.location=(0,0,1.0);m.materials.append(wall)
uvl=m.uv_layers.new(name='metric UV')
for poly in m.polygons:
 poly.use_smooth=False
 for i in poly.loop_indices:
  vi=m.loops[i].vertex_index;a,b=divmod(vi,nc);uvl.data[i].uv=((xs[b]+.5)/N,(ys[a]+.5)/N)
def cube(name,loc,dim,ma,bevel=.008):
 bpy.ops.mesh.primitive_cube_add(size=1,location=loc);b=bpy.context.object;b.name=name;b.dimensions=dim;bpy.ops.object.transform_apply(location=False,rotation=False,scale=True);b.data.materials.append(ma)
 if bevel:
  mod=b.modifiers.new('Edge radius','BEVEL');mod.width=bevel;mod.segments=2;b.modifiers.new('Normals','WEIGHTED_NORMAL')
 return b
back=material('Inert warm backing',(.18,.14,.105),.82);floor=material('Gallery floor',(.055,.065,.075),.72)
cube('Inert backing', (0,.061,1.0),(S+.008,.106,S+.008),back,.004)
cube('Gallery floor',(0,0,-.045),(12,12,.09),floor,.008)
cube('Display plinth',(0,.04,.058),(1.97,.43,.116),floor,.01)
def area(loc,target,power,width,height,col):
 bpy.ops.object.light_add(type='AREA',location=loc);a=bpy.context.object;a.data.energy=power;a.data.shape='RECTANGLE';a.data.size=width;a.data.size_y=height;a.data.color=col;a.rotation_euler=(Vector(target)-a.location).to_track_quat('-Z','Y').to_euler()
# Grazing source from left reveals relief, broad fill for readable material.
area((-2.6,-.57,2.05),(0,0,1.05),540,.30,1.6,(1,.91,.79))
area((1.2,-2.4,2.7),(0,0,1.05),130,1.75,2.1,(.76,.86,1.0))
area((.3,.25,2.9),(0,0,1.1),125,.8,.75,(1,.97,.91))
bpy.ops.object.camera_add();c=bpy.context.object;s.camera=c;c.data.type='ORTHO'
if view=='front':c.location=(1.3,-3.8,2.1);target=(0,0,1.02);c.data.ortho_scale=2.17
else:c.location=(3.7,-1.5,1.81);target=(.08,0,1.09);c.data.ortho_scale=1.28
c.rotation_euler=(Vector(target)-c.location).to_track_quat('-Z','Y').to_euler()
s.render.filepath=str(root/'results'/f'{view}-{variant}.png')
t=time.monotonic();bpy.ops.render.render(write_still=True)
(root/'results'/f'{view}-{variant}.json').write_text(json.dumps(dict(triangles=len(faces),vertices=len(verts),render_seconds=time.monotonic()-t,variant=variant,view=view,source_repeat_m=S,scope='Independent neutral art specimen; illustrative height; CPU render, no game'),indent=2))
if view=='front' and variant=='corrected':
 bpy.ops.wm.save_as_mainfile(filepath=str(root/'results/corrected-wall.blend'))
