//! Isolated rotation-minimizing frame and analytic curve witness.
pub type V=[f64;3];
pub fn add(a:V,b:V)->V{[a[0]+b[0],a[1]+b[1],a[2]+b[2]]}
pub fn sub(a:V,b:V)->V{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
pub fn mul(a:V,s:f64)->V{a.map(|v|v*s)}
pub fn dot(a:V,b:V)->f64{a.into_iter().zip(b).map(|(x,y)|x*y).sum()}
pub fn cross(a:V,b:V)->V{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
pub fn len(v:V)->f64{dot(v,v).sqrt()}
pub fn unit(v:V)->V{let r=len(v);assert!(r>1e-13&&r.is_finite());mul(v,1./r)}
pub fn orthogonal(n:V,t:V)->V{unit(sub(n,mul(t,dot(n,t))))}
pub fn curve(t:f64)->V{[0.76*t.sin(),0.22*(2.*t).sin(),1.54+0.51*t]}
pub fn deriv(t:f64)->V{[0.76*t.cos(),0.44*(2.*t).cos(),0.51]}
pub fn second(t:f64)->V{[-0.76*t.sin(),-0.88*(2.*t).sin(),0.]}
pub fn tangent(t:f64)->V{unit(deriv(t))}
pub fn tangent_prime(t:f64)->V{
    let q=tangent(t);let v=second(t);mul(sub(v,mul(q,dot(q,v))),1./len(deriv(t)))
}
pub fn curvature(t:f64)->f64{len(cross(deriv(t),second(t)))/len(deriv(t)).powi(3)}
pub fn frenet(t:f64)->Option<V>{let v=tangent_prime(t);if len(v)<1e-11{None}else{Some(unit(v))}}
fn reflect(a:V,normal:V)->V {
    let d=dot(normal,normal);
    if d<=1e-24 {a}else{sub(a,mul(normal,2.*dot(a,normal)/d))}
}
/// Wang et al. double reflection; frame transported by successive
/// reflection planes; re-orthogonalize only for floating-point drift.
pub fn double_reflection(x0:V,x1:V,t0:V,t1:V,n0:V)->V{
    let v1=sub(x1,x0);assert!(len(v1)>1e-12);
    let nl=reflect(n0,v1);let tl=reflect(t0,v1);
    let v2=sub(t1,tl);
    orthogonal(reflect(nl,v2),t1)
}
/// Independent Bishop ODE, dN/dt=−(T'(t)·N)T(t).
pub fn ode_rhs(t:f64,n:V)->V{mul(tangent(t),-dot(tangent_prime(t),n))}
pub fn rk4(t0:f64,t1:f64,n0:V,steps:usize)->V{
    let mut n=n0;let h=(t1-t0)/steps as f64;
    for i in 0..steps{
       let t=t0+i as f64*h;
       let a=ode_rhs(t,n);
       let b=ode_rhs(t+h*0.5,add(n,mul(a,h*0.5)));
       let c=ode_rhs(t+h*0.5,add(n,mul(b,h*0.5)));
       let d=ode_rhs(t+h,add(n,mul(c,h)));
       n=add(n,mul(add(add(a,mul(b,2.)),add(mul(c,2.),d)),h/6.));
    }
    orthogonal(n,tangent(t1))
}
/// Minimal rotation mapping t0 to t1 (Rodrigues), valid here for
/// non-antiparallel tangents; independent residual axial twist measure.
pub fn align(t0:V,t1:V,n:V)->V{
    let v=cross(t0,t1);let c=dot(t0,t1);
    assert!(c> -0.999999);
    orthogonal(add(add(n,cross(v,n)),mul(cross(v,cross(v,n)),1./(1.+c))),t1)
}
pub fn axial_twist(t0:V,t1:V,n0:V,n1:V)->f64{
    let n=align(t0,t1,n0);
    dot(t1,cross(n,n1)).atan2(dot(n,n1))
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn planar_inflection(){
   let curve=|t:f64|[t,t.powi(3),0.];let tangent=|t:f64|unit([1.,3.*t*t,0.]);
   let mut n=[0.,0.,1.];let mut t0=-1.;
   for i in 1..=100 {
      let t1=-1.+2.*i as f64/100.;
      n=double_reflection(curve(t0),curve(t1),tangent(t0),tangent(t1),n);
      assert!(len(sub(n,[0.,0.,1.]))<1e-12);t0=t1;
   }
   assert!(frenet(0.).is_none());
 }
 #[test]fn spatial_against_ode(){
    let(a,b)=(-2.8,2.8);let mut prev=a;let mut n=frenet(a).unwrap();let mut reference=n;
    for i in 1..=160{
       let t=a+(b-a)*i as f64/160.;
       n=double_reflection(curve(prev),curve(t),tangent(prev),tangent(t),n);
       reference=rk4(prev,t,reference,128);
       let u=tangent(t);
       assert!(dot(n,u).abs()<1e-13&&(len(n)-1.).abs()<1e-13);
       assert!(len(sub(n,reference))<3e-5,"{t} {}",len(sub(n,reference)));
       prev=t;
    }
 }
 #[test]fn frenet_inflection_flip(){
    let a=frenet(-0.00001).unwrap();let b=frenet(0.00001).unwrap();
    assert!(dot(a,b)< -0.9999);
 }
}
