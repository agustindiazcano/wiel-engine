//! An illustrative coiled mollusc shell. Shape grows logarithmically, with
//! adaptive longitudinal sampling scaled by local radius.
use glam::Vec3;
use crate::types::{MeshData,Vertex,MAT_PLAIN};
use std::f32::consts::TAU;

#[derive(Clone,Copy,Debug)]
pub struct Shell {
    pub radius: f32,
    pub turns: f32,
    pub expansion: f32,
    pub aperture: f32,
    pub lift: f32,
    pub ribs: u8,
}
impl Default for Shell {
    fn default()->Self { Self{radius:0.52,turns:2.3,expansion:2.46,aperture:0.43,lift:0.28,ribs:18} }
}
#[derive(Clone,Copy,Debug)]
pub enum Sampling { Uniform, Adaptive, Reference }
#[derive(Debug)]
pub struct ShellMesh { pub mesh:MeshData, pub angles:Vec<f32>, pub sides:usize }

fn valid(s:Shell)->bool {
    [s.radius,s.turns,s.expansion,s.aperture,s.lift].iter().all(|x|x.is_finite())
        && (0.05..=5.).contains(&s.radius) && (1.25..=3.).contains(&s.turns)
        && (2.2..=3.0).contains(&s.expansion) && (0.32..=0.46).contains(&s.aperture)
        && (0.0..=0.4).contains(&s.lift) && (8..=24).contains(&s.ribs)
}
fn radial(s:Shell,t:f32)->f32 { s.radius*(s.expansion.ln()/TAU*t).exp() }
/// Sweep a growing ellipse: t=0 at aperture, earlier angles negative.
fn surface(s:Shell,t:f32,a:f32,inner:bool)->Vec3{
    let r=radial(s,t);let (sn,cs)=t.sin_cos();
    let (sa,ca)=a.sin_cos();
    let x=Vec3::new(cs,0.,sn);
    let v=Vec3::Y;
    let b=s.expansion.ln()/TAU;
    let tangent=Vec3::new(b*cs-sn,-s.lift*b,b*sn+cs).normalize();
    let side=(x-tangent*x.dot(tangent)).normalize();
    let up=tangent.cross(side).normalize();
    // Rounded periodic growth ridges, reduced close to the aperture.
    let wave=(t*s.ribs as f32+0.42*sa+0.27*(a*2.).sin()).cos()*0.5+0.5;
    let near=(t.abs()/0.32).clamp(0.,1.);
    let rib=1.+0.073*wave.powi(3)*near;
    let width=s.aperture*r*if inner {0.89}else{rib};
    x*r+v*(s.lift*(s.radius-r)) + side*(ca*width)+up*(sa*width*0.82)
}
fn normal(s:Shell,t:f32,a:f32,inner:bool)->Vec3{
    let d=0.0002;
    let dt=surface(s,t+d,a,inner)-surface(s,t-d,a,inner);
    let da=surface(s,t,a+d,inner)-surface(s,t,a-d,inner);
    // cross product oriented away from centreline, then flip for inside.
    let center=Vec3::new(t.cos(),0.,t.sin())*radial(s,t)+Vec3::Y*(s.lift*(s.radius-radial(s,t)));
    let mut n=dt.cross(da).normalize_or(Vec3::Y);
    if n.dot(surface(s,t,a,inner)-center)<0. { n=-n; }
    if inner {-n}else{n}
}
fn tint(t:f32,a:f32,inner:bool)->[f32;3] {
    if inner {return [0.34,0.20,0.125]}
    let band=(0.5+0.5*(5.*a+0.92*(t*1.7).sin()+0.22*(t*5.).sin()).cos()).powi(3);
    let growth=(0.5+0.5*(t*27.).sin()).powi(2);
    let k=0.92-0.12*growth;
    [k*(0.43-0.22*band),k*(0.27-0.16*band),k*(0.15-0.10*band)]
}
fn sample_angles(s:Shell,mode:Sampling)->Vec<f32>{
    let start=-s.turns*TAU;let mut angles=vec![start];let mut t=start;
    while t < 0. {
        // Lower cap keeps growth ridges resolved; adaptive profile trades
        // angular undersampling only on very small remote inner whorls.
        let base=TAU/(s.ribs as f32*7.);
        let dt=match mode {Sampling::Uniform=>base,Sampling::Reference=>base*0.5,Sampling::Adaptive=>(base*(s.radius/radial(s,t)).sqrt()).min(base*2.4)};
        t=if -t<dt*1.01 {0.}else{t+dt};angles.push(t);
    }
    angles
}
pub fn generate(s:Shell,mode:Sampling)->Option<ShellMesh>{
    if !valid(s){return None;}
    let angles=sample_angles(s,mode);
    let sides=match mode {Sampling::Reference=>40,_=>24};
    if angles.len()*sides*2 >= u16::MAX as usize {return None;}
    let mut vertices=Vec::new();let mut indices=Vec::new();
    let mut ring=|t:f32,inner:bool|{
        let start=vertices.len() as u16;
        for j in 0..sides{
            let a=j as f32*TAU/sides as f32;
            vertices.push(Vertex::pack_full(surface(s,t,a,inner).to_array(),normal(s,t,a,inner).to_array(),tint(t,a,inner),0,MAT_PLAIN));
        }
        start
    };
    // Use the same longitudinal grid for inside and outside. No invisible
    // inner faces are removed, so distal/mouth views remain valid.
    let mut outer=Vec::new();let mut inner=Vec::new();
    for &t in &angles {outer.push(ring(t,false));inner.push(ring(t,true));}
    // The frame has up=tangent×side. The outer orientation is
    // therefore -(∂t×∂a); the cavity reverses it. Use it consistently
    // even at the rim, rather than inferring winding from a vertex normal.
    for i in 0..angles.len()-1 { for j in 0..sides {
        let a=j as u16;let b=((j+1)%sides) as u16;
        let x=outer[i];let y=outer[i+1];
        indices.extend([x+a,y+b,y+a,x+a,x+b,y+b]);
        let x=inner[i];let y=inner[i+1];
        indices.extend([x+a,y+a,y+b,x+a,y+b,x+b]);
    }}
    // Join both thickness surfaces at the apex and mouth, reversing the
    // winding at the far boundary. The surface is topologically closed.
    for j in 0..sides {
        let a=j as u16;let b=((j+1)%sides) as u16;
        let x=outer[0];let y=inner[0];
        indices.extend([x+a,y+a,y+b,x+a,y+b,x+b]);
        let i=angles.len()-1;let x=outer[i];let y=inner[i];
        indices.extend([x+a,y+b,y+a,x+a,x+b,y+b]);
    }
    Some(ShellMesh{mesh:MeshData{vertices,indices},angles,sides})
}
/// Sampled (not certified global) midpoint/intermediate chord errors along all
/// angular meridians. The reference evaluator is the continuous surface.
pub fn chord_error(s:Shell,m:&ShellMesh)->(f32,f32){
    let mut max=0f32;let mut sum=0f64;let mut count=0;
    for pair in m.angles.windows(2){for j in 0..32{
        let a=j as f32*TAU/32.;
        let p=surface(s,pair[0],a,false);let q=surface(s,pair[1],a,false);
        for x in [0.25,0.5,0.75]{
            let d=(surface(s,pair[0]+(pair[1]-pair[0])*x,a,false)-p.lerp(q,x)).length();
            max=max.max(d);sum+=f64::from(d)*f64::from(d);count+=1;
        }
    }}
    (max,(sum/count as f64).sqrt() as f32)
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::collections::BTreeMap;
    #[test]fn topology_and_budget(){
        let s=Shell::default();
        let a=generate(s,Sampling::Adaptive).unwrap();let b=generate(s,Sampling::Uniform).unwrap();
        assert!(a.mesh.vertices.len()<b.mesh.vertices.len()*3/4);
        for mode in [Sampling::Adaptive,Sampling::Uniform,Sampling::Reference]{
            let a=generate(s,mode).unwrap();let mut edges=BTreeMap::new();let mut oriented=BTreeMap::new();
            for i in a.mesh.indices.chunks_exact(3){
                let [x,y,z]=[i[0],i[1],i[2]].map(|j|Vec3::from_array(a.mesh.vertices[j as usize].position));
                assert!((y-x).cross(z-x).length_squared()>1e-18);
                for (p,q) in [(i[0],i[1]),(i[1],i[2]),(i[2],i[0])]{*edges.entry((p.min(q),p.max(q))).or_insert(0)+=1;*oriented.entry((p.min(q),p.max(q))).or_insert(0)+=if p<q {1}else{-1};}
            }
            assert!(edges.values().all(|v|*v==2));assert!(oriented.values().all(|v|*v==0));
            assert!(a.mesh.vertices.iter().all(|v|v.position.iter().all(|x|x.is_finite())));
        }
        assert!(chord_error(s,&a).0<0.007);
    }
    #[test]fn invalid_and_repeatable(){
        assert!(generate(Shell{radius:f32::NAN,..Shell::default()},Sampling::Adaptive).is_none());
        let a=generate(Shell::default(),Sampling::Adaptive).unwrap();let b=generate(Shell::default(),Sampling::Adaptive).unwrap();
        assert_eq!(bytemuck::cast_slice::<Vertex,u8>(&a.mesh.vertices),bytemuck::cast_slice::<Vertex,u8>(&b.mesh.vertices));assert_eq!(a.mesh.indices,b.mesh.indices);
    }
}
