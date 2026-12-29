//! Opt-in analytical two-yarn weave witness for decorative textile art.
//! Orthographic upper envelope of vertically translated elliptical sections;
//! not full fibre scattering or a mechanics solver.
use std::f64::consts::PI;

#[derive(Clone,Copy,Debug)]
pub struct Weave { pub width:f64, pub thickness:f64, pub crimp:f64 }
impl Default for Weave {fn default()->Self{ Self{width:0.36,thickness:0.11,crimp:0.27} }}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Yarn {pub axis:u8,pub height:f64,pub normal:[f64;3]}
impl Weave {
    /// All lengths in units of adjacent yarn pitch. Conservative separation
    /// of the two vertically translated sections throughout overlap.
    pub fn clearance(self)->Option<f64> {
        if ![self.width,self.thickness,self.crimp].iter().all(|x|x.is_finite()&&*x>0.) ||
            self.width>=0.5 || self.crimp>1. {return None}
        let c=2.*(self.crimp*(PI*self.width).cos()-self.thickness);
        (c>=0.).then_some(c)
    }
    pub fn coverage(self)->Option<f64>{self.clearance()?;Some(1.-(1.-2.*self.width).powi(2))}
    pub fn yarns(self,x:f64,y:f64)->Option<[Option<Yarn>;2]> {
        self.clearance()?;
        if !x.is_finite()|| !y.is_finite(){return None}
        let x=x.rem_euclid(2.);let y=y.rem_euclid(2.);
        let side=|a:f64,b:f64,axis:u8| {
            let i=(b+0.5).floor(); let v=(b-i)/self.width;
            if v.abs()>=1. {return None}
            let s=if i.rem_euclid(2.)<1. {1.} else {-1.};
            let sign=if axis==0 {s} else {-s};
            let c=self.crimp*sign*(PI*a).cos();
            let q=(1.-v*v).sqrt();
            let along=-self.crimp*sign*PI*(PI*a).sin();
            let h=c+self.thickness*q;
            // Scaled implicit gradient avoids unbounded derivatives at edges.
            let n=[-along*q,self.thickness*v/self.width,q];
            let n=if axis==0 {n} else {[n[1],n[0],n[2]]};
            let l=n.iter().map(|z|z*z).sum::<f64>().sqrt();
            Some(Yarn{axis,height:h,normal:n.map(|z|z/l)})
        };
        Some([side(x,y,0),side(y,x,1)])
    }
    pub fn top(self,x:f64,y:f64)->Option<Yarn>{
        let [a,b]=self.yarns(x,y)?;
        match(a,b){(Some(p),Some(q))=>Some(if p.height>q.height{p}else{q}),(Some(p),None)|(None,Some(p))=>Some(p),_=>None}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn structure(){
        let w=Weave::default();assert!(w.clearance().unwrap()>0.005);
        for i in -3i32..=3{for j in -3..=3{
            let q=w.top(i as f64,j as f64).unwrap();
            assert_eq!(q.axis, ((i+j).rem_euclid(2)) as u8);
        }}
        for i in 0..200{for j in 0..200{
            let x=(i as f64+0.5)/100.;let y=(j as f64+0.5)/100.;
            let [a,b]=w.yarns(x,y).unwrap();
            if let (Some(a),Some(b))=(a,b){
                // Maximum half thickness is 0.11, so this bound is stronger
                // than required to prevent intersection of the actual sections.
                let ai=(y+0.5).floor();let bi=(x+0.5).floor();
                let center_a=w.crimp*(PI*(x+ai)).cos();
                let center_b=-w.crimp*(PI*(y+bi)).cos();
                assert!((center_a-center_b).abs()>=2.*w.thickness);
                assert!((a.height-b.height).abs()>0.1);
            }
            if let Some(a)=w.top(x,y){let z=w.top(x+2.,y-2.).unwrap();
                assert_eq!(a.axis,z.axis);assert!((a.height-z.height).abs()<1e-12);
                assert!((a.normal.iter().map(|x|x*x).sum::<f64>()-1.).abs()<1e-12);
                assert!(a.normal.into_iter().zip(z.normal).all(|(u,v)|(u-v).abs()<1e-12));
                let e=1e-6;let h=|u,v|w.top(u,v).unwrap().height;
                let dx=(h(x+e,y)-h(x-e,y))/(2.*e);
                let dy=(h(x,y+e)-h(x,y-e))/(2.*e);
                let s=(1.+dx*dx+dy*dy).sqrt();assert!((a.normal[0]+dx/s).abs()<1e-7);
                assert!((a.normal[1]+dy/s).abs()<1e-7);
            }
        }}
    }
    #[test]fn coverage_and_rejection(){
        let w=Weave::default();
        let n=(0..200).flat_map(|i|(0..200).map(move|j|(i,j))).filter(|&(i,j)|w.top((i as f64+0.5)/100.,(j as f64+0.5)/100.).is_some()).count();
        assert!((n as f64/40000.-w.coverage().unwrap()).abs()<1e-12);
        for v in [Weave{crimp:0.1,..w},Weave{width:0.51,..w},Weave{thickness:f64::NAN,..w}] {assert!(v.clearance().is_none());}
        assert!(w.yarns(f64::INFINITY,0.).is_none());
    }
}
