//! Neutral decorative equilibrium double-bubble geometry, no engine dependencies.
use std::f64::consts::PI;
#[derive(Clone,Copy,Debug)] pub struct Cap {pub h:f64,pub sign:f64,pub a:f64}
impl Cap {
 pub fn radius(self)->f64{if self.h==0. {f64::INFINITY}else{(self.a*self.a+self.h*self.h)/(2.*self.h)}}
 pub fn angle(self)->f64{2.*(self.h/self.a).atan()}
 pub fn area(self)->f64{PI*(self.a*self.a+self.h*self.h)}
 pub fn volume(self)->f64{PI*self.h*(3.*self.a*self.a+self.h*self.h)/6.}
 pub fn max_radial(self)->f64{if self.h>self.a{self.radius()}else{self.a}}
 pub fn point(self,u:f64,phi:f64)->[f64;3]{
  let (x,r)=if u==0.{(self.sign*self.h,0.)}else if u==1.{(0.,self.a)}else if self.h==0.{(0.,self.a*u)}else{
   let t=self.angle()*u;let r=self.radius();
   // Difference of cosines without cancellation near a flat membrane.
   (self.sign*2.*r*((self.angle()+t)*0.5).sin()*((self.angle()-t)*0.5).sin(),r*t.sin())};
  [x,r*phi.cos(),r*phi.sin()]
 }
 pub fn normal(self,u:f64,phi:f64)->[f64;3]{let t=self.angle()*u;[self.sign*t.cos(),t.sin()*phi.cos(),t.sin()*phi.sin()]}
}
fn caps(a:f64,delta:f64)->[Cap;3]{
 let q=3_f64.sqrt()*0.5;let(s,c)=delta.sin_cos();
 [(-q*c-0.5*s,-q*s+0.5*c),(q*c-0.5*s,q*s+0.5*c),(s,-c)].map(|(x,r)|Cap{h:a*x.abs()/(1.-r),sign:if x<0.{-1.}else{1.},a})
}
fn volumes(c:[Cap;3])->[f64;2]{let mid=c[2].sign*c[2].volume();[c[0].volume()+mid,c[1].volume()-mid]}
#[derive(Clone,Copy,Debug)] pub struct Bubble {pub caps:[Cap;3],pub volumes:[f64;2],pub delta:f64}
impl Bubble {
 pub fn solve(left:f64,right:f64)->Result<Self,&'static str>{
  if !left.is_finite()||!right.is_finite()||left<=0.||right<=0.||!(1e-3..=1e3).contains(&(right/left)){return Err("require positive finite volumes with ratio 0.001..1000")}
  let ratio=right/left;let mut lo=-PI/3.+1e-8;let mut hi=PI/3.-1e-8;
  if ratio==1.{lo=0.;hi=0.;}else{for _ in 0..100{let d=(lo+hi)*0.5;let v=volumes(caps(1.,d));if v[1]/v[0]<ratio{lo=d}else{hi=d}}}
  let d=(lo+hi)*0.5;let v=volumes(caps(1.,d));let a=(left/v[0]).cbrt();let c=caps(a,d);Ok(Self{caps:c,volumes:volumes(c),delta:d})
 }
 pub fn area(self)->f64{self.caps.iter().map(|c|c.area()).sum()}
 pub fn isolated_area(self)->f64{self.volumes.iter().map(|v|4.*PI*(3.*v/(4.*PI)).cbrt().powi(2)).sum()}
 pub fn pressure_residual(self)->f64{1./self.caps[0].radius()-1./self.caps[1].radius()-self.caps[2].sign/self.caps[2].radius()}
}
#[derive(Debug)] pub struct Mesh{pub positions:Vec<[f64;3]>,pub normals:Vec<[f64;3]>,pub triangles:Vec<[usize;3]>}
pub fn tessellate(cap:Cap,n:usize,m:usize)->Mesh{
 assert!(n>=3&&m>=1);let mut positions=vec![cap.point(0.,0.)];let mut normals=vec![cap.normal(0.,0.)];let mut triangles=vec![];
 for j in 1..=m{for i in 0..n{let u=j as f64/m as f64;let phi=2.*PI*i as f64/n as f64;positions.push(cap.point(u,phi));normals.push(cap.normal(u,phi));}}
 for i in 0..n{triangles.push([0,1+i,1+(i+1)%n]);}
 for j in 1..m{let a=1+(j-1)*n;let b=a+n;for i in 0..n{let k=(i+1)%n;triangles.push([a+i,b+i,b+k]);triangles.push([a+i,b+k,a+k]);}}
 if cap.sign<0.{for t in &mut triangles{t.swap(1,2)}}
 Mesh{positions,normals,triangles}
}
// Orthographic world-space bound: sequential arc-to-chord deviations in meridian and azimuth.
fn max_angle(r:f64,eps:f64)->f64{if r<=eps{PI}else{4.*(eps/(2.*r)).sqrt().asin()}}
pub fn adaptive(b:Bubble,eps:f64)->(usize,[usize;3]){
 assert!(eps.is_finite()&&eps>0.);let r=b.caps.iter().map(|c|c.max_radial()).fold(0.,f64::max);
 let n=((2.*PI/max_angle(r,eps*0.5)).ceil() as usize).max(12).next_multiple_of(4);
 let m=b.caps.map(|c|if c.h==0.{1}else{(c.angle()/max_angle(c.radius(),eps*0.5)).ceil().max(2.) as usize});(n,m)
}
#[cfg(test)] mod tests {use super::*;
 #[test]fn volume_pressure_area(){for ratio in [0.001,0.01,0.1,0.5,1.,2.,10.,100.,1000.]{let b=Bubble::solve(1.,ratio).unwrap();assert!((b.volumes[0]-1.).abs()<1e-10);assert!((b.volumes[1]-ratio).abs()<1e-8);assert!(b.pressure_residual().abs()<1e-11);assert!(b.area()<b.isolated_area());}}
 #[test]fn equal_flat(){let b=Bubble::solve(1.,1.).unwrap();assert_eq!(b.caps[2].h,0.);assert_eq!(b.caps[0].h,b.caps[1].h);}
 #[test]fn tangent_120(){for ratio in [0.01,0.3,1.,2.,100.]{let b=Bubble::solve(1.,ratio).unwrap();let ts=b.caps.map(|c|{let t=c.angle();[c.sign*t.sin(),-t.cos()]});for i in 0..3{let j=(i+1)%3;assert!((ts[i][0]*ts[j][0]+ts[i][1]*ts[j][1]+0.5).abs()<1e-12)}}}
 #[test]fn seam_and_normals(){let b=Bubble::solve(1.,3.).unwrap();let(n,m)=adaptive(b,0.002);let meshes=[tessellate(b.caps[0],n,m[0]),tessellate(b.caps[1],n,m[1]),tessellate(b.caps[2],n,m[2])];for i in 0..n{let p=meshes[0].positions[meshes[0].positions.len()-n+i];for mesh in &meshes[1..]{assert_eq!(p,mesh.positions[mesh.positions.len()-n+i]);}}for mesh in meshes{for (p,n) in mesh.positions.iter().zip(mesh.normals.iter()){assert!(p.iter().all(|x|x.is_finite()));assert!((n.iter().map(|x|x*x).sum::<f64>()-1.).abs()<1e-12);}}}
 #[test]fn invalid(){assert!(Bubble::solve(0.,1.).is_err());assert!(Bubble::solve(f64::NAN,1.).is_err());assert!(Bubble::solve(1.,1001.).is_err());}
}
