"""Neutral nacre-inspired decorative pearl; Blender offline optics preview.
The view-angle color LUT is an approximate shader proxy, not a full multilayer BSDF.
"""
import bpy, math, struct, argparse, sys, json, hashlib
from pathlib import Path
from mathutils import Vector
p=argparse.ArgumentParser();p.add_argument('--lut',required=True,type=Path);p.add_argument('--out',required=True,type=Path);p.add_argument('--size',type=int,default=900);p.add_argument('--samples',type=int,default=64);p.add_argument('--packed',action='store_true');p.add_argument('--shape',choices=['pearl','shell'],default='pearl');p.add_argument('--mode',choices=['single','coherent','fine','medium','compact','plain'],required=True);a=p.parse_args(sys.argv[sys.argv.index('--')+1:]);a.out.parent.mkdir(parents=True,exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True);sc=bpy.context.scene;sc.render.engine='CYCLES';sc.cycles.samples=a.samples;sc.cycles.use_denoising=False;sc.cycles.adaptive_threshold=.022;sc.cycles.max_bounces=8;sc.cycles.diffuse_bounces=3;sc.cycles.glossy_bounces=5;sc.render.resolution_x=a.size;sc.render.resolution_y=a.size;sc.render.resolution_percentage=100;sc.render.image_settings.file_format='PNG';sc.view_settings.view_transform='AgX';sc.world=bpy.data.worlds.new('Studio');sc.world.use_nodes=True;sc.world.node_tree.nodes['Background'].inputs[0].default_value=(.31,.34,.39,1);sc.world.node_tree.nodes['Background'].inputs[1].default_value=.36

def basic(name,color,rough):
 m=bpy.data.materials.new(name);m.use_nodes=True;n=m.node_tree.nodes['Principled BSDF'];n.inputs['Base Color'].default_value=(*color,1);n.inputs['Roughness'].default_value=rough;return m

def pfm(path):
 with path.open('rb') as f:
  assert f.readline().strip()==b'PF';w,h=map(int,f.readline().split());assert f.readline().strip()==b'-1.0';data=struct.unpack('<'+'f'*(w*h*3),f.read())
 im=bpy.data.images.new(path.stem,width=w,height=h,alpha=True,float_buffer=True);im.colorspace_settings.name='Non-Color';im.pixels.foreach_set([v for i in range(w*h) for v in (*data[i*3:i*3+3],1.)]);im.update();return im,w,h

def half_image(path):
 meta=json.loads(path.with_suffix('.json').read_text());data=path.read_bytes();w,h=meta['width'],meta['height'];stride=meta['aligned_bytes_per_row']
 if meta['format']!='rgba16float' or len(data)!=h*stride or hashlib.sha256(data).hexdigest()!=meta['sha256'] or stride<w*8:raise ValueError('invalid packed LUT')
 pixels=[]
 for y in range(h):pixels.extend(x for rgba in struct.iter_unpack('<eeee',data[y*stride:y*stride+w*8]) for x in rgba)
 im=bpy.data.images.new(path.stem,width=w,height=h,alpha=True,float_buffer=True);im.colorspace_settings.name='Non-Color';im.pixels.foreach_set(pixels);im.update();return im,w,h

m=bpy.data.materials.new('Layered optical material');m.use_nodes=True;nt=m.node_tree;nt.nodes.clear();n=nt.nodes;l=nt.links
out=n.new('ShaderNodeOutputMaterial');mix=n.new('ShaderNodeMixShader');mix.inputs[0].default_value=.81;l.new(mix.outputs[0],out.inputs['Surface'])
diff=n.new('ShaderNodeBsdfDiffuse');diff.inputs['Color'].default_value=(.24,.23,.22,1);diff.inputs['Roughness'].default_value=.4;l.new(diff.outputs[0],mix.inputs[1]);spec=n.new('ShaderNodeBsdfAnisotropic');spec.inputs['Roughness'].default_value=.19;l.new(spec.outputs[0],mix.inputs[2]);spec.inputs['Color'].default_value=(.19,.19,.19,1)
geo=n.new('ShaderNodeNewGeometry');coord=n.new('ShaderNodeTexCoord')
def math1(op,x,y=None):
 q=n.new('ShaderNodeMath');q.operation=op
 for i,val in enumerate((x,y)):
  if val is None:continue
  if isinstance(val,(float,int)):q.inputs[i].default_value=val
  else:l.new(val,q.inputs[i])
 return q.outputs[0]
