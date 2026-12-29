//! Offline, decorative material appearance experiment. Not a runtime shader.
//! Slope-space Gaussian filtering, after Olano & Baker (2010).
#[derive(Clone, Copy, Debug, Default)]
pub struct Moments {
    pub n: u64,
    pub mean: [f64; 2],
    pub m2: [f64; 3], // xx, xy, yy central sum
}
impl Moments {
    pub fn add(&mut self, p: [f64;2]) {
        assert!(p.iter().all(|v| v.is_finite()));
        self.n += 1;
        let d = [p[0]-self.mean[0], p[1]-self.mean[1]];
        self.mean[0] += d[0]/self.n as f64;
        self.mean[1] += d[1]/self.n as f64;
        self.m2[0] += d[0]*(p[0]-self.mean[0]);
        self.m2[1] += d[0]*(p[1]-self.mean[1]);
        self.m2[2] += d[1]*(p[1]-self.mean[1]);
    }
    pub fn merge(self, other: Self) -> Self {
        if self.n == 0 { return other; }
        if other.n == 0 { return self; }
        let n = self.n + other.n;
        let d = [other.mean[0]-self.mean[0],other.mean[1]-self.mean[1]];
        let w = other.n as f64/n as f64;
        let k = self.n as f64*w;
        Self{n,mean:[self.mean[0]+d[0]*w,self.mean[1]+d[1]*w],
            m2:[self.m2[0]+other.m2[0]+k*d[0]*d[0],
                self.m2[1]+other.m2[1]+k*d[0]*d[1],
                self.m2[2]+other.m2[2]+k*d[1]*d[1]]}
    }
    pub fn covariance(self) -> [f64;3] {
        assert!(self.n>0);
        let n=self.n as f64;
        let xx=(self.m2[0]/n).max(0.);
        let yy=(self.m2[2]/n).max(0.);
        let b=(xx*yy).sqrt();
        [xx,(self.m2[1]/n).clamp(-b,b),yy]
    }
}
// Probability density per area in slope space; not a complete BRDF.
pub fn gaussian(h:[f64;2],mean:[f64;2],cov:[f64;3],sigma:f64)->f64 {
    assert!(sigma.is_finite() && sigma>0. && h.iter().chain(mean.iter()).chain(cov.iter()).all(|x|x.is_finite()));
    let (x,y)=(h[0]-mean[0],h[1]-mean[1]);
    let (a,b,c)=(cov[0]+sigma*sigma,cov[1],cov[2]+sigma*sigma);
    let det=a*c-b*b;
    assert!(det>0. && a>0. && c>0.);
    (-0.5*((c*x*x-2.*b*x*y+a*y*y)/det).max(0.)).exp()/(2.*std::f64::consts::PI*det.sqrt())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn near(a:f64,b:f64){assert!((a-b).abs()<1e-10,"{a} != {b}");}
    #[test] fn stable_merge() { let mut a=Moments::default(); let mut b=a;let mut all=a;
        for i in 0..100 {let p=[i as f64*0.015-0.75,(i as f64*0.3).cos()];all.add(p);if i<37{a.add(p)}else{b.add(p)}} let m=a.merge(b);for i in 0..2{near(m.mean[i],all.mean[i])}for i in 0..3{near(m.covariance()[i],all.covariance()[i])}}
    #[test] fn known_moments(){let mut m=Moments::default();for p in [[1.,2.],[-1.,-2.],[1.,2.],[-1.,-2.]]{m.add(p)}let c=m.covariance();near(c[0],1.);near(c[1],2.);near(c[2],4.);}
    #[test] fn flat_matches_baseline(){let mut m=Moments::default();for _ in 0..50{m.add([0.1,-0.05])}near(gaussian([0.2,0.3],m.mean,m.covariance(),0.2),gaussian([0.2,0.3],[0.1,-0.05],[0.;3],0.2));}
    #[test] fn normalized_density(){let mut sum=0.;let step=0.01;for i in -500..500{for j in -500..500{sum+=gaussian([i as f64*step,j as f64*step],[0.12,-0.17],[0.19,0.08,0.13],0.2)*step*step}} assert!((sum-1.).abs()<1e-9)}
    #[test] fn anisotropy_preserves_orientation(){let a=gaussian([0.3,0.],[0.;2],[0.09,0.,0.0064],0.08);let b=gaussian([0.,0.3],[0.;2],[0.09,0.,0.0064],0.08);assert!(a>8.*b);near(a,gaussian([0.,0.3],[0.;2],[0.0064,0.,0.09],0.08));}
}

