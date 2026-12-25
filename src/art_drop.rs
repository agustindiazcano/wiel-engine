//! Opt-in axisymmetric pinned-drop transport visual model, inspired by the
//! thin-drop coffee-ring limit. Zero diffusion, no substrate adsorption.
#[derive(Clone,Debug)]
pub struct Deposit { pub mobile:Vec<f64>,pub captured:Vec<f64> }
impl Deposit {
    pub fn total(&self)->f64{self.mobile.iter().chain(&self.captured).sum()}
    pub fn density(&self)->Vec<f64>{
        let n=self.mobile.len() as f64;
        self.mobile.iter().zip(&self.captured).enumerate().map(|(i,(m,c))|(m+c)*n*n/(2.*i as f64+1.)).collect()
    }
}
/// Initial mass inside radius r, normalized by total pigment.
pub fn initial_cdf(r:f64)->f64{let a=1.-r.clamp(0.,1.).powi(2);1.-a*a}
/// Exact outward solution for mobile tracer in the normalized thin-drop
/// cap. None means it has arrived at the absorbing contact line.
pub fn trajectory(r0:f64,t:f64)->Option<Option<f64>>{
    if !r0.is_finite()||!t.is_finite()|| !(0. ..=1.).contains(&r0)|| !(0. ..1.).contains(&t){return None}
    let b=(1.-r0*r0).powf(1.5);
    let z=1.-(1.-b)*(1.-t).powf(-0.75);
    Some(if z<=0.{None}else{Some((1.-z.powf(2./3.)).max(0.).sqrt())})
}
/// Present mobile pigment enclosed by r; captured rim mass is excluded,
/// even at r=1, so it is available separately for a display kernel.
pub fn mobile_cdf(r:f64,t:f64)->Option<f64>{
    if !r.is_finite()||!t.is_finite()|| !(0. ..=1.).contains(&r)|| !(0. ..1.).contains(&t){return None}
    let b=(1.-r*r).powf(1.5);
    let b0=1.-(1.-b)*(1.-t).powf(0.75);
    Some(1.-b0.powf(4./3.))
}
pub fn captured_mass(t:f64)->Option<f64>{Some(1.-mobile_cdf(1.,t)?)}
/// Regularized art depiction of captured material across a finite inner
/// annulus. Each cell receives the exact area integral of a linear radial
/// kernel. Width is illustrative, not predicted by the singular model.
pub fn bake(n:usize,t:f64,width:f64,transport:bool)->Option<Deposit>{
    if !(16..=8192).contains(&n)|| !width.is_finite()||width<=0.||width>0.5{return None}
    let ring=captured_mass(t)?;
    let time=if transport{t}else{0.};
    let captured=if transport{ring}else{0.};
    let r0=1.-width;
    let integral=|r:f64|{let x=(r-r0).max(0.);r0*x*x/2.+x.powi(3)/3.};
    let denom=integral(1.);
    let mut out=Deposit{mobile:Vec::with_capacity(n),captured:Vec::with_capacity(n)};
    for i in 0..n{
        let a=i as f64/n as f64;let b=(i+1)as f64/n as f64;
        out.mobile.push((mobile_cdf(b,time)?-mobile_cdf(a,time)?).max(0.));
        out.captured.push(captured*(integral(b)-integral(a))/denom);
    }
    Some(out)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn conservation_and_order(){
   for t in [0.,0.2,0.55,0.86,0.98,0.9999]{
    for n in [32,128,1024]{
      for tr in [false,true]{
        let d=bake(n,t,0.047,tr).unwrap();
        assert!((d.total()-1.).abs()<2e-13);
        assert!(d.mobile.iter().chain(&d.captured).all(|&v|v>=0.));
        assert!((d.captured.iter().sum::<f64>()-if tr{captured_mass(t).unwrap()}else{0.}).abs()<2e-13);
      }
    }
    for i in 1..100 {
      let r=i as f64/100.;
      if let Some(q)=trajectory(r,t).unwrap(){
        assert!(q>=r-1e-12);
        assert!((mobile_cdf(q,t).unwrap()-initial_cdf(r)).abs()<3e-13);
      }
    }
   }
 }
 #[test]fn limits(){
   assert_eq!(captured_mass(0.).unwrap(),0.);
   assert!(captured_mass(0.9999).unwrap()>0.998);
   assert!(bake(12,0.4,0.04,true).is_none());
   assert!(bake(64,1.,0.04,true).is_none());
   assert!(trajectory(f64::NAN,0.4).is_none());
 }
}
