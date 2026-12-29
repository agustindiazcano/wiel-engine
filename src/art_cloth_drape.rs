//! Isolated compliant distance projection for a neutral textile study.
pub type V=[f64;3];
pub fn add(a:V,b:V)->V{[a[0]+b[0],a[1]+b[1],a[2]+b[2]]}
pub fn sub(a:V,b:V)->V{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
pub fn mul(a:V,s:f64)->V{a.map(|x|x*s)}
pub fn len(a:V)->f64{a.iter().map(|x|x*x).sum::<f64>().sqrt()}
#[derive(Clone, Copy, Debug)]
pub struct Edge {pub a:usize,pub b:usize,pub rest:f64,pub compliance:f64,pub kind:u8,pub lambda:f64}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Method{Pbd,Xpbd}
pub const DT0:f64=1./60.;
pub const N0:f64=8.;
// Match the scalar loaded spring exactly at the nominal time step and
// iteration count, then hold PBD's per-projection stiffness fixed.
pub fn baseline_k(alpha:f64,w:f64)->f64{
    if alpha<=0.{1.}else{1.-(alpha/(alpha+w*DT0*DT0)).powf(1./N0)}
}
pub fn project(p:&mut[V],weights:&[f64],e:&mut Edge,dt:f64,method:Method){
    let wa=weights[e.a];let wb=weights[e.b];let w=wa+wb;
    if w<=0.{return}
    let v=sub(p[e.a],p[e.b]);let d=len(v);
    if d<=1e-12{return}
    let c=d-e.rest;let n=mul(v,1./d);
    let dl=match method{
       Method::Pbd=>-baseline_k(e.compliance,w)*c/w,
       Method::Xpbd=>{
            let at=e.compliance/(dt*dt);
            (-c-at*e.lambda)/(w+at)
       }
    };
    if method==Method::Xpbd{e.lambda+=dl}
    p[e.a]=add(p[e.a],mul(n,wa*dl));
    p[e.b]=sub(p[e.b],mul(n,wb*dl));
}
pub fn step(p:&mut[V],v:&mut[V],weights:&[f64],edges:&mut[Edge],old:&mut[V],dt:f64,iters:usize,method:Method,damping:f64){
    old.copy_from_slice(p);
    for i in 0..p.len(){
       if weights[i]>0.{
         v[i]=mul(v[i],(-damping*dt).exp());
         v[i][2]-=9.81*dt;
         p[i]=add(p[i],mul(v[i],dt));
       }
    }
    for e in edges.iter_mut(){e.lambda=0.;}
    for q in 0..iters{
      if q%2==0{for e in edges.iter_mut(){project(p,weights,e,dt,method);}}
      else{for e in edges.iter_mut().rev(){project(p,weights,e,dt,method);}}
    }
    for i in 0..p.len(){v[i]=if weights[i]>0.{mul(sub(p[i],old[i]),1./dt)}else{[0.;3]};}
}
pub fn loaded_spring(dt:f64,n:usize,method:Method)->f64{
    let mut p=[[0.,0.,0.],[0.,0.,-1.]];let mut v=[[0.;3];2];let mut old=p;
    let m=0.1;let alpha=0.02;
    let mut e=[Edge{a:0,b:1,rest:1.,compliance:alpha,kind:0,lambda:0.}];
    for _ in 0..(6./dt).round()as usize{step(&mut p,&mut v,&[0.,1./m],&mut e,&mut old,dt,n,method,10.);}
    len(sub(p[0],p[1]))-1.
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn analytic_static_spring(){
   let exact=0.1*9.81*0.02;
   for hz in [30.,60.,120.] {for it in [2,8,16]{
      let d=loaded_spring(1./hz,it,Method::Xpbd);
      assert!((d-exact).abs()<2e-5,"{hz} {it} d={d}");
   }}
   assert!((loaded_spring(DT0,8,Method::Pbd)-exact).abs()<2e-5);
   assert!((loaded_spring(1./30.,2,Method::Pbd)-exact).abs()>0.02);
 }
 #[test]fn rigid_limit_and_anchor(){
   let mut p=[[0.,0.,0.],[0.,0.,-1.4]];let original=p[0];
   let mut e=Edge{a:0,b:1,rest:1.,compliance:0.,kind:0,lambda:0.};
   project(&mut p,&[0.,1.],&mut e,0.03,Method::Xpbd);
   assert_eq!(p[0],original);assert!((len(sub(p[0],p[1]))-1.).abs()<1e-12);
 }
}
