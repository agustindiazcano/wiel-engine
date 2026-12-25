//! Neutral decorative coating witness: linearized Newtonian thin-film
//! leveling over shallow periodic topography. No curing/material calibration.
#[derive(Clone,Copy,Debug)]
pub struct Mode{pub k:[i32;2],pub amplitude:f64,pub phase:f64}
#[derive(Clone,Debug)]
pub struct Coating{pub mean:f64,pub gravity:f64,pub capillary:f64,pub modes:Vec<Mode>}
#[derive(Clone,Copy,Debug)]
pub struct Sample{pub substrate:f64,pub free_surface:f64,pub thickness:f64,pub gradient:[f64;2]}
impl Coating{
 pub fn valid(&self)->bool{
   let good=self.mean.is_finite()&&self.mean>0.&&self.gravity.is_finite()&&self.gravity>=0.&&self.capillary.is_finite()&&self.capillary>=0.;
   good&&self.modes.len()<=64&&self.modes.iter().all(|m|m.amplitude.is_finite()&&m.phase.is_finite()&&m.k!=[0,0]&&m.k.into_iter().all(|k|(-32..=32).contains(&k)))
   &&self.modes.iter().map(|m|m.amplitude.abs()).sum::<f64>()<=self.mean*0.25
   &&self.modes.iter().map(|m|m.amplitude.abs()*((m.k[0]*m.k[0]+m.k[1]*m.k[1])as f64).sqrt()).sum::<f64>()<=0.25
 }
 pub fn rate(&self,m:Mode)->f64{
   let k2=(m.k[0]*m.k[0]+m.k[1]*m.k[1])as f64;
   self.gravity*k2+self.capillary*k2*k2
 }
 pub fn sample(&self,x:f64,y:f64,t:f64)->Option<Sample>{
   if !self.valid()||![x,y,t].into_iter().all(f64::is_finite)||t<0.{return None}
   let(mut b,mut s,mut dx,mut dy)=(0.,self.mean,0.,0.);
   for m in &self.modes {
     let a=m.k[0]as f64*x+m.k[1]as f64*y+m.phase;
     let c=m.amplitude*a.cos();let d=(-self.rate(*m)*t).exp();
     b+=c;s+=c*d;
     let g=-m.amplitude*d*a.sin();dx+=g*m.k[0]as f64;dy+=g*m.k[1]as f64;
   }
   Some(Sample{substrate:b,free_surface:s,thickness:s-b,gradient:[dx,dy]})
 }
 pub fn decorative_tile()->Self{
   let mut modes=Vec::new();
   for (kx,ky,a,phase) in [
      (1,0,0.0034,0.),(0,1,0.0034,0.),
      (1,1,0.0030,0.2),(1,-1,0.0030,0.2),
      (2,0,-0.0024,0.),(0,2,-0.0024,0.),
      (3,1,0.0017,0.7),(3,-1,0.0017,0.7),(1,3,0.0017,0.7),(1,-3,0.0017,0.7),
      (4,0,0.0017,-0.5),(0,4,0.0017,-0.5),
      (5,5,0.00055,0.4),(5,-5,0.00055,0.4)
   ] {modes.push(Mode{k:[kx,ky],amplitude:a,phase});}
   Self{mean:0.12,gravity:0.16,capillary:0.055,modes}
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn mass_level_and_positive(){
  let m=Coating::decorative_tile();assert!(m.valid());
  for t in [0.,0.03,0.2,1.,100.]{
    let(mut h,mut var)=(0.,0.);
    for i in 0..64{for j in 0..64{
      let q=m.sample(i as f64*std::f64::consts::TAU/64.,j as f64*std::f64::consts::TAU/64.,t).unwrap();
      assert!(q.thickness>=m.mean*0.75&&q.thickness<=m.mean*1.25);
      if t==0.{assert!((q.thickness-m.mean).abs()<1e-12);}
      h+=q.thickness;var+=(q.free_surface-m.mean).powi(2);
    }}
    assert!((h/4096.-m.mean).abs()<1e-12);
    let energy=m.modes.iter().map(|v|0.5*v.amplitude.powi(2)*(-2.*m.rate(*v)*t).exp()).sum::<f64>();
    assert!((var/4096.-energy).abs()<1e-14);
  }
 }
 #[test]fn gradient_decay_validation(){
   let mut m=Coating::decorative_tile();
   let e=1e-5;
   let a=m.sample(0.3,1.7,0.11).unwrap();
   let fd=(m.sample(0.3+e,1.7,0.11).unwrap().free_surface-m.sample(0.3-e,1.7,0.11).unwrap().free_surface)/(2.*e);
   assert!((a.gradient[0]-fd).abs()<1e-10);
   assert!(m.sample(0.,0.,-1.).is_none());
   m.modes[0].amplitude=0.2;assert!(!m.valid());
 }
}
