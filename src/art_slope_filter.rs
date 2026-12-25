//! Isolated analytic box moments of Fourier slopes and a normalized
//! moment-matched Gaussian. Not exact non-Gaussian convolution or GGX.
#[derive(Clone,Copy,Debug)]
pub struct Tone {pub amplitude:f64,pub omega:f64,pub phase:f64}
#[derive(Clone,Copy,Debug)]
pub struct Moments {pub mean:f64,pub variance:f64}
fn sinc(x:f64)->f64 {
    if x.abs()<1e-5 {1.-x*x/6.+x.powi(4)/120.}
    else {x.sin()/x}
}
pub fn slope(tones:&[Tone],x:f64)->f64 {
    tones.iter().map(|t|t.amplitude*(t.omega*x+t.phase).cos()).sum()
}
pub fn box_moments(tones:&[Tone],x:f64,width:f64)->Option<Moments> {
    if !x.is_finite()||!width.is_finite()||width<0.||tones.len()>32||
    !tones.iter().all(|v|v.amplitude.is_finite()&&v.omega.is_finite()&&v.phase.is_finite()) {return None}
    let mean=tones.iter().map(|t|t.amplitude*(t.omega*x+t.phase).cos()*sinc(t.omega*width*0.5)).sum::<f64>();
    let mut m2=0.;
    for a in tones {
       for b in tones {
          let w0=a.omega-b.omega;
          let w1=a.omega+b.omega;
          m2+=0.5*a.amplitude*b.amplitude*((w0*x+a.phase-b.phase).cos()*sinc(w0*width*0.5)
              +(w1*x+a.phase+b.phase).cos()*sinc(w1*width*0.5));
       }
    }
    if !m2.is_finite()||!mean.is_finite(){return None}
    Some(Moments{mean,variance:(m2-mean*mean).max(0.)})
}
/// Probability density per unit slope², with standard deviations sx, sy.
pub fn density(x:f64,y:f64,sx:f64,sy:f64)->f64 {
    let q=(x/sx).powi(2)+(y/sy).powi(2);
    (-0.5*q).exp()/(std::f64::consts::TAU*sx*sy)
}
#[cfg(test)]
mod tests {
    use super::*;
    const T:[Tone;3]=[Tone{amplitude:0.1,omega:73.,phase:0.9},Tone{amplitude:0.04,omega:211.,phase:2.},Tone{amplitude:0.02,omega:9.,phase:1.}];
    #[test]fn moments_against_midpoint() {
      for x in [0.,0.01,0.13,0.9] {for w in [0.,0.001,0.014,0.08,0.5]{
        let n=20000;let(mut m,mut q)=(0.,0.);
        for i in 0..n {let v=slope(&T,x+w*((i as f64+0.5)/n as f64-0.5));m+=v/n as f64;q+=v*v/n as f64;}
        let r=box_moments(&T,x,w).unwrap();
        assert!((r.mean-m).abs()<2e-8);
        assert!((r.variance-(q-m*m)).abs()<2e-8);
      }}
      assert!(box_moments(&T,0.,-0.1).is_none());
    }
    #[test]fn normalized_and_conservative() {
      for (sx,sy) in [(0.02,0.04),(0.1,0.05),(0.2,0.18)] {
        let n=300;let mut integral=0.;
        for j in 0..n {for i in 0..n{
          let x=sx*(16.*(i as f64+0.5)/n as f64-8.);
          let y=sy*(16.*(j as f64+0.5)/n as f64-8.);
          integral+=density(x,y,sx,sy)*sx*sy*(16./n as f64).powi(2);
        }}
        assert!((integral-1.).abs()<1e-10);
      }
      let a=box_moments(&T,0.,0.).unwrap();assert!(a.variance<1e-16);
    }
}
