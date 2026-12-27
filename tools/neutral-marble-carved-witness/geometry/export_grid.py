import argparse,numpy as np
from adaptive_profile import Profile,adaptive,mesh
from benchmark import KNOTS,BANDS
p=argparse.ArgumentParser();p.add_argument('output');p.add_argument('--tolerance-um',type=float,default=300);a=p.parse_args()
profile=Profile(KNOTS,BANDS);z,th,e,_=adaptive(profile,a.tolerance_um*1e-6);v,f=mesh(profile,z,th)
np.savez_compressed(a.output,z=z,theta=th,vertices=v.astype(np.float32),faces=f,certificate_m=e)
