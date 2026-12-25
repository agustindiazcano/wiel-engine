"""Matched neutral decorative stone tray visualization; CPU Blender."""
import bpy, math, random,json,sys
from pathlib import Path
from mathutils import Vector
args=sys.argv[sys.argv.index('--')+1:];p=Path(args[0]);mode=args[1];w,h,spp=map(int,args[2:])
q=json.loads((p/'states.json').read_text());W,H=q['size'];items=q['sets'][mode]
bpy.ops.wm.read_factory_settings(use_empty=True);s=bpy.context.scene;s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=spp;s.cycles.seed=443;s.cycles.use_denoising=False;s.cycles.max_bounces=7;s.render.resolution_x=w;s.render.resolution_y=h;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.world=bpy.data.worlds.new('studio');s.world.use_nodes=True;s.world.node_tree.nodes.get('Background').inputs[0].default_value=(.12,.16,.21,1);s.world.node_tree.nodes.get('Background').inputs[1].default_value=.23;s.view_settings.view_transform='AgX';s.view_settings.look='AgX - Medium High Contrast';s.view_settings.exposure=-1.25
def mat(name,c,rough,metal=0,grain=False):
 m=bpy.data.materials.new(name);m.use_nodes=True;nd=m.node_tree.nodes;lk=m.node_tree.links;b=nd.get('Principled BSDF');b.inputs['Base Color'].default_value=(*c,1);b.inputs['Roughness'].default_value=rough;b.inputs['Metallic'].default_value=metal
 if grain:
  tex=nd.new('ShaderNodeTexNoise');tex.inputs['Scale'].default_value=95.;tex.inputs['Detail'].default_value=5;tex.inputs['Roughness'].default_value=.68
  cord=nd.new('ShaderNodeTexCoord');lk.new(cord.outputs['Object'],tex.inputs['Vector'])
  ramp=nd.new('ShaderNodeValToRGB');ramp.color_ramp.elements[0].position=.22;ramp.color_ramp.elements[0].color=(*(v*.58 for v in c),1);ramp.color_ramp.elements[1].position=.78;ramp.color_ramp.elements[1].color=(*(min(1,v*1.5) for v in c),1);lk.new(tex.outputs['Fac'],ramp.inputs[0]);lk.new(ramp.outputs[0],b.inputs['Base Color'])
  bump=nd.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.22;bump.inputs['Distance'].default_value=.0009;lk.new(tex.outputs['Fac'],bump.inputs['Height']);lk.new(bump.outputs['Normal'],b.inputs['Normal'])
 return m
stone=[mat('Basalt',(.045,.055,.065),.48,grain=True),mat('Green-grey slate',(.056,.115,.090),.44,grain=True),mat('Sandstone',(.32,.17,.07),.54,grain=True),mat('Milk quartz',(.48,.44,.35),.40,grain=True),mat('Ironstone',(.30,.065,.035),.54,grain=True),mat('Storm grey',(.13,.20,.27),.46,grain=True)]
mortar=mat('Dark mineral grout',(.035,.042,.045),.72,grain=True);frame=mat('Satin bronze border',(.21,.105,.035),.36,.58,True);stage=mat('Charcoal studio',(.016,.023,.034),.5)
def cube(name,loc,dim,m,bv=.004):
 bpy.ops.mesh.primitive_cube_add(size=1,location=loc);o=bpy.context.object;o.name=name;o.dimensions=dim;bpy.ops.object.transform_apply(location=False,scale=True,rotation=False);o.data.materials.append(m)
 if bv:
  b=o.modifiers.new('Soft edges','BEVEL');b.width=bv;b.segments=3;o.modifiers.new('Weighted normals','WEIGHTED_NORMAL')
 return o
cube('Mosaic substrate',(0,0,.027),(W+.058,H+.058,.054),frame,.013)
cube('Cement surface',(0,0,.056),(W,H,.012),mortar,.004)
for x in [-W/2-.014,W/2+.014]:cube('Frame',(x,0,.068),(.025,H+.054,.032),frame,.005)
for y in [-H/2-.014,H/2+.014]:cube('Frame',(0,y,.068),(W,.025,.032),frame,.005)
# Real finite pebble surface: a smoothly irregular bounded ellipsoid,
# never extends outside its assigned bounding disk (orthogonal rotation).
rng=random.Random(714)
for i,d in enumerate(items):
 r=d['radius'];a=rng.uniform(.84,.99);b=rng.uniform(.76,.98);height=r*rng.uniform(.34,.58);rot=rng.uniform(0,math.tau); phase=[rng.uniform(0,math.tau) for _ in range(3)]
 col=rng.choices(range(6),weights=[3,2,2,2,1,3])[0]
 n=36;lat=18;verts=[(0,0,height)];faces=[]
 for j in range(1,lat):
  theta=math.pi*j/lat;st=math.sin(theta);ct=math.cos(theta)
  for k in range(n):
   phi=math.tau*k/n;pert=.89+.075*math.cos(3*phi+phase[0])*st+.035*math.sin(5*phi+phase[1])*st*st
   xx=r*pert*a*st*math.cos(phi);yy=r*pert*b*st*math.sin(phi);zz=height*ct*(.95+.05*math.cos(2*phi+phase[2])*st)
   verts.append((xx,yy,zz))
 verts.append((0,0,-height))
 for k in range(n):faces.append((0,1+k,1+(k+1)%n))
 for j in range(lat-2):
  z=1+j*n
  for k in range(n):faces.append((z+k,z+n+k,z+n+(k+1)%n,z+(k+1)%n))
 for k in range(n):faces.append((len(verts)-1,1+(lat-2)*n+(k+1)%n,1+(lat-2)*n+k))
 assert all(math.hypot(v[0],v[1])<=r+1e-12 for v in verts)
 mesh=bpy.data.meshes.new('Stone-'+str(i));mesh.from_pydata(verts,[],faces);mesh.update();o=bpy.data.objects.new('Polished stone '+str(i),mesh);s.collection.objects.link(o);o.location=(d['x']-W/2,d['y']-H/2,.061+height*.13);o.rotation_euler.z=rot;mesh.materials.append(stone[col])
 for f in mesh.polygons:f.use_smooth=True
bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,-.008));bpy.context.object.data.materials.append(stage)
def light(name,loc,power,size,sizey,col):
 a=bpy.data.lights.new(name,'AREA');a.energy=power;a.shape='RECTANGLE';a.size=size;a.size_y=sizey;a.color=col;o=bpy.data.objects.new(name,a);s.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector((0,0,.06))-o.location).to_track_quat('-Z','Y').to_euler()
light('Large window',(-.65,-.6,1.5),220,1.2,.75,(1,.89,.76));light('Cool back fill',(.65,.7,1.15),160,1.1,.55,(.72,.86,1));light('Neutral front',(.2,-1.5,.6),35,.7,1.1,(.93,.96,1))
bpy.ops.object.camera_add(location=(.40,-1.45,2.05));cam=bpy.context.object;cam.rotation_euler=(Vector((0,0,.05))-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.type='ORTHO';cam.data.ortho_scale=1.61;s.camera=cam
s.render.filepath=str(p/f'{mode}-{w}.png');bpy.ops.render.render(write_still=True)
