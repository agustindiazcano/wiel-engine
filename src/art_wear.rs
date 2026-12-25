//! Opt-in offline geometry-guided decorative surface wear mask.
//! Rolling-ball clearance is sampled, not a full erosion simulation.
#[derive(Clone,Copy,Debug)]
pub struct Surface {
    pub height:f64, pub normal:[f64;3], pub mean_curvature:f64,
}
/// Interior central stencil, positive convexity for an outward-up graph.
/// Caller supplies a padded height domain and physical-unit spacing.
pub fn differential(f:impl Fn(f64,f64)->f64,x:f64,y:f64,h:f64)->Option<Surface>{
    if ![x,y,h].into_iter().all(f64::is_finite)||h<=0.{return None}
    let z=f(x,y);let a=f(x+h,y);let b=f(x-h,y);let c=f(x,y+h);let d=f(x,y-h);
    let dx=(a-b)/(2.*h);let dy=(c-d)/(2.*h);
    let xx=(a+b-2.*z)/(h*h);let yy=(c+d-2.*z)/(h*h);
    let xy=(f(x+h,y+h)-f(x+h,y-h)-f(x-h,y+h)+f(x-h,y-h))/(4.*h*h);
    let n=(1.+dx*dx+dy*dy).sqrt();
    let mean=-((1.+dy*dy)*xx-2.*dx*dy*xy+(1.+dx*dx)*yy)/(2.*n.powi(3));
    if ![z,dx,dy,mean,n].into_iter().all(f64::is_finite){return None}
    Some(Surface{height:z,normal:[-dx/n,-dy/n,1./n],mean_curvature:mean})
}
/// Sample a sphere tangent to the graph. Positive penetration means that
/// neighboring geometry would obstruct access by that spherical probe. An
/// unobserved collision is possible between samples: refine before adoption.
pub fn penetration(f:impl Fn(f64,f64)->f64,x:f64,y:f64,s:Surface,r:f64,rings:usize,sectors:usize)->Option<f64>{
    if ![x,y,r,s.height,s.mean_curvature,s.normal[0],s.normal[1],s.normal[2]].into_iter().all(f64::is_finite)
        || r<=0. || !(1..=128).contains(&rings)||!(4..=256).contains(&sectors)
        || s.normal[2]<=0. || (s.normal.iter().map(|x|x*x).sum::<f64>()-1.).abs()>1e-6{return None}
    let center=[x+r*s.normal[0],y+r*s.normal[1],s.height+r*s.normal[2]];
    let mut out=0f64;
    let mut sample=|u:f64,v:f64,q:f64|->Option<()> {
        let z=f(center[0]+u,center[1]+v);
        if !z.is_finite(){return None}
        out=out.max(z-(center[2]-q));Some(())
    };
    sample(0.,0.,r)?;
    for i in 1..=rings{
        let a=std::f64::consts::FRAC_PI_2*i as f64/rings as f64;
        let rho=r*a.sin();let z=r*a.cos();
        for j in 0..sectors{
            let theta=std::f64::consts::TAU*j as f64/sectors as f64;
            sample(rho*theta.cos(),rho*theta.sin(),z)?;
        }
    }Some(out)
}
pub fn smooth(lo:f64,hi:f64,x:f64)->f64{let t=((x-lo)/(hi-lo)).clamp(0.,1.);t*t*(3.-2.*t)}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn sign_and_scale(){
   for scale in [0.5,1.,2.]{
    let h=1e-4*scale;
    let f=|x:f64,y:f64| -(x*x+y*y)/(2.*scale);
    let s=differential(f,0.,0.,h).unwrap();
    assert!((s.mean_curvature-1./scale).abs()<1e-11);
    let s=differential(|x,y|-f(x,y),0.,0.,h).unwrap();
    assert!((s.mean_curvature+1./scale).abs()<1e-11);
   }
   let s=differential(|x,y|0.9*x-1.4*y+0.2,0.1,-0.1,1e-3).unwrap();
   assert!(s.mean_curvature.abs()<1e-8);
   let p=penetration(|x,y|0.9*x-1.4*y+0.2,0.1,-0.1,s,0.3,12,48).unwrap();
   assert!(p<1e-10);
 }
 #[test]fn inaccessible_high_curvature(){
    let simple=|x:f64,y:f64| 0.05*(-50.*(x*x+y*y)).exp();
    let recessed=|x:f64,y:f64|simple(x,y)+0.2*(-400.*((x*x+y*y).sqrt()-0.18).powi(2)).exp();
    let a=differential(simple,0.,0.,1e-4).unwrap();
    let b=differential(recessed,0.,0.,1e-4).unwrap();
    assert!(a.mean_curvature>0. && b.mean_curvature>0.);
    assert!(penetration(simple,0.,0.,a,0.35,12,48).unwrap()<1e-9);
    assert!(penetration(recessed,0.,0.,b,0.35,12,48).unwrap()>0.05);
    assert!(differential(simple,0.,0.,0.).is_none());
    assert!(penetration(simple,0.,0.,a,-1.,12,48).is_none());
 }
}
