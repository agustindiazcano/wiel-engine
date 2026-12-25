//! Neutral atmospheric-art optical witness: spherical, incoherent,
//! single-droplet geometrical rays (one/two internal reflections).
//! Not Mie scattering, a weather simulator or a calibrated sky renderer.
use crate::art_pigments::{blackbody,cmf,display_rgb,FIRST_NM,STEP_NM,BANDS};
pub const BINS:usize=3600;
pub const BIN_DEGREES:f64=180./BINS as f64;
pub const SOLAR_RADIUS_DEGREES:f64=0.266;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Dispersion { Water20C, Constant550 }
/// Daimon & Masumura (2007) 20°C distilled water, wavelength in nanometres.
pub fn water_ior(wavelength_nm:f64)->Option<f64>{
    if !wavelength_nm.is_finite()||!(400.0..=700.0).contains(&wavelength_nm){return None;}
    let x=(wavelength_nm*0.001).powi(2);
    let a=[0.5684027565,0.1726177391,0.02086189578,0.1130748688];
    let c=[0.005101829712,0.01821153936,0.02620722293,10.69792721];
    Some((1.+(0..4).map(|i|a[i]*x/(x-c[i])).sum::<f64>()).sqrt())
}
/// Angular radius from the antisolar direction (0..180 degrees).
pub fn radius(n:f64, impact:f64, order:u8)->Option<f64>{
    if !n.is_finite()||!(1.01..=1.9).contains(&n)||!(0.0..=1.0).contains(&impact)||!(1..=2).contains(&order){return None;}
    let i=impact.asin();let r=(impact/n).asin();
    let d=std::f64::consts::PI*order as f64+2.*i-2.*(1.+order as f64)*r;
    // Angle between outgoing ray and backward incident axis.
    Some((d-std::f64::consts::PI).abs().to_degrees())
}
/// Extremal ray from derivative of the deflection curve.
pub fn stationary(n:f64,order:u8)->Option<(f64,f64)>{
    if !n.is_finite()||!(1..=2).contains(&order)||n<=1.||n>=order as f64+1.{return None;}
    let m=order as f64+1.;
    let x=((m*m-n*n)/(m*m-1.)).sqrt();
    Some((x,radius(n,x,order)?))
}
fn fresnel_pol(n:f64,b:f64)->[f64;2]{
    let ci=(1.-b*b).sqrt();let cr=(1.-(b/n).powi(2)).sqrt();
    [((ci-n*cr)/(ci+n*cr)).powi(2),((n*ci-cr)/(n*ci+cr)).powi(2)]
}
/// Fraction of intercepted parallel unpolarized incident flux returned in a
/// given Debye/geometrical order at impact parameter b (no absorption).
pub fn throughput(n:f64,b:f64,order:u8)->Option<f64>{
    radius(n,b,order)?;
    Some(fresnel_pol(n,b).iter().map(|r|(1.-r).powi(2)*r.powi(order as i32)).sum::<f64>()*0.5)
}
#[derive(Debug)]
pub struct BowLut {
    /// RGB angular density (linear display, unclipped) by angular bin.
    pub primary:Vec<[f64;3]>,
    pub secondary:Vec<[f64;3]>,
    /// Integrated single-droplet fraction per wavelength, each order.
    pub energy:[[f64;BANDS];2],
}
/// Deposit area-uniform incident rays into angle bins, then convolve with
/// a projected uniformly bright solar disk. The last division by spherical
/// annulus solid angle turns intercepted flux fraction into angular density.
/// RGB CMFs and thermal solar spectrum are approximations. LUT is offline.
pub fn build(samples:usize,mode:Dispersion)->Option<BowLut>{
    if !(1024..=65536).contains(&samples){return None;}
    let mut hist=vec![vec![0.;BINS];2*BANDS];
    let mut energy=[[0.;BANDS];2];
    for k in 0..BANDS{
        let w=FIRST_NM+k as f64*STEP_NM;
        let n=water_ior(if mode==Dispersion::Water20C{w}else{550.})?;
        for i in 0..samples{
            let b=((i as f64+0.5)/samples as f64).sqrt();
            for m in 1..=2{
                let a=radius(n,b,m)?;
                let f=throughput(n,b,m)?/samples as f64;
                let j=((a/BIN_DEGREES).floor() as usize).min(BINS-1);
                hist[(m as usize-1)*BANDS+k][j]+=f;
                energy[m as usize-1][k]+=f;
            }
        }
    }
    let width=(SOLAR_RADIUS_DEGREES/BIN_DEGREES).ceil() as isize;
    let mut weights=(-width..=width).map(|i|{
        let x=(i as f64*BIN_DEGREES/SOLAR_RADIUS_DEGREES).abs();
        if x>=1.{0.}else{(1.-x*x).sqrt()}
    }).collect::<Vec<_>>();
    let sum=weights.iter().sum::<f64>();for w in &mut weights{*w/=sum;}
    let light=blackbody(5778.)?;
    let mut white=[0.;3];
    for k in 0..BANDS{
        let q=cmf(FIRST_NM+k as f64*STEP_NM);
        let edge=if k==0||k==BANDS-1{0.5}else{1.};
        for j in 0..3{white[j]+=q[j]*light[k]*edge;}
    }
    let y=white[1];let white=white.map(|x|x/y);
    let mut rgb=[vec![[0.;3];BINS],vec![[0.;3];BINS]];
    for m in 0..2{for a in 0..BINS{
        let lo=(a as f64*BIN_DEGREES).to_radians();
        let hi=((a+1)as f64*BIN_DEGREES).to_radians();
        let solid=std::f64::consts::TAU*(lo.cos()-hi.cos());
        let mut xyz=[0.;3];
        for k in 0..BANDS{
            let h=&hist[m*BANDS+k];
            let f=weights.iter().enumerate().map(|(i,w)|{
                let j=a as isize+i as isize-width;
                if j<0||j>=BINS as isize{0.}else{w*h[j as usize]}
            }).sum::<f64>()/solid;
            let q=cmf(FIRST_NM+k as f64*STEP_NM);
            let edge=if k==0||k==BANDS-1{0.5}else{1.};
            for j in 0..3{xyz[j]+=q[j]*f*light[k]*edge/y;}
        }
        rgb[m][a]=display_rgb(xyz,white)?;
    }}
    let [primary,secondary]=rgb;
    Some(BowLut{primary,secondary,energy})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn extremal_and_dispersion(){
        let blue=water_ior(450.).unwrap();let red=water_ior(650.).unwrap();
        assert!(blue>red&&red>1.33&&blue<1.35);
        let (b,p)=stationary(red,1).unwrap();
        let (_,s)=stationary(red,2).unwrap();
        assert!((41.5..43.).contains(&p));assert!((49.0..=52.0).contains(&s));
        for order in 1..=2{
            let (b,a)=stationary(red,order).unwrap();
            let x=radius(red,b-0.001,order).unwrap();let y=radius(red,b+0.001,order).unwrap();
            if order==1{assert!(a>x&&a>y)}else{assert!(a<x&&a<y)}
        }
        assert!(b>0.8&&b<0.95);
        assert!(stationary(0.9,1).is_none());
        assert!(radius(1.33,1.1,1).is_none());
        assert!(water_ior(350.).is_none());
        assert!(stationary(blue,1).unwrap().1<p);
        assert!(stationary(blue,2).unwrap().1>s);
    }
    #[test]fn radiometric_bounds(){
        for i in 0..1000{
            let b=i as f64/1000.;
            let sum=throughput(1.333,b,1).unwrap()+throughput(1.333,b,2).unwrap();
            assert!(sum>=0.&&sum<=1.);
        }
        let a=build(2048,Dispersion::Constant550).unwrap();
        let b=build(2048,Dispersion::Water20C).unwrap();
        assert!(a.primary.iter().chain(&b.primary).flatten().all(|x|x.is_finite()));
        assert!(b.energy.iter().flatten().all(|x|*x>0.&&*x<1.));
        assert!(b.energy[0].iter().zip(b.energy[1]).all(|(a,b)|*a>b));
    }
}
