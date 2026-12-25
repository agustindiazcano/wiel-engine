//! Neutral diffuse art pigment experiments; no measured pigment library.
//! Two-flux Kubelka–Munk infinite-layer approximation with spectral K and S.
//! Not a color-to-spectrum inversion, and not used by the production renderer.
pub const BANDS:usize=31;
pub const FIRST_NM:f64=400.;
pub const STEP_NM:f64=10.;
pub type Spectrum=[f64;BANDS];
#[derive(Clone,Debug)]
pub struct Pigment {pub absorption:Spectrum,pub scattering:Spectrum}
fn valid(p:&Pigment)->bool{
    p.absorption.iter().all(|v|v.is_finite()&&*v>=0.&&*v<=1e4)&&
    p.scattering.iter().all(|v|v.is_finite()&&*v>=1e-4&&*v<=1e4)
}
/// Stable inverse of (1-R)^2/(2R), without subtracting nearly equal
/// numbers for strongly absorbing pigments.
pub fn infinite_reflectance(k:f64,s:f64)->Option<f64>{
    if !k.is_finite()||!s.is_finite()||k<0.||s<=0. {return None;}
    let x=k/s;
    if !x.is_finite(){return None;}
    // sqrt(x)*sqrt(x+2), with an equivalent scaled form for a huge x.
    Some(if x>1e150 {0.5/x} else {1./(1.+x+(x*(x+2.)).sqrt())})
}
/// Reconstruct K from known infinite-layer R and a *supplied* positive S.
/// Pure reflectance alone cannot identify the two coefficients separately.
pub fn from_reflectance(r:Spectrum,s:Spectrum)->Option<Pigment>{
    if !r.iter().all(|v|v.is_finite()&&*v>0.&&*v<=1.){return None;}
    let p=Pigment{absorption:std::array::from_fn(|i|s[i]*(1.-r[i]).powi(2)/(2.*r[i])),scattering:s};
    valid(&p).then_some(p)
}
/// Weighted homogeneous mixture, concentrations nonnegative, normalized.
pub fn mix(pairs:&[(&Pigment,f64)])->Option<Spectrum>{
    if pairs.is_empty()||pairs.iter().any(|(p,c)|!valid(p)||!c.is_finite()||*c<0.){return None;}
    let total=pairs.iter().map(|(_,c)|c).sum::<f64>();
    if !total.is_finite()||total<=0.{return None;}
    let mut r=[0.;BANDS];
    for i in 0..BANDS{
        let k=pairs.iter().map(|(p,c)|p.absorption[i]*(c/total)).sum();
        let s=pairs.iter().map(|(p,c)|p.scattering[i]*(c/total)).sum();
        r[i]=infinite_reflectance(k,s)?;
    }
    Some(r)
}
fn gauss(w:f64,p:f64,a:f64,b:f64)->f64{
    let t=(w-p)*if w<p{a}else{b};(-0.5*t*t).exp()
}
/// Wyman et al. 2013 Eq. 4, analytic approximation to CIE 1931 2° CMFs.
pub fn cmf(w:f64)->[f64;3]{
    [
        (0.362*gauss(w,442.,0.0624,0.0374)+1.056*gauss(w,599.8,0.0264,0.0323)-0.065*gauss(w,501.1,0.0490,0.0382)).max(0.),
        0.821*gauss(w,568.8,0.0213,0.0247)+0.286*gauss(w,530.9,0.0613,0.0322),
        1.217*gauss(w,437.,0.0845,0.0278)+0.681*gauss(w,459.,0.0385,0.0725),
    ]
}
/// Planck-shaped illuminant, normalized to arbitrary scale at 550 nm.
/// This is *not* the CIE D65 daylight spectrum.
pub fn blackbody(k:f64)->Option<Spectrum>{
    if !k.is_finite()||!(2000.0..=10000.0).contains(&k){return None;}
    let planck=|w:f64|(550./w).powi(5)/(1.438776877e7/(w*k)).exp_m1();
    let p550=planck(550.);
    Some(std::array::from_fn(|i|planck(FIRST_NM+STEP_NM*i as f64)/p550))
}
/// Trapezoidal 400–700 nm quadrature; normalize Y by the supplied
/// illuminant. Approximate CMFs, not colorimeter accuracy.
pub fn xyz(r:&Spectrum,light:&Spectrum)->Option<[f64;3]>{
    if !r.iter().all(|x|x.is_finite()&&(0.0..=1.0).contains(x))||
       !light.iter().all(|x|x.is_finite()&&*x>=0.){return None;}
    let mut v=[0.;3];let mut y=0.;
    for i in 0..BANDS{
        let w=if i==0||i==BANDS-1{0.5}else{1.};
        let c=cmf(FIRST_NM+STEP_NM*i as f64);
        let e=light[i]*w;y+=c[1]*e;
        for j in 0..3{v[j]+=c[j]*r[i]*e;}
    }
    if !y.is_finite()||y<=0.{return None;}
    let v=v.map(|x|x/y);
    v.iter().all(|x|x.is_finite()).then_some(v)
}
fn mul(m:[[f64;3];3],v:[f64;3])->[f64;3]{
    m.map(|a|a[0]*v[0]+a[1]*v[1]+a[2]*v[2])
}
/// Bradford chromatic adaptation from a reference white to D65, followed
/// by XYZ-to-linear-sRGB matrix. Returns unclipped channels, so gamut
/// limitations are explicit to the caller. White balance is user-selected.
pub fn display_rgb(xyz:[f64;3],reference_white:[f64;3])->Option<[f64;3]>{
    if !xyz.iter().chain(&reference_white).all(|x|x.is_finite()&&*x>=0.){return None;}
    let br=[[0.8951,0.2664,-0.1614],[-0.7502,1.7135,0.0367],[0.0389,-0.0685,1.0296]];
    let inv=[[0.9869929,-0.1470543,0.1599627],[0.4323053,0.5183603,0.0492912],[-0.0085287,0.0400428,0.9684867]];
    let a=mul(br,reference_white);let b=mul(br,[0.95047,1.,1.08883]);
    if a.iter().any(|x|*x<=1e-8){return None;}
    let p=mul(br,xyz);
    let adapted=mul(inv,std::array::from_fn(|i|p[i]*b[i]/a[i]));
    Some(mul([[3.2404542,-1.5371385,-0.4985314],[-0.9692660,1.8760108,0.0415560],[0.0556434,-0.2040259,1.0572252]],adapted))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn absorption_roundtrip_and_mixing(){
        for i in 1..1000{
            let r=i as f64/1000.;
            let a=from_reflectance([r;BANDS],[0.8;BANDS]).unwrap();
            let b=mix(&[(&a,1.)]).unwrap();
            assert!((b[0]-r).abs()<1e-12);
        }
        let a=from_reflectance([0.3;BANDS],[0.5;BANDS]).unwrap();
        let b=from_reflectance([0.8;BANDS],[2.;BANDS]).unwrap();
        assert_eq!(mix(&[(&a,5.),(&b,3.)]),mix(&[(&b,3.),(&a,5.)]));
        let x=mix(&[(&a,0.5),(&b,0.5)]).unwrap()[0];
        assert!(x>0.3&&x<0.8);
        assert!(mix(&[(&a,-1.),(&b,2.)]).is_none());
        assert!(from_reflectance([0.;BANDS],[1.;BANDS]).is_none());
        assert!(infinite_reflectance(1.,0.).is_none());
    }
    #[test]fn finite_slab_recurrence_converges(){
        // Independent repeated finite two-flux slab adding, black backing.
        // Compare stable infinite-layer expression against its limit.
        for (k,s) in [(0.03f64,1.),(0.2,1.7),(1.,0.8),(12.,2.),(0.,1.)]{
            let a=1.+k/s;let b=(a*a-1.).sqrt();
            let x=b*s*0.03;
            let (r,t)=if b>1e-8{(x.sinh()/(a*x.sinh()+b*x.cosh()),b/(a*x.sinh()+b*x.cosh()))}else{(s*0.03/(1.+s*0.03),1./(1.+s*0.03))};
            let mut stack=0.;
            for _ in 0..10000{stack=r+t*t*stack/(1.-r*stack);}
            let limit=infinite_reflectance(k,s).unwrap();
            assert!((stack-limit).abs()<if k==0.{0.004}else{1e-9});
        }
    }
    #[test]fn white_balance_and_neutral(){
        for k in [2500.,3200.,6500.,10000.]{
            let light=blackbody(k).unwrap();
            let white=xyz(&[1.;BANDS],&light).unwrap();
            let rgb=display_rgb(white,white).unwrap();
            assert!(rgb.iter().all(|x|(*x-1.).abs()<2e-6));
            let half=display_rgb(xyz(&[0.5;BANDS],&light).unwrap(),white).unwrap();
            assert!(half.iter().all(|x|(*x-0.5).abs()<1e-6));
        }
        assert!(xyz(&[1.;BANDS],&[0.;BANDS]).is_none());
    }
}
