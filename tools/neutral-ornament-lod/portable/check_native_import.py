"""Blender CPU import verification of neutral stand-alone GLB variants."""
import bpy, sys, numpy as np, json, hashlib
from pathlib import Path

def sha(x):return hashlib.sha256(np.ascontiguousarray(x).tobytes()).hexdigest()
def import_check(path):
    bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath=str(path)); bpy.context.view_layer.update()
    o=[o for o in bpy.context.scene.objects if o.type=='MESH']; assert len(o)==1; o=o[0];m=o.data;m.calc_loop_triangles()
    verts=np.array([tuple(o.matrix_world@v.co) for v in m.vertices],np.float64)
    faces=np.array([t.vertices[:] for t in m.loop_triangles],np.int32)
    normals=np.array([v.vector[:] for v in m.corner_normals],np.float32)
    uv=np.array([tuple(v.uv) for v in m.uv_layers.active.data],np.float32)
    ims=[]
    for img in bpy.data.images:
        if img.name in ('Render Result','Viewer Node'):continue
        data=np.empty(len(img.pixels),dtype=np.float32);img.pixels.foreach_get(data)
        ims.append({'name':img.name,'size':list(img.size),'colorspace':img.colorspace_settings.name,'float_sha256':sha(data),'min':float(data.min()),'max':float(data.max())})
    mats=[]
    for mat in m.materials:
        tree=mat.node_tree
        mats.append({'name':mat.name,'nodes':sorted((n.name,n.type,n.image.name if n.type=='TEX_IMAGE' else '') for n in tree.nodes),'links':sorted((l.from_node.name,l.from_socket.name,l.to_node.name,l.to_socket.name) for l in tree.links)})
    return {'verts':len(verts),'triangles':len(faces),'positions':sha(verts),'faces':sha(faces),'normals':sha(normals),'uv':sha(uv),'images':sorted(ims,key=lambda x:x['name']),'materials':mats}
args=sys.argv[sys.argv.index('--')+1:];a,b=map(Path,args[:2]);output=Path(args[2]);x,y=import_check(a),import_check(b)
output.write_text(json.dumps({'source':x,'candidate':y,'exact':x==y},indent=2)); assert x==y
