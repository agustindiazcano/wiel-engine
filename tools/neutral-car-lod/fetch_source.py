"""Fetch pinned public data/licensed source for this independent static art study."""
import hashlib,urllib.request
from pathlib import Path
R=Path(__file__).parent
M='https://raw.githubusercontent.com/zeux/meshoptimizer/v1.3/'
C='https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/main/Models/CarConcept/glTF-Binary/CarConcept.glb'
S={
 'source/CarConcept.glb':(C,'c272098089d78c5cd9fd9f24ff50ee8acf8d932c55f2d55fc10adb6c8998966b',11778688),
 'meshopt-lib/meshoptimizer.h':(M+'src/meshoptimizer.h','e3688ef553f603391747895a5c221ef1528574cc7f8173782417a96cb531f61b',200000),
 'meshopt-lib/simplifier.cpp':(M+'src/simplifier.cpp','719303b6970398631e30724e8eebc6cd2e7e08b67fe8ab7cbf7eecafdaa08616',200000),
 'meshopt-lib/allocator.cpp':(M+'src/allocator.cpp','d2cc48691fe2f4c6d097bf7a766389cfb7f83ca14a5f747e3944332656d02254',20000),
 'meshopt-lib/LICENSE.md':(M+'LICENSE.md','f03037ca7bad1e3eb7f4a63fa6084a8baabd5ba30d3c239a9a7f35705d873e26',20000)}
if __name__=='__main__':
 (R/'results').mkdir(exist_ok=True)
 for name,(url,sha,cap) in S.items():
  p=R/name;p.parent.mkdir(parents=True,exist_ok=True)
  if p.exists():b=p.read_bytes()
  else:
   with urllib.request.urlopen(url,timeout=90) as r:b=r.read(cap+1)
  if len(b)>cap or hashlib.sha256(b).hexdigest()!=sha:raise RuntimeError(f'Unpinned bytes: {name}')
  if not p.exists():
   tmp=p.with_suffix('.tmp');tmp.write_bytes(b);tmp.replace(p)
  print(name,sha)
