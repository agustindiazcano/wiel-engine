//! Opt-in equilibrium decorative crystal faceting from finite surface
//! energies. Central symmetric halfspaces; no atomistic or growth model.
use glam::DVec3;
use std::collections::BTreeMap;
#[derive(Clone,Copy,Debug)]
pub struct Plane {pub n:DVec3,pub gamma:f64}
#[derive(Clone,Debug)]
pub struct Face{pub plane:usize,pub indices:Vec<usize>,pub area:f64}
#[derive(Clone,Debug)]
pub struct Shape{pub vertices:Vec<DVec3>,pub faces:Vec<Face>,pub volume:f64}
const EPS:f64=1e-8;
pub fn cubic_families(g100:f64,g110:f64,g111:f64)->Vec<Plane>{
 let mut p=Vec::new();
 for x in -1i32..=1{for y in -1i32..=1{for z in -1i32..=1{
   let k=x*x+y*y+z*z;if k==0{continue}
   p.push(Plane{n:DVec3::new(x as f64,y as f64,z as f64).normalize(),gamma:[0.,g100,g110,g111][k as usize]});
 }}}
 p
}
/// Only accepts centrally paired, unit normals, positive offsets and finite
/// non-duplicate planes. Opposite plane pairs spanning R³ ensure bounding.
pub fn intersect(planes:&[Plane])->Option<Shape>{
 if !(6..=64).contains(&planes.len())||planes.iter().any(|p|!p.n.is_finite()||!p.gamma.is_finite()||p.gamma<=0.||p.gamma>100.|| (p.n.length_squared()-1.).abs()>EPS){return None}
 for(i,p)in planes.iter().enumerate(){
   if !planes.iter().any(|q| (p.n+q.n).length()<EPS&&(p.gamma-q.gamma).abs()<EPS){return None}
   if planes[..i].iter().any(|q|(p.n-q.n).length()<EPS){return None}
 }
 let mut verts:Vec<DVec3>=Vec::new();
 for i in 0..planes.len(){for j in i+1..planes.len(){for k in j+1..planes.len(){
   let [a,b,c]=[planes[i],planes[j],planes[k]];
   let det=a.n.dot(b.n.cross(c.n));if det.abs()<EPS{continue}
   let x=(a.gamma*b.n.cross(c.n)+b.gamma*c.n.cross(a.n)+c.gamma*a.n.cross(b.n))/det;
   if planes.iter().all(|p|p.n.dot(x)<=p.gamma+EPS)&&!verts.iter().any(|v|(*v-x).length()<EPS){verts.push(x);}
 }}}
 if verts.len()<4 {return None}
 let mut faces=Vec::new();let mut volume=0.;
 for(i,p)in planes.iter().enumerate(){
   let mut ids=verts.iter().enumerate().filter_map(|(j,v)|((p.n.dot(*v)-p.gamma).abs()<EPS).then_some(j)).collect::<Vec<_>>();
   if ids.len()<3{continue}
   let centroid=ids.iter().map(|&j|verts[j]).sum::<DVec3>()/ids.len()as f64;
   let axis=if p.n.x.abs()<0.8{DVec3::X}else{DVec3::Y};
   let u=p.n.cross(axis).normalize();let v=p.n.cross(u);
   ids.sort_by(|&a,&b|{let key=|j:usize|{let d=verts[j]-centroid;d.dot(v).atan2(d.dot(u))};key(a).total_cmp(&key(b))});
   let area=ids.iter().zip(ids.iter().cycle().skip(1)).map(|(&a,&b)|(verts[a]-centroid).cross(verts[b]-centroid).dot(p.n)*0.5).sum::<f64>();
   if area<=EPS{continue}
   volume+=p.gamma*area/3.;
   faces.push(Face{plane:i,indices:ids,area});
 }
 if volume<=EPS||!volume.is_finite(){return None}
 let mut edges=BTreeMap::new();
 for f in &faces{for(&a,&b)in f.indices.iter().zip(f.indices.iter().cycle().skip(1)){let e=(a.min(b),a.max(b));*edges.entry(e).or_insert(0)+=1;}}
 if edges.values().any(|&n|n!=2)||verts.len()+faces.len()!=edges.len()+2{return None}
 Some(Shape{vertices:verts,faces,volume})
}
pub fn rescale(shape:&Shape,target:f64)->Option<Shape>{
 if !target.is_finite()||target<=0.||shape.volume<=0.{return None}
 let s=(target/shape.volume).cbrt();let mut q=shape.clone();
 q.vertices.iter_mut().for_each(|v|*v*=s);q.faces.iter_mut().for_each(|f|f.area*=s*s);q.volume=target;Some(q)
}
/// Surface-energy sum uses same target material normal energies regardless of
/// which subset of planes constructed the candidate (equal-volume test).
pub fn energy(shape:&Shape,source:&[Plane],material:&[Plane])->Option<f64>{
 let mut e=0.;
 for f in &shape.faces{let n=source.get(f.plane)?.n;let q=material.iter().find(|q|(q.n-n).length()<EPS)?;e+=q.gamma*f.area;}
 Some(e)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn cube_and_octa(){
  let all=cubic_families(1.,1.07,0.91);
  let subset=|k:usize|all.iter().copied().filter(|p|p.n.to_array().into_iter().filter(|x|x.abs()>EPS).count()==k).collect::<Vec<_>>();
  let a=intersect(&subset(1)).unwrap();assert_eq!((a.vertices.len(),a.faces.len()),(8,6));assert!((a.volume-8.).abs()<1e-12);
  let b=intersect(&subset(3)).unwrap();assert_eq!((b.vertices.len(),b.faces.len()),(6,8));
  assert!((b.volume-4./3.*(0.91*3f64.sqrt()).powi(3)).abs()<1e-12);
 }
 #[test]fn wulff_energy_and_boundaries(){
  let all=cubic_families(1.,1.07,0.91);let w=intersect(&all).unwrap();
  assert_eq!(w.faces.len(),26);
  assert!((energy(&w,&all,&all).unwrap()-3.*w.volume).abs()<1e-10);
  let w=rescale(&w,1.).unwrap();let e=energy(&w,&all,&all).unwrap();
  for k in [1,3]{
    let b=all.iter().copied().filter(|p|p.n.to_array().into_iter().filter(|x|x.abs()>EPS).count()==k).collect::<Vec<_>>();
    let bshape=rescale(&intersect(&b).unwrap(),1.).unwrap();
    assert!(e<energy(&bshape,&b,&all).unwrap());
  }
  let mut bad=all;bad.remove(0);assert!(intersect(&bad).is_none());
 }
}