/// A deterministic, conservative two-lobe candidate; only selected if the
/// regularized training log likelihood improves by the BIC complexity penalty.
/// Hard partitions are intentionally simpler than a full EM fit.
pub fn fit_split(points:&[[f64;2]],whole:Moments)->Option<(Moments,Moments)> {
    if points.len()<64 {return None;}
    let [xx,xy,yy]=whole.covariance();
    let theta=0.5*(2.*xy).atan2(xx-yy);
    let axis=[theta.cos(),theta.sin()];
    let mut left=Moments::default(); let mut right=left;
    for &p in points{
        if (p[0]-whole.mean[0])*axis[0]+(p[1]-whole.mean[1])*axis[1]<0.{left.add(p)}else{right.add(p)}
    }
    if left.n<16||right.n<16{return None;}
    let w=left.n as f64/whole.n as f64;
    let (a,b,c)=(left.covariance(),right.covariance(),whole.covariance());
    let mut gain=0.;
    for &p in points{
        let one=gaussian(p,whole.mean,c,0.005);
        let two=w*gaussian(p,left.mean,a,0.005)+(1.-w)*gaussian(p,right.mean,b,0.005);
        gain+=two.max(1e-300).ln()-one.max(1e-300).ln();
    }
    if 2.*gain>6.*(points.len() as f64).ln(){Some((left,right))}else{None}
}
/// A precomputed Gaussian for repeated optical queries, with no covariance
/// calculation, heap allocation, or matrix inversion in the evaluation loop.
#[derive(Clone, Copy, Debug)]
pub struct Lobe { mean:[f64;2], precision:[f64;3], norm:f64 }
impl Lobe {
    pub fn new(mean:[f64;2],cov:[f64;3],sigma:f64)->Self{
        assert!(sigma.is_finite() && sigma>0. && mean.iter().chain(cov.iter()).all(|v|v.is_finite()));
        let a=cov[0]+sigma*sigma;let b=cov[1];let c=cov[2]+sigma*sigma;
        let det=a*c-b*b;assert!(det>0. && a>0. && c>0.);
        Self{mean,precision:[c/det,-b/det,a/det],norm:1./(2.*std::f64::consts::PI*det.sqrt())}
    }
    #[inline] pub fn eval(self,h:[f64;2])->f64{let x=h[0]-self.mean[0];let y=h[1]-self.mean[1];let [a,b,c]=self.precision;
       self.norm*(-0.5*(a*x*x+2.*b*x*y+c*y*y).max(0.)).exp()}
}
#[derive(Clone, Copy)]
pub struct Filter {a:Lobe,b:Option<Lobe>,weight:f64}
impl Filter {
    pub fn new(whole:Moments,split:Option<(Moments,Moments)>,sigma:f64)->Self{
      if let Some((a,b))=split{Self{a:Lobe::new(a.mean,a.covariance(),sigma),b:Some(Lobe::new(b.mean,b.covariance(),sigma)),weight:a.n as f64/whole.n as f64}}
      else{Self{a:Lobe::new(whole.mean,whole.covariance(),sigma),b:None,weight:1.}}
    }
    #[inline] pub fn eval(self,h:[f64;2])->f64{
      if let Some(b)=self.b {self.weight*self.a.eval(h)+(1.-self.weight)*b.eval(h)} else{self.a.eval(h)}
    }
}

#[cfg(test)]
mod split_tests{
 use super::*;
 #[test] fn distinct_clusters_select_two(){let mut v=Vec::new();let mut m=Moments::default();for i in 0..128{let p=[if i%2==0{0.2}else{-0.2}+(0.01*(i as f64).cos()),0.015*(i as f64*0.5).sin()];v.push(p);m.add(p)}assert!(fit_split(&v,m).is_some())}
 #[test] fn precomputed_lobe_matches_reference(){let l=Lobe::new([0.1,-0.2],[0.12,0.05,0.08],0.06);for i in 0..200{let q=[(i as f64*0.1).sin(),(i as f64*0.2).cos()];assert!((l.eval(q)-gaussian(q,[0.1,-0.2],[0.12,0.05,0.08],0.06)).abs()<1e-12)}}
 #[test] fn tiny_sample_stays_single(){let v=[[0.,0.],[0.3,0.2]];let mut m=Moments::default();for p in v{m.add(p)}assert!(fit_split(&v,m).is_none())}
}
