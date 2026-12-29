//! Opt-in neutral art: coherent reflection of a single transparent dielectric
//! thin film on a dielectric substrate. No production renderer integration;
//! no conductor, absorbing layers, rough-film BRDF, or measured material.
use crate::art_pigments::{cmf,display_rgb};
#[derive(Clone,Copy,Debug)]
pub struct Film{pub incident:f64,pub film:f64,pub substrate:f64}
impl Default for Film{fn default()->Self{Self{incident:1.,film:1.38,substrate:2.1}}}
fn valid(f:Film)->bool{
    [f.incident,f.film,f.substrate].iter().all(|v|v.is_finite()&&(1.0..=3.0).contains(v))&&
    f.film>=f.incident&&f.substrate>=f.incident
}
/// Fresnel signed amplitude using tangential electric-field convention.
/// s wave admittance q=n*cos(theta), p wave q=n/cos(theta). The latter's
/// sign differs from a common p-polarization basis but relative signs
/// between interfaces are preserved.
fn amplitudes(f:Film,c0:f64)->Option<([f64;2],[f64;2],f64)>{
    if !valid(f)||!(0.0..=1.0).contains(&c0){return None;}
    let sin2=(1.-c0*c0)*f.incident*f.incident;
    let c1=(1.-sin2/(f.film*f.film)).max(0.).sqrt();
    let c2=(1.-sin2/(f.substrate*f.substrate)).max(0.).sqrt();
    // Grazing normal limit; directly return perfect first-interface reflection.
    let cos=[c0.max(1e-10),c1.max(1e-10),c2.max(1e-10)];let n=[f.incident,f.film,f.substrate];
    let s=std::array::from_fn::<_,3,_>(|i|n[i]*cos[i]);
    let p=std::array::from_fn::<_,3,_>(|i|n[i]/cos[i]);
    let r=|a:[f64;3]|[(a[0]-a[1])/(a[0]+a[1]),(a[1]-a[2])/(a[1]+a[2])];
    Some((r(s),r(p),c1))
}
/// Airy reflectance, average of s and p, in [0,1]. Angles in external
/// incident medium, wavelength and film thickness in nm. Infinite coherent
/// internal round trips are included; no phase randomization.
pub fn reflectance(f:Film,cosine:f64,thickness_nm:f64,wavelength_nm:f64)->Option<f64>{
    if !thickness_nm.is_finite()||!(0.0..=2000.0).contains(&thickness_nm)||
       !wavelength_nm.is_finite()||!(400.0..=700.0).contains(&wavelength_nm){return None;}
    let (s,p,c1)=amplitudes(f,cosine)?;
    let phase=4.*std::f64::consts::PI*f.film*thickness_nm*c1/wavelength_nm;
    let cp=phase.cos();
    let airy=|r:[f64;2]|{
        let cross=2.*r[0]*r[1]*cp;
        ((r[0]*r[0]+r[1]*r[1]+cross)/(1.+(r[0]*r[1]).powi(2)+cross)).clamp(0.,1.)
    };
    Some((airy(s)+airy(p))*0.5)
}
/// Spectral integration under approximate 6500 K thermal white, adapted
/// to display D65. Returns unclipped linear display RGB; not measured D65.
pub fn rgb(f:Film,cosine:f64,thickness_nm:f64,steps:usize)->Option<[f64;3]>{
    if !(16..=601).contains(&steps){return None;}
    let mut xyz=[0.;3];let mut white=[0.;3];
    for i in 0..steps{
        let w=400.+300.*i as f64/(steps-1)as f64;
        let r=reflectance(f,cosine,thickness_nm,w)?;
        let e=(550./w).powi(5)/(1.438776877e7/(w*6500.)).exp_m1();
        let weight=if i==0||i==steps-1{0.5}else{1.};
        let c=cmf(w);
        for j in 0..3{white[j]+=c[j]*e*weight;xyz[j]+=c[j]*e*weight*r;}
    }
    let y=white[1];
    display_rgb(xyz.map(|x|x/y),white.map(|x|x/y))
}
/// Deliberately crude comparator: one wavelength per nominal R/G/B channel,
/// no spectral color matching. May introduce false saturated colors.
pub fn point_rgb(f:Film,cosine:f64,d:f64)->Option<[f64;3]>{
    Some([reflectance(f,cosine,d,610.)?,reflectance(f,cosine,d,550.)?,reflectance(f,cosine,d,460.)?])
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn limits_and_bounds(){
        let f=Film::default();
        for i in 1..100{
            let c=i as f64/100.;
            let z=reflectance(f,c,0.,550.).unwrap();
            let ci=(1.-(1.-c*c)/(f.substrate*f.substrate)).sqrt();
            let rs=((c-f.substrate*ci)/(c+f.substrate*ci)).powi(2);
            let rp=((f.substrate*c-ci)/(f.substrate*c+ci)).powi(2);
            assert!((z-(rs+rp)*0.5).abs()<1e-12);
            for d in [100.,300.,650.,1200.]{for w in [400.,500.,600.,700.]{
                let r=reflectance(f,c,d,w).unwrap();assert!((0.0..=1.0).contains(&r));
            }}
        }
        // When film and substrate match, thickness has no optical effect.
        let g=Film{film:1.5,substrate:1.5,..f};
        assert!((reflectance(g,0.8,0.,550.).unwrap()-reflectance(g,0.8,860.,550.).unwrap()).abs()<1e-12);
        assert!(reflectance(f,0.8,-1.,550.).is_none());
    }
    #[test]fn spectral_integration_convergence(){
        let f=Film::default();
        for c in [0.2,0.4,0.6,0.8,1.]{
            for d in [0.,150.,300.,450.,600.,900.,1200.]{
               let a=rgb(f,c,d,61).unwrap();let b=rgb(f,c,d,301).unwrap();
               assert!(a.iter().zip(b).all(|(a,b)|(a-b).abs()<0.003));
            }
        }
    }
}
