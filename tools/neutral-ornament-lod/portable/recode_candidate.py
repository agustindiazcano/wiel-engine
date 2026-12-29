"""Construct a separate recoded glTF staging copy and GLB; no source mutation."""
import argparse, json, shutil
from pathlib import Path
from pack_glb import pack
from optimize_jpeg import optimize

def main():
    p=argparse.ArgumentParser();p.add_argument('gltf',type=Path);p.add_argument('stage',type=Path);p.add_argument('output',type=Path);p.add_argument('--asset-root',type=Path,required=True);p.add_argument('--jpegtran',type=Path,required=True);a=p.parse_args()
    source=a.gltf.resolve();root=a.asset_root.resolve();stage=a.stage.resolve();stage.mkdir(parents=True,exist_ok=False)
    if not source.is_relative_to(root): raise ValueError('source outside root')
    j=json.loads(source.read_text()); assert len(j['buffers'])==1
    def path(uri):
        p=(source.parent/uri).resolve()
        if not p.is_relative_to(root): raise ValueError('external file outside root')
        return p
    shutil.copyfile(path(j['buffers'][0]['uri']),stage/'mesh.bin');j['buffers'][0]['uri']='mesh.bin'
    recodes=[]
    for idx,img in enumerate(j['images']):
        p=path(img['uri']);name=f'image-{idx}.jpg'; recodes.append(optimize(p,stage/name,a.jpegtran,True));img['uri']=name
    (stage/'asset.gltf').write_text(json.dumps(j,separators=(',',':')))
    print(json.dumps({'recodes':recodes,'packed':pack(stage/'asset.gltf',a.output)},indent=2))
if __name__=='__main__':main()
