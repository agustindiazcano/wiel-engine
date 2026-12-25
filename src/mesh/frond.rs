//! Seeded pinnate vegetation geometry. The model is a static illustration,
//! not a growth solver or a claim to reconstruct a particular species.
use glam::Vec3;
use crate::mesh::builder::{MeshBuilder, Rgb};
use crate::types::{MeshData, Vertex, MAT_FOLIAGE};

#[derive(Clone, Copy, Debug)]
pub struct Frond {
    pub seed: u32,
    pub length: f32,
    pub width: f32,
    pub pairs: u8,
}
impl Default for Frond {
    fn default() -> Self { Self { seed: 7, length: 1.5, width: 0.72, pairs: 14 } }
}
#[derive(Clone, Copy, Debug)]
pub enum Detail { Flat, Medium, Fine }
fn rachis(t: f32, l: f32) -> Vec3 {
    l * Vec3::new(0.035 * (t * 4.).sin() * t, t - 0.46*t*t*t, 0.58*t*t)
}
fn jitter(seed: u32, i: u32) -> f32 {
    let mut n = seed ^ i.wrapping_mul(0x9e3779b9);
    n ^= n >> 16; n=n.wrapping_mul(0x7feb352d); n^=n>>15;
    (n as f64 / u32::MAX as f64) as f32
}
/// Geometry is in metres, Y-up. Returns None on invalid/extreme parameters.
pub fn generate(spec: Frond, detail: Detail) -> Option<MeshData> {
    let Frond {seed,length:l,width:w,pairs}=spec;
    if !l.is_finite() || !w.is_finite() || !(0.05..=10.).contains(&l) ||
        !(0.02..=4.).contains(&w) || !(3..=24).contains(&pairs) { return None; }
    let stations=match detail { Detail::Flat=>2, Detail::Medium=>6, Detail::Fine=>14 };
    let mut stem=MeshBuilder::new(MAT_FOLIAGE);
    let path=(0..=20).map(|i| {
        let t=i as f32/20.;
        (rachis(t,l), l*(0.005*(1.-t)+0.0008), [0.24,0.28,0.045])
    }).collect::<Vec<_>>();
    stem.tube_c(&path,5,true);
    let mut mesh=stem.finish_raw();
    let mut leaflet = |base:Vec3, along:Vec3, across:Vec3, len:f32, half:f32, hue:f32, arch:f32| {
        let up=along.cross(across).normalize_or(Vec3::Y);
        let curved=!matches!(detail,Detail::Flat);
        let p=|s:f32,v:f32| {
            let env=(std::f32::consts::PI*s).sin().max(0.).powf(0.73);
            let ridge=if curved {half*0.38*env*(1.-v*v)} else {0.};
            let bend=if curved {len*arch*s*s} else {0.};
            let tooth=if curved {1.+0.055*(s*std::f32::consts::TAU*4.).sin()}else{1.};
            base+along*(len*s)+across*(half*env*v*tooth)+up*(ridge+bend)
        };
        let start=mesh.vertices.len() as u16;
        let color:Rgb=[0.035+hue*0.023,0.125+hue*0.085,0.015+hue*0.016];
        let mut vertex=|s:f32,v:f32| {
            let d=0.001;
            let a=p((s+d).min(1.),v)-p((s-d).max(0.),v);
            let sample=s.clamp(0.005,0.995);
            let b=p(sample,(v+d).min(1.))-p(sample,(v-d).max(-1.));
            let n=a.cross(b).normalize_or(up);
            let k=0.82+0.18*(1.-v.abs())+0.10*s;
            mesh.vertices.push(Vertex::pack_full(p(s,v).to_array(),n.to_array(),color.map(|x|x*k),0,MAT_FOLIAGE));
        };
        vertex(0.,0.);
        for i in 1..stations { for v in [-1.,0.,1.] {vertex(i as f32/stations as f32,v);} }
        vertex(1.,0.);
        let end=start+1+(stations as u16-1)*3;
        let mut emit=|a,b,c| mesh.indices.extend_from_slice(&[a,b,c,a,c,b]);
        emit(start,start+1,start+2);emit(start,start+2,start+3);
        for i in 1..stations-1 {
            let a=start+1+(i as u16-1)*3; let b=a+3;
            for j in 0..2 {emit(a+j,b+j,a+j+1);emit(a+j+1,b+j,b+j+1);}
        }
        emit(end-3,end,end-2);emit(end-2,end,end-1);
    };
    for i in 0..pairs {
        let t=0.17+0.77*(i as f32+0.5)/pairs as f32;
        for side in [-1.,1.] {
            let j=i as u32*2+u32::from(side>0.);
            let u=(t+side*0.007*(jitter(seed,j)-0.5)).clamp(0.,1.);
            let taper=(std::f32::consts::PI*((u-0.12)/0.88)).sin().max(0.).powf(0.85);
            let len=w*0.63*taper*(0.90+0.20*jitter(seed,j+93));
            let tangent=(rachis((u+0.002).min(1.),l)-rachis(u-0.002,l)).normalize();
            let outward=Vec3::X*side;
            let along=(outward*(0.91-0.22*u)+tangent*(0.34+0.38*u)).normalize();
            let across=(tangent-along*along.dot(tangent)).normalize()*side;
            leaflet(rachis(u,l),along,across,len,l*0.028*taper, jitter(seed,j+200), -0.12-0.12*jitter(seed,j+400));
        }
    }
    leaflet(rachis(0.94,l), (rachis(1.,l)-rachis(0.94,l)).normalize(), Vec3::X, l*0.13,l*0.022,0.5,-0.12);
    Some(mesh)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn valid_and_repeatable() {
        for seed in 0..16 {
            for d in [Detail::Flat,Detail::Medium,Detail::Fine] {
                let s=Frond{seed,..Frond::default()};
                let a=generate(s,d).unwrap();let b=generate(s,d).unwrap();
                assert_eq!(bytemuck::cast_slice::<Vertex,u8>(&a.vertices),bytemuck::cast_slice::<Vertex,u8>(&b.vertices));
                assert_eq!(a.indices,b.indices);
                assert!(a.indices.iter().all(|&i|(i as usize)<a.vertices.len()));
                assert!(a.vertices.iter().all(|v|v.position.iter().all(|x|x.is_finite())));
                assert!(a.indices.chunks_exact(3).all(|i|{
                    let [a,b,c]=[i[0],i[1],i[2]].map(|x|Vec3::from_array(a.vertices[x as usize].position));
                    (b-a).cross(c-a).length_squared()>1e-16
                }));
            }
        }
    }
    #[test] fn invalid_and_budget() {
        assert!(generate(Frond{length:f32::NAN,..Frond::default()},Detail::Fine).is_none());
        assert!(generate(Frond{pairs:25,..Frond::default()},Detail::Fine).is_none());
        let a=generate(Frond::default(),Detail::Medium).unwrap();
        let b=generate(Frond::default(),Detail::Fine).unwrap();
        assert!(a.vertices.len()*2<b.vertices.len());
        assert!(a.indices.len()*2<b.indices.len());
    }
}
