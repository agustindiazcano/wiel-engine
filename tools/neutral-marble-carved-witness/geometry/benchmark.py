import json,time,numpy as np
from adaptive_profile import Profile,adaptive,mesh,dense_witness
from collections import Counter

KNOTS=[(0,.104),(.004,.110),(.010,.113),(.020,.113),(.024,.108),(.030,.097),(.036,.082),(.044,.072),(.052,.069),(.060,.073),(.069,.082),(.076,.084),(.083,.076),(.093,.066),(.105,.064),(.125,.065),(.185,.068),(.235,.066),(.247,.065),(.253,.069),(.259,.078),(.265,.081),(.272,.075),(.282,.078),(.293,.092),(.305,.106),(.315,.113),(.322,.111),(.327,.104),(.335,.114),(.343,.119),(.353,.119),(.360,.114),(.366,.106)]
BANDS=[(.009,.098,.023,.255,.024),(.004,.275,.018,.328,.018)]
def audit(v,f):
    e=np.sort(np.concatenate((f[:,[0,1]],f[:,[1,2]],f[:,[2,0]])),axis=1);_,counts=np.unique(e,axis=0,return_counts=True)
    tri=v[f];ar=np.linalg.norm(np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]),axis=1)/2
    vol=float(np.einsum('ij,ij->i',tri[:,0],np.cross(tri[:,1],tri[:,2])).sum()/6)
    return {'vertices':len(v),'triangles':len(f),'closed_edge_incidence2':bool(np.all(counts==2)),'euler':int(len(v)-len(counts)+len(f)),'min_area_m2':float(ar.min()),'signed_volume_m3':vol}
def run():
    p=Profile(KNOTS,BANDS);base_z=np.concatenate([np.linspace(p.z[j],p.z[j+1],max(4,int(np.ceil(p.h[j]/.0014)))+1)[:-1] for j in range(len(p.h))]+[[p.z[-1]]])
    base_t=np.arange(192)*2*np.pi/192
    bv,bf=mesh(p,base_z,base_t);base=audit(bv,bf);base.update(dense_witness(p,base_z,base_t,7))
    base['rings']=len(base_z);base['theta_samples']=len(base_t)
    out=[]
    for tol in [.00015,.0002,.0003,.0005,.00075]:
        t=time.perf_counter();z,th,certificate,_=adaptive(p,tol);v,f=mesh(p,z,th);dt=time.perf_counter()-t
        r=audit(v,f);r.update(dense_witness(p,z,th,9));r.update({'tol_m':tol,'certified_max_chord_m':certificate,'rings':len(z),'theta_samples':len(th),'generation_s':dt,'relative_volume':r['signed_volume_m3']/base['signed_volume_m3']-1,'triangle_reduction':1-r['triangles']/base['triangles']})
        assert r['max_error_m']<=certificate+1e-12 and certificate<=tol and r['closed_edge_incidence2'] and r['euler']==2
        out.append(r)
    return {'scope':'Neutral carved fluted profile analytic parameter-space bound plus dense independent triangle interpolation samples; no visual or game FPS claim.', 'baseline':base,'adaptive':out}
if __name__=='__main__':print(json.dumps(run(),indent=2))
