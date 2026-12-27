import sys,json,pathlib,numpy as np
P=pathlib.Path(__file__).parent;sys.path.insert(0,str(P.parent))
from came_union import build
from test_came_union import panel_centerlines
v,f,m=build(panel_centerlines(),.0061,.0017,.0063,.00105)
np.savez(P/'dense.npz',vertices=np.array(v,np.float64),faces=np.array(f,np.int32))
(P/'dense-metrics.json').write_text(json.dumps(m,indent=2));print(m)
