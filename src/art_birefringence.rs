//! Isolated ideal linearly birefringent alpha-quartz plate between polarizers.
//! Ghosh room-temperature dispersion; excludes optical activity, multiple
//! reflections, walk-off, absorption, and depolarization.
use crate::art_pigments::{cmf,display_rgb};
pub fn indices(wavelength_nm:f64)->Option<(f64,f64)>{
 if !wavelength_nm.is_finite()||!(400. ..=700.).contains(&wavelength_nm){return None}
 let l=(wavelength_nm/1000.).powi(2);
 let no=(1.+0.28604141+1.07044083*l/(l-0.0100585997)+1.10202242*l/(l-100.)).sqrt();
 let ne=(1.+0.28851804+1.09509924*l/(l-0.0102101864)+1.15662475*l/(l-100.)).sqrt();
 Some((no,ne))
}
/// Cosine of angle between propagation direction and optical axis.
pub fn retardance(w:f64,cos_axis:f64,d_um:f64)->Option<f64>{
 if !cos_axis.is_finite()||!(0. ..=1.).contains(&cos_axis)||!d_um.is_finite()||!(0. ..=180.).contains(&d_um){return None}
 let(no,ne)=indices(w)?;let c=cos_axis*cos_axis;
 let eff=1./(c/(no*no)+(1.-c)/(ne*ne)).sqrt();
 Some(std::f64::consts::TAU*(eff-no)*d_um*1000./w)
}
/// Ideal transmission fraction relative to already linearly polarized light.
pub fn crossed(w:f64,cos_axis:f64,d_um:f64,azimuth:f64)->Option<f64>{
 if !azimuth.is_finite(){return None}
 let delta=retardance(w,cos_axis,d_um)?;
 Some((2.*azimuth).sin().powi(2)*(0.5*delta).sin().powi(2))
}
/// Spectral RGB at maximum crossed transmission orientation φ=45°.
pub fn rgb(c:f64,d:f64,steps:usize)->Option<[f64;3]>{
 if !(16..=601).contains(&steps){return None}
 let(mut xyz,mut white)=([0.;3],[0.;3]);
 for i in 0..steps{
   let w=400.+300.*i as f64/(steps-1)as f64;
   let r=crossed(w,c,d,std::f64::consts::FRAC_PI_4)?;
   let e=(550./w).powi(5)/(1.438776877e7/(w*6500.)).exp_m1();
   let weight=if i==0||i==steps-1{0.5}else{1.};
   let a=cmf(w);for j in 0..3{white[j]+=a[j]*e*weight;xyz[j]+=a[j]*e*weight*r;}
 }
 let y=white[1];display_rgb(xyz.map(|x|x/y),white.map(|x|x/y))
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn extinction_and_limits(){
  let (o,e)=indices(550.).unwrap();assert!((e-o-0.0092).abs()<0.0004);
  for w in [400.,500.,550.,633.,700.]{
   for d in [0.,30.,90.,180.]{
    assert!(crossed(w,1.,d,0.73).unwrap()<1e-20);
    assert!(crossed(w,0.25,d,0.).unwrap()<1e-20);
    assert!((crossed(w,0.,d,0.5).unwrap()-crossed(w,0.,d,0.5+std::f64::consts::FRAC_PI_2).unwrap()).abs()<1e-13);
    assert!((0. ..=1.).contains(&crossed(w,0.,d,0.78).unwrap()));
   }
  }
  assert!(indices(800.).is_none());assert!(crossed(550.,1.1,30.,0.).is_none());
 }
 #[test]fn spectral_convergence(){
   for c in [0.,0.3,0.7,1.]{for d in [5.,30.,65.,120.,170.]{
    let a=rgb(c,d,61).unwrap();let b=rgb(c,d,301).unwrap();
    assert!(a.iter().zip(b).all(|(a,b)|(a-b).abs()<0.003));
   }}
 }
}
