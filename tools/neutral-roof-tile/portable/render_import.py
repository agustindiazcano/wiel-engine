"""Check actual standalone GLB import and appearance in Blender 4.3 Cycles."""
import bpy,sys,pathlib,math,json
from mathutils import Vector
P=pathlib.Path(__file__).resolve().parent
args=sys.argv[sys.argv.index('--')+1:];arm=args[0]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(P/f'Roof-PBR-{arm}.glb'))
tiles=[o for o in bpy.context.scene.objects if o.type=='MESH']
assert len(tiles)==105
for x in tiles: x.data.calc_loop_triangles()
unique={x.data.as_pointer():x.data for x in tiles}
assert sum(len(x.data.loop_triangles) for x in tiles)==115080
s=bpy.context.scene
def area(name,loc,target,sx,sy,power,color):
 d=bpy.data.lights.new(name,'AREA');d.shape='RECTANGLE';d.size=sx;d.size_y=sy;d.energy=power;d.color=color;o=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
area('Daylight',(-2,-1,3.6),(0,1,.5),1.55,2.0,370,(1,.89,.75));area('Sky',(2.6,1.2,3),(0,1,.5),4.2,3.2,165,(.77,.88,1));area('Rim',(-1,3.5,3),(0,1,.5),2.4,1.4,125,(1,.95,.87))
s.world=bpy.data.worlds.new('Sky');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Color'].default_value=(.40,.45,.52,1);s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=.24
cm=bpy.data.cameras.new('Camera');ob=bpy.data.objects.new('Camera',cm);bpy.context.collection.objects.link(ob);s.camera=ob;cm.type='ORTHO';cm.ortho_scale=.78
ob.location=(.85,-.55,.78);ang=math.radians(24);aim=(.08,.48*math.cos(ang)-.045*math.sin(ang),.48*math.sin(ang)+.045*math.cos(ang));ob.rotation_euler=(Vector(aim)-ob.location).to_track_quat('-Z','Y').to_euler()
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=64;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=False;s.cycles.seed=91;s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=640;s.render.resolution_y=480;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.view_settings.view_transform='AgX';s.view_settings.exposure=-.15
s.render.filepath=str(P/f'PBR-{arm}-macro.png');bpy.ops.render.render(write_still=True)
(P/f'import-{arm}.json').write_text(json.dumps({'observed_nodes':len(tiles),'mesh_data_ids':len(unique),'evaluated_triangles':sum(len(x.data.loop_triangles) for x in tiles),'loaded_images':[{'name':i.name,'size':list(i.size)} for i in bpy.data.images if i.size[0]>16]},indent=2))
