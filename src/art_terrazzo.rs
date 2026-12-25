//! Opt-in neutral aggregate material from 3-D solid grain sections.
//! Reproducible nonoverlapping bounding-sphere packing, rectangular chips;
//! no physical fracture/cement chemistry.
use glam::{DQuat,DVec2,DVec3};
#[derive(Clone,Debug)]
pub struct Chip{pub center:DVec3,pub half:DVec3,pub rotation:DQuat,pub radius:f64,pub material:u32}
#[derive(Clone,Debug)]
pub struct Slice{pub index:usize,pub points:Vec<DVec2>}
fn rand(seed:&mut u64)->f64{
 *seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
 ((*seed>>32)as u32)as f64/(u32::MAX as f64+1.)
}
pub fn generate(mut seed:u64,attempts:usize)->Option<Vec<Chip>>{
 if attempts>40_000{return None}
 let mut out:Vec<Chip>=Vec::new();
 for i in 0..attempts{
   let r=if i<attempts/3{0.048+0.035*rand(&mut seed)}else{0.018+0.035*rand(&mut seed)};
   let c=DVec3::new(rand(&mut seed),rand(&mut seed),rand(&mut seed))*(1.-2.*r)+DVec3::splat(r);
   if out.iter().any(|p|p.center.distance_squared(c)<(r+p.radius).powi(2)){continue}
   let h=DVec3::new(0.65+0.35*rand(&mut seed),0.45+0.55*rand(&mut seed),0.45+0.55*rand(&mut seed)).normalize()*r;
   let (u,v,w)=(rand(&mut seed),rand(&mut seed)*std::f64::consts::TAU,rand(&mut seed)*std::f64::consts::TAU);
   let q=DQuat::from_xyzw((1.-u).sqrt()*v.sin(),(1.-u).sqrt()*v.cos(),u.sqrt()*w.sin(),u.sqrt()*w.cos());
   out.push(Chip{center:c,half:h,rotation:q,radius:r,material:(4.*rand(&mut seed))as u32});
 }
 Some(out)
}
impl Chip{
 pub fn corners(&self)->[DVec3;8]{
   std::array::from_fn(|i|self.center+self.rotation*(self.half*DVec3::new(if i&1!=0{1.}else{-1.},if i&2!=0{1.}else{-1.},if i&4!=0{1.}else{-1.})))
 }
 pub fn volume(&self)->f64{8.*self.half.x*self.half.y*self.half.z}
 pub fn section(&self,z:f64)->Vec<DVec2>{
   if !z.is_finite()||(z-self.center.z).abs()>self.radius{return vec![]}
   let v=self.corners();let mut out:Vec<DVec2>=Vec::new();
   let mut add=|p:DVec2|{if !out.iter().any(|v|v.distance_squared(p)<1e-20){out.push(p);}};
   for i in 0..8{
     for j in [1,2,4]{
       if i&j!=0{continue}
       let a=v[i];let b=v[i|j];let da=a.z-z;let db=b.z-z;
       if da.abs()<1e-10{add(a.truncate());}if db.abs()<1e-10{add(b.truncate());}
       if da*db<0.{let t=da/(da-db);add(a.lerp(b,t).truncate());}
     }
   }
   if out.len()<3{return vec![]}
   let center=out.iter().sum::<DVec2>()/out.len()as f64;
   out.sort_by(|a,b|{let a=*a-center;let b=*b-center;a.y.atan2(a.x).total_cmp(&b.y.atan2(b.x))});
   if area(&out)<1e-14{vec![]}else{out}
 }
}
pub fn area(p:&[DVec2])->f64{0.5*p.iter().zip(p.iter().cycle().skip(1)).map(|(a,b)|a.perp_dot(*b)).sum::<f64>().abs()}
pub fn cut(chips:&[Chip],z:f64,equatorial:bool)->Vec<Slice>{
 chips.iter().enumerate().filter_map(|(i,c)|{
   let q=c.section(z);if q.len()<3{return None}
   Some(Slice{index:i,points:if equatorial{c.section(c.center.z)}else{q}})
 }).collect()
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn exact_simple_box(){
   let c=Chip{center:DVec3::splat(0.5),half:DVec3::new(0.1,0.2,0.3),rotation:DQuat::IDENTITY,radius:0.4,material:0};
   assert!((area(&c.section(0.6))-0.08).abs()<1e-12);
   assert!(c.section(0.9).is_empty());
   assert!((c.volume()-0.048).abs()<1e-12);
 }
 #[test]fn reproducible_and_volume(){
   let p=generate(12,2400).unwrap();let q=generate(12,2400).unwrap();
   assert_eq!(p.len(),q.len());assert!(p.len()>100);
   for(i,a)in p.iter().enumerate(){assert_eq!(a.center,q[i].center);assert!(a.corners().iter().all(|v|v.min_element()>=0.&&v.max_element()<=1.));
      assert!(p[..i].iter().all(|b|a.center.distance(b.center)>=a.radius+b.radius-1e-12));}
   let total=p.iter().map(Chip::volume).sum::<f64>();
   let mean=(0..256).map(|i|cut(&p,(i as f64+0.5)/256.,false).iter().map(|s|area(&s.points)).sum::<f64>()).sum::<f64>()/256.;
   assert!((mean-total).abs()<2e-4);
 }
}
