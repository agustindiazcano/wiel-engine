"""Generate source-only geometric candidate fixtures for neutral art preview."""
from pathlib import Path
import argparse,json,time
import numpy as np
from test_came_union import panel_centerlines
from resample import simplify_panel
from came_union import build

def generate(out,profile):
 paths=panel_centerlines();q,error=simplify_panel(paths);kw={'chamfer035':{'chamfer':.00035},'crown2':{'crown_width':.0015,'crown_drop':.0006,'crown_bands':2}}[profile]
 t=time.perf_counter();v,f,m=build(q,.0061,.0017,.0063,.00105,5e-6,4,**kw);m['wall_s']=time.perf_counter()-t;m['epsilon_m']=5e-5;m['max_chord_m']=error;m['quad_segs']=4
 np.savez(out/f'medallion-{profile}.npz',vertices=np.asarray(v),faces=np.asarray(f,dtype=np.int32));(out/f'medallion-{profile}-metrics.json').write_text(json.dumps(m,indent=2)+'\n');return m
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('output',type=Path);p.add_argument('profile',choices=['chamfer035','crown2']);a=p.parse_args();a.output.mkdir(exist_ok=True);print(generate(a.output,a.profile))
