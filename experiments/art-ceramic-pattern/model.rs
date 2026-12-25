//! Standalone periodic Gray–Scott reaction diffusion, axis-aligned SPD
//! diffusion. Dimensionless art model, not a ceramic process simulation.
#[derive(Clone)]
pub struct Field {pub n:usize,pub u:Vec<f64>,pub v:Vec<f64>}
#[derive(Clone,Copy)]
pub struct Diff {pub x:f64,pub y:f64}
pub struct Params{pub du:Diff,pub dv:Diff,pub feed:f64,pub kill:f64}
impl Field{
 pub fn blank(n:usize)->Self{Self{n,u:vec![1.;n*n],v:vec![0.;n*n]}}
 pub fn seeded(n:usize,seed:u64)->Self{
   let mut f=Self::blank(n);let mut rng=seed;
   let mut random=||{rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((rng>>32)as u32)as f64/4294967296.};
   // Many small finite-amplitude seeds, the same positions and values
   // for all compared tensors. Periodic placement; no favored direction.
   for _ in 0..36{
     let x=(random()*n as f64)as isize;let y=(random()*n as f64)as isize;
     let r=3.0+random()*3.;
     for j in -6..=6{for i in -6..=6{
       if (i*i+j*j)as f64<=r*r{
         let p=(x+i).rem_euclid(n as isize)as usize+n*(y+j).rem_euclid(n as isize)as usize;
         f.u[p]=0.47+0.05*random();f.v[p]=0.23+0.05*random();
       }
     }}
   }
   f
 }
}
pub fn lap(f:&[f64],n:usize,x:usize,y:usize,d:Diff)->f64{
 let p=x+n*y;
 let left=if x==0{n-1}else{x-1};let right=if x+1==n{0}else{x+1};
 let top=if y==0{n-1}else{y-1};let bottom=if y+1==n{0}else{y+1};
 d.x*(f[left+n*y]+f[right+n*y]-2.*f[p])+d.y*(f[x+n*top]+f[x+n*bottom]-2.*f[p])
}
// Compute forward Euler stage. Used twice in SSPRK2; no clipping.
fn stage(a:&Field,b:&mut Field,p:&Params,dt:f64){
 let n=a.n;
 for y in 0..n{for x in 0..n{
   let i=x+n*y;let u=a.u[i];let v=a.v[i];let uvv=u*v*v;
   b.u[i]=u+dt*(lap(&a.u,n,x,y,p.du)-uvv+p.feed*(1.-u));
   b.v[i]=v+dt*(lap(&a.v,n,x,y,p.dv)+uvv-(p.feed+p.kill)*v);
 }}
}
/// Positivity of pure diffusion under this explicit bound. Coupled
/// reaction is checked empirically, not claimed unconditionally positive.
pub fn stable_diffusion(p:&Params,dt:f64)->bool{
 [p.du.x,p.du.y,p.dv.x,p.dv.y,dt].iter().all(|x|x.is_finite()&&*x>0.)
 && dt*2.*(p.du.x+p.du.y).max(p.dv.x+p.dv.y)<=1.
}
pub fn integrate(mut a:Field,p:&Params,dt:f64,steps:usize)->Field{
 assert!(stable_diffusion(p,dt));
 let mut b=Field::blank(a.n);let mut c=b.clone();
 for _ in 0..steps{
   stage(&a,&mut b,p,dt);stage(&b,&mut c,p,dt);
   for i in 0..a.u.len(){
      a.u[i]=(a.u[i]+c.u[i])*0.5;a.v[i]=(a.v[i]+c.v[i])*0.5;
      assert!(a.u[i].is_finite()&&a.v[i].is_finite()&&a.u[i]>=-1e-12&&a.v[i]>=-1e-12);
   }
 }
 a
}
pub fn metrics(f:&Field)->[f64;7]{
 let n=f.n;let(mut xx,mut yy,mut xy,mut sum,mut sum2,mut count)=(0.,0.,0.,0.,0.,0.);
 for y in 0..n{for x in 0..n{
  let a=f.v[(x+1)%n+n*y]-f.v[(x+n-1)%n+n*y];
  let b=f.v[x+n*((y+1)%n)]-f.v[x+n*((y+n-1)%n)];
  xx+=a*a;yy+=b*b;xy+=a*b;
  let v=f.v[x+n*y];sum+=v;sum2+=v*v;if v>=0.20{count+=1.}
 }}
 let tr=xx+yy;let delta=((xx-yy).powi(2)+4.*xy*xy).sqrt();
 let order=if tr>0.{delta/tr}else{0.};
 let theta=(0.5*(2.*xy).atan2(xx-yy)).to_degrees()+90.;
 let mean=sum/(n*n)as f64;
 [order,theta.rem_euclid(180.),yy/xx.max(1e-20),mean,(sum2/(n*n)as f64-mean*mean).max(0.).sqrt(),count/(n*n)as f64,tr/(n*n)as f64]
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn fourier_diffusion_and_mass(){
   let n=32;let d=Diff{x:0.32,y:0.08};
   let f=(0..n*n).map(|i| (std::f64::consts::TAU*3.*(i%n)as f64/n as f64).cos()).collect::<Vec<_>>();
   let eig=-4.*d.x*(std::f64::consts::PI*3./n as f64).sin().powi(2);
   let mut mass=0.;
   for y in 0..n{for x in 0..n{
     let v=lap(&f,n,x,y,d);assert!((v-eig*f[x+n*y]).abs()<1e-14);mass+=v;
   }}
   assert!(mass.abs()<1e-11);
 }
 #[test]fn equilibrium_transposition_and_bounds(){
   let p=Params{du:Diff{x:0.32,y:0.08},dv:Diff{x:0.16,y:0.04},feed:0.03,kill:0.055};
   assert!(stable_diffusion(&p,0.5));assert!(!stable_diffusion(&p,2.));
   let a=integrate(Field::blank(24),&p,0.5,200);assert!(a.u.iter().all(|x|*x==1.)&&a.v.iter().all(|x|*x==0.));
   let f=Field::seeded(24,728);let transpose=|q:&Vec<f64>|(0..24*24).map(|i|q[(i/24)+(i%24)*24]).collect::<Vec<_>>();
   let t=Field{n:24,u:transpose(&f.u),v:transpose(&f.v)};
   let q=Params{du:Diff{x:p.du.y,y:p.du.x},dv:Diff{x:p.dv.y,y:p.dv.x},feed:p.feed,kill:p.kill};
   let a=integrate(f,&p,0.5,300);let b=integrate(t,&q,0.5,300);
   assert!(transpose(&a.v).iter().zip(&b.v).all(|(x,y)|(x-y).abs()<1e-13));
 }
}
