//! Opt-in rotation-minimizing sampled frames for open decorative sweeps.
//! Double reflection (Wang et al.) with explicit degeneracy checks.
use glam::DVec3;
#[derive(Clone,Copy,Debug)]
pub struct Frame{pub tangent:DVec3,pub normal:DVec3,pub binormal:DVec3}
fn unit(v:DVec3)->Option<DVec3>{if v.is_finite()&&v.length_squared()>1e-20{Some(v.normalize())}else{None}}
fn frame(t:DVec3,n:DVec3)->Option<Frame>{
 let tangent=unit(t)?;let normal=unit(n-tangent*tangent.dot(n))?;
 Some(Frame{tangent,normal,binormal:tangent.cross(normal)})
}
fn reflect(x:DVec3,v:DVec3)->Option<DVec3>{
 let d=v.length_squared();if !d.is_finite()||d<1e-20{return None}Some(x-v*(2.*v.dot(x)/d))
}
pub fn double_reflection(points:&[DVec3],tangents:&[DVec3],initial:DVec3)->Option<Vec<Frame>>{
 if points.len()!=tangents.len()||points.len()<2||points.len()>100_000||points.iter().any(|p|!p.is_finite()){return None}
 let mut out=Vec::with_capacity(points.len());out.push(frame(tangents[0],initial)?);
 for i in 0..points.len()-1{
   let f=out[i];let t1=unit(tangents[i+1])?;
   if f.tangent.dot(t1)< -0.999999{return None}
   let v1=points[i+1]-points[i];
   let r1=reflect(f.normal,v1)?;let tl=reflect(f.tangent,v1)?;
   let v2=t1-tl;
   out.push(frame(t1,reflect(r1,v2)?)?);
 }
 Some(out)
}
/// Principal Frenet normal from first and second curve derivatives; undefined
/// at curvature zero, deliberately not allowed to silently flip/guess there.
pub fn frenet(first:DVec3,second:DVec3)->Option<Frame>{frame(first,second)}
/// Neutral open decorative spline-like analytic curve with an inflection
/// near midpoint. The derivatives are with respect to normalized parameter.
pub fn witness(t:f64)->(DVec3,DVec3,DVec3){
 let a=4.*std::f64::consts::PI;let b=6.*std::f64::consts::PI;
 let x=DVec3::new(4.2*(t-0.5),0.34*(a*t).sin(),0.12*(b*t).sin());
 let d=DVec3::new(4.2,0.34*a*(a*t).cos(),0.12*b*(b*t).cos());
 let dd=DVec3::new(0.,-0.34*a*a*(a*t).sin(),-0.12*b*b*(b*t).sin());
 (x,d,dd)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn stable_open_frames(){
  let p=(0..96).map(|i|witness(0.02+0.96*i as f64/95.)).collect::<Vec<_>>();
  let x=p.iter().map(|v|v.0).collect::<Vec<_>>();let t=p.iter().map(|v|v.1).collect::<Vec<_>>();
  let n=frenet(p[0].1,p[0].2).unwrap().normal;
  let q=double_reflection(&x,&t,n).unwrap();
  for f in &q{
   assert!((f.normal.length()-1.).abs()<1e-12 && f.normal.dot(f.tangent).abs()<1e-12);
   assert!(f.binormal.dot(f.normal).abs()<1e-12 && (f.binormal.length()-1.).abs()<1e-12);
  }
  let mut xr=x.clone();let mut tr=t.clone();xr.reverse();tr.reverse();
  let b=double_reflection(&xr,&tr,q.last().unwrap().normal).unwrap();
  assert!(q.iter().zip(b.iter().rev()).all(|(a,b)|(a.normal-b.normal).length()<1e-10));
  let fr=p.iter().map(|p|frenet(p.1,p.2).unwrap()).collect::<Vec<_>>();
  assert!(fr.windows(2).any(|f|f[0].normal.dot(f[1].normal)< -0.8));
  assert!(q.windows(2).all(|f|f[0].normal.dot(f[1].normal)>0.8));
 }
 #[test]fn straight_and_invalid(){
   let x=[DVec3::ZERO,DVec3::X,DVec3::X*2.];let t=[DVec3::X;3];
   let f=double_reflection(&x,&t,DVec3::Y).unwrap();
   assert!(f.iter().all(|s|(s.normal-DVec3::Y).length()<1e-12));
   assert!(frenet(DVec3::X,DVec3::ZERO).is_none());
   assert!(double_reflection(&[x[0],x[0]],&t[..2],DVec3::Y).is_none());
 }
}
