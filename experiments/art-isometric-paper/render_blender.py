"""Studio still of original decorative paper art, no manufacturing or structural claim."""
import bpy,math,sys
from pathlib import Path
from mathutils import Vector
sys.path.insert(0,str(Path(__file__).parent))
from origami import mesh
args=sys.argv[sys.argv.index('--')+1:];out=Path(args[0]);mode=args[1]
if mode not in ('flat','rigid','height-only'):raise ValueError(mode)
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
s=bpy.context.scene;s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=64;s.cycles.use_denoising=False;s.cycles.seed=19;s.cycles.max_bounces=5
s.render.resolution_x=940;s.render.resolution_y=820;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG'
s.world.color=(.065,.065,.065);s.view_settings.view_transform='AgX';s.view_settings.look='AgX - Medium High Contrast'
def mat(name,col,rough,metal=0):
    m=bpy.data.materials.new(name);m.use_nodes=True;b=m.node_tree.nodes.get('Principled BSDF');b.inputs['Base Color'].default_value=(*col,1);b.inputs['Roughness'].default_value=rough;b.inputs['Metallic'].default_value=metal;return m,b
paper,b=mat('Washi paper and mineral print',(.48,.48,.4),.63)
b.inputs['Subsurface Weight'].default_value=.025;b.inputs['Subsurface Radius'].default_value=(.5,.32,.17);b.inputs['Sheen Weight'].default_value=.14
n=paper.node_tree.nodes;l=paper.node_tree.links;uv=n.new('ShaderNodeTexCoord')
# Original flowing ink design in the rest sheet; not a radial bullseye.
# A smooth bent wave coordinate creates broad mineral-blue bands and thin brass lines.
sep=n.new('ShaderNodeSeparateXYZ');l.new(uv.outputs['UV'],sep.inputs[0])
def calc(op,a,b=None):
    nd=n.new('ShaderNodeMath');nd.operation=op
    for j,x in enumerate((a,b)):
        if x is None:continue
        if isinstance(x,(int,float)):nd.inputs[j].default_value=x
        else:l.new(x,nd.inputs[j])
    return nd.outputs[0]
x,y=sep.outputs['X'],sep.outputs['Y']
q=calc('ADD',calc('MULTIPLY',x,28),calc('MULTIPLY',y,11))
q=calc('ADD',q,calc('MULTIPLY',calc('SINE',calc('ADD',calc('MULTIPLY',y,12),calc('MULTIPLY',x,3))),2.9))
q=calc('ADD',q,calc('MULTIPLY',calc('SINE',calc('ADD',calc('MULTIPLY',x,15),calc('MULTIPLY',y,5))),.8))
vprint=calc('SINE',q)
ramp=n.new('ShaderNodeValToRGB');ramp.color_ramp.elements.remove(ramp.color_ramp.elements[1])
colors=[(0,(.012,.047,.096,1)),(.27,(.035,.115,.21,1)),(.43,(.52,.27,.061,1)),(.49,(.72,.51,.19,1)),(.54,(.65,.61,.46,1)),(.64,(.79,.75,.63,1)),(1,(.82,.77,.65,1))]
for i,(pos,col) in enumerate(colors):
    e=ramp.color_ramp.elements[0] if i==0 else ramp.color_ramp.elements.new(pos);e.position=pos;e.color=col
l.new(vprint,ramp.inputs[0]);l.new(ramp.outputs[0],b.inputs['Base Color'])
noise=n.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=360;noise.inputs['Detail'].default_value=2.5;l.new(uv.outputs['UV'],noise.inputs[0])
bump=n.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.16;bump.inputs['Distance'].default_value=.0012;l.new(noise.outputs['Fac'],bump.inputs['Height']);l.new(bump.outputs[0],b.inputs['Normal'])
# Use original rest coordinates for printed ink so stretch changes only if geometry stretches.
nx,ny=12,10;verts,faces=mesh(nx,ny,mode=mode);rest,_=mesh(nx,ny,mode='flat')
cx=(max(p[0] for p in verts)+min(p[0] for p in verts))/2;cy=(max(p[1] for p in verts)+min(p[1] for p in verts))/2
v=[(x-cx,y-cy,z+.045) for x,y,z in verts]
d=bpy.data.meshes.new('Shared origami art surface');d.from_pydata(v,[],faces);d.update();d.materials.append(paper)
layer=d.uv_layers.new(name='Rest material UV')
rx=max(p[0] for p in rest);ry=max(p[1] for p in rest)
for face in d.polygons:
    face.use_smooth=False
    for li in face.loop_indices:
        x,y,z=rest[d.loops[li].vertex_index];layer.data[li].uv=(x/rx,y/ry)
o=bpy.data.objects.new('Paper art',d);bpy.context.collection.objects.link(o)
solid=o.modifiers.new('Visual paper thickness','SOLIDIFY');solid.thickness=.002;solid.offset=-1;solid.use_even_offset=True
floor,fb=mat('Dark gallery tabletop',(.028,.035,.046),.45)
bpy.ops.mesh.primitive_plane_add(size=200);bpy.context.object.data.materials.append(floor)
def area(name,loc,power,size,sizey,col):
    d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='RECTANGLE';d.size=size;d.size_y=sizey;d.color=col
    ob=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(ob);ob.location=loc;ob.rotation_euler=(Vector((0,0,.1))-ob.location).to_track_quat('-Z','Y').to_euler()
area('Warm grazing',(-3,-2,4),330,2.2,2.2,(1,.92,.8));area('Soft fill',(3,-1,4),115,3,2.5,(.79,.91,1));area('Edge',(0,3,2.1),160,3,.8,(1,.96,.88))
bpy.ops.object.camera_add(location=(2.6,-4.3,5.35));cam=bpy.context.object;cam.rotation_euler=(Vector((0,0,.1))-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.type='ORTHO';cam.data.ortho_scale=4.35;s.camera=cam
s.render.filepath=str(out/f'{mode}.png');bpy.ops.render.render(write_still=True)