# Surface relief from subtle coherent growth bands. No decorative rainbow ramp.
sep=n.new('ShaderNodeSeparateXYZ');l.new(coord.outputs['Generated'],sep.inputs[0]);texture=n.new('ShaderNodeTexNoise');l.new(coord.outputs['Generated'],texture.inputs['Vector']);texture.inputs['Scale'].default_value=4.2;texture.inputs['Detail'].default_value=2.8;texture.inputs['Roughness'].default_value=.65
bandphase=math1('ADD',math1('MULTIPLY',sep.outputs['Z'],79.),math1('MULTIPLY',texture.outputs['Fac'],11.0));band=math1('SINE',bandphase)
# Thickness axis 300–450 nm; broad waviness rather than fake spectral hue ramps.
thick=math1('ADD',math1('MULTIPLY',texture.outputs['Fac'],.56),math1('ADD',.25,math1('MULTIPLY',band,.075)))
geo_noise=n.new('ShaderNodeTexNoise');l.new(coord.outputs['Generated'],geo_noise.inputs['Vector']);geo_noise.inputs['Scale'].default_value=42.;geo_noise.inputs['Detail'].default_value=3.0
fine=math1('ADD',math1('MULTIPLY',geo_noise.outputs['Fac'],.6),math1('MULTIPLY',band,.09));bump=n.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.10;bump.inputs['Distance'].default_value=.017;l.new(fine,bump.inputs['Height']);l.new(bump.outputs['Normal'],spec.inputs['Normal']);l.new(bump.outputs['Normal'],diff.inputs['Normal'])
if a.mode!='plain':
 im,w,h=half_image(a.lut/(a.mode+'.rgba16f')) if a.packed else pfm(a.lut/(a.mode+'.pfm'));v=n.new('ShaderNodeVectorMath');v.operation='DOT_PRODUCT';l.new(geo.outputs['Incoming'],v.inputs[0]);l.new(bump.outputs['Normal'],v.inputs[1]);ct=math1('ABSOLUTE',v.outputs['Value'])
 # Coordinate map from exact node-grid interpolation to texel centers.
 u=math1('ADD',math1('MULTIPLY',ct,(w-1)/w),.5/w);vv=math1('ADD',math1('MULTIPLY',thick,(h-1)/h),.5/h);combine=n.new('ShaderNodeCombineXYZ');l.new(u,combine.inputs['X']);l.new(vv,combine.inputs['Y']);tex=n.new('ShaderNodeTexImage');tex.image=im;tex.extension='EXTEND';tex.interpolation='Linear';l.new(combine.outputs[0],tex.inputs['Vector']);l.new(tex.outputs['Color'],spec.inputs['Color'])
# Softly baroque cabochon geometry, smooth but not perfectly spherical. Coherent
# deformation is identical across variants. Real reference: GIA Fig. 39 B/D.
if a.shape=='pearl':
 bpy.ops.mesh.primitive_uv_sphere_add(segments=192,ring_count=96,radius=1.0);pearl=bpy.context.object;pearl.name='Nacre-inspired decorative cabochon'
 for v in pearl.data.vertices:
  x,y,z=v.co;f=1.+.012*math.sin(4*x+2*z)*math.cos(5*y-2*z)+.005*math.sin(9*z+2*y);v.co=(x*f*1.035,y*f*.99,z*f*.97)
 pearl.location=(0,0,.967)
else:
 # An independent decorative oval shell fragment, not a reconstructed species.
 # Thickness and the rounded rim remain geometry, while optical color uses the same LUT.
 verts=[(0,0,.075)];faces=[];rings=96;segments=192
 for i in range(1,rings+1):
  r=i/rings
  for k in range(segments):
   phi=2*math.pi*k/segments;edge=1.+.052*math.sin(3*phi+.8)+.035*math.sin(7*phi-1.2)+.018*math.sin(11*phi+.3);rr=r*edge
   x=1.22*rr*math.cos(phi);y=.84*rr*math.sin(phi);z=.075+.30*r*r+.028*math.sin(phi*4+2*r)*r*r+.008*math.sin(39*r+3*math.sin(phi))*r*r
   verts.append((x,y,z))
 for k in range(segments):faces.append((0,1+k,1+(k+1)%segments))
 for i in range(rings-1):
  for k in range(segments):
   u=1+i*segments+k;v=1+i*segments+(k+1)%segments;faces.append((u,u+segments,v+segments,v))
 mesh=bpy.data.meshes.new('Irregular decorative shell cross-section');mesh.from_pydata(verts,[],faces);mesh.update();pearl=bpy.data.objects.new('Decorative nacre shell fragment',mesh);sc.collection.objects.link(pearl);mod=pearl.modifiers.new('Real edge thickness','SOLIDIFY');mod.thickness=.035;mod=pearl.modifiers.new('Rounded edge','BEVEL');mod.width=.010;mod.segments=3
pearl.data.materials.append(m)
for face in pearl.data.polygons:face.use_smooth=True
# Neutral stage, no logos or other assets.
bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,-.018));bpy.context.object.data.materials.append(basic('graphite stage',(.017,.022,.029),.48))
def area(name,loc,power,sx,sy,color,target=(0,0,.9)):
 d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='RECTANGLE';d.size=sx;d.size_y=sy;d.color=color;o=bpy.data.objects.new(name,d);sc.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
area('main soft box',(-2.2,-3.3,5.2),540,3.8,2.8,(1,.95,.86));area('long strip',(3.2,-1.6,2.2),245,1.9,3.4,(.75,.86,1.));area('rim',(0,3.0,3.2),280,2.8,1.4,(.94,1.,1.))
cd=bpy.data.cameras.new('Studio camera');cam=bpy.data.objects.new('Camera',cd);sc.collection.objects.link(cam);sc.camera=cam;cam.location=(3.4,-5.6,3.0) if a.shape=='pearl' else (2.2,-3.0,4.5);target=(0,0,.86) if a.shape=='pearl' else (0,0,.22);cam.rotation_euler=(Vector(target)-cam.location).to_track_quat('-Z','Y').to_euler();cd.type='ORTHO';cd.ortho_scale=2.75 if a.shape=='pearl' else 2.95;sc.render.filepath=str(a.out);bpy.ops.render.render(write_still=True)
