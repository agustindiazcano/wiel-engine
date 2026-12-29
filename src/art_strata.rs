//! Kinematic passive layers for isolated decorative geological art.
//! Area-preserving maps built from invertible shears, not tectonic dynamics.
use std::f64::consts::TAU;
pub type Point=[f64;2];
#[derive(Clone,Copy,Debug)]
pub struct Shear {pub amplitude:f64,pub cycles:u32,pub phase:f64}
impl Shear{
    pub fn valid(self)->bool{self.amplitude.is_finite()&&self.amplitude.abs()<=2.&&self.phase.is_finite()&&(1..=8).contains(&self.cycles)}
    pub fn displacement(self,x:f64)->f64{let t=self.cycles as f64*x+self.phase;self.amplitude*(t.sin()+0.18*(2.*t+0.7).sin())}
    pub fn slope(self,x:f64)->f64{let t=self.cycles as f64*x+self.phase;self.amplitude*self.cycles as f64*(t.cos()+0.36*(2.*t+0.7).cos())}
}
#[derive(Clone,Copy,Debug)]
pub struct Fold {pub pairs:[[Shear;2];2]}
impl Fold {
    pub fn variant(seed:u32)->Self{
        let offset=(seed%1000)as f64*0.731;
        Self {pairs:[
            [Shear{amplitude:0.86,cycles:2,phase:0.2+offset},Shear{amplitude:1.04,cycles:1,phase:0.8-offset}],
            [Shear{amplitude:0.28,cycles:3,phase:1.2+offset},Shear{amplitude:0.34,cycles:2,phase:-0.6+offset}]
        ]}
    }
    fn valid(self,p:Point)->bool{p.into_iter().all(f64::is_finite)&&self.pairs.into_iter().flatten().all(Shear::valid)}
    /// Forward coordinates on lifted periodic plane; no wrap until sampling.
    pub fn forward(self,mut p:Point)->Option<Point>{
        if !self.valid(p){return None}
        for [sx,sy] in self.pairs { p[0]+=sx.displacement(p[1]);p[1]+=sy.displacement(p[0]); }
        Some(p)
    }
    pub fn inverse(self,mut p:Point)->Option<Point>{
        if !self.valid(p){return None}
        for [sx,sy] in self.pairs.into_iter().rev(){p[1]-=sy.displacement(p[0]);p[0]-=sx.displacement(p[1]);}
        Some(p)
    }
    /// Naive simultaneous inverse-looking map, with identical parameters.
    /// Returns transformed point and analytical signed determinant; not
    /// guaranteed invertible. This is a deliberately rejected control.
    pub fn simultaneous(self,mut p:Point)->Option<(Point,f64)>{
        if !self.valid(p){return None}
        let mut det=1.;
        for [sx,sy] in self.pairs.into_iter().rev(){
            det*=1.-sx.slope(p[1])*sy.slope(p[0]);
            p=[p[0]-sx.displacement(p[1]),p[1]-sy.displacement(p[0])];
        } Some((p,det))
    }
    pub fn wrap(p:Point)->Point{p.map(|x|x.rem_euclid(TAU))}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn invertible_area_and_periodicity(){
   for seed in [0,1,399] {
    let f=Fold::variant(seed); let mut neg=0;
    for i in 0..64 {for j in 0..64{
      let p=[(i as f64+0.5)*TAU/64.,(j as f64+0.5)*TAU/64.];
      let q=f.forward(p).unwrap();let b=f.inverse(q).unwrap();
      assert!(p.into_iter().zip(b).all(|(a,b)|(a-b).abs()<1e-12));
      let e=1e-5;
      let a=f.inverse([p[0]+e,p[1]]).unwrap();let b=f.inverse([p[0]-e,p[1]]).unwrap();
      let c=f.inverse([p[0],p[1]+e]).unwrap();let d=f.inverse([p[0],p[1]-e]).unwrap();
      let det=((a[0]-b[0])*(c[1]-d[1])-(a[1]-b[1])*(c[0]-d[0]))/(4.*e*e);
      assert!((det-1.).abs()<1e-7);
      let a=f.inverse(p).unwrap();let b=f.inverse([p[0]+TAU,p[1]-TAU]).unwrap();
      assert!((b[0]-a[0]-TAU).abs()<1e-12&&(b[1]-a[1]+TAU).abs()<1e-12);
      if f.simultaneous(p).unwrap().1<0.{neg+=1;}
    }}
    assert!(neg>100);
   }
 }
 #[test]fn reject_bad_input(){
    let mut f=Fold::variant(0);
    assert!(f.inverse([f64::NAN,0.]).is_none());
    f.pairs[0][0].cycles=0;assert!(f.inverse([0.,0.]).is_none());
 }
}
