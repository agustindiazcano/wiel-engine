//! Opt-in neutral art optics for standalone material studies. Not used by
//! the production renderer. Parameters are slopes, not perceptual roughness.
pub const ANISOTROPIC_WGSL:&str=include_str!("art_materials/anisotropic.wgsl");

/// Unpolarized dielectric Fresnel: finite cosine, IOR greater than 1.
pub fn fresnel(cosine:f64, ior:f64)->f64 {
    let c=cosine.clamp(0.,1.);
    let ct=(1.-(1.-c*c)/(ior*ior)).max(0.).sqrt();
    let rs=(c-ior*ct)/(c+ior*ct);
    let rp=(ior*c-ct)/(ior*c+ct);
    0.5*(rs*rs+rp*rp)
}
/// Evaluation for unit vectors in a tangent frame (+Z normal). Bounded
/// parameters; returns None for invalid optical parameters or directions.
pub fn anisotropic_ggx(v:[f64;3],l:[f64;3],alpha:[f64;2],ior:f64,rho:[f64;3])->Option<[f64;3]> {
    let dot=|a:[f64;3],b:[f64;3]|a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
    if !v.iter().chain(&l).all(|x|x.is_finite()) ||
       (dot(v,v)-1.).abs()>1e-7 || (dot(l,l)-1.).abs()>1e-7 ||
       !alpha.iter().all(|a|(0.05..=1.).contains(a)) ||
       !(1.01..=2.5).contains(&ior) || !rho.iter().all(|x|(0.0..=1.).contains(x)) {return None;}
    if v[2]<=0. || l[2]<=0. {return Some([0.;3]);}
    let h=[v[0]+l[0],v[1]+l[1],v[2]+l[2]];
    let h=h.map(|x|x/dot(h,h).sqrt());
    let d=(h[0]/alpha[0]).powi(2)+(h[1]/alpha[1]).powi(2)+h[2]*h[2];
    let pi=std::f64::consts::PI;
    let d=1./(pi*alpha[0]*alpha[1]*d*d);
    let lambda=|v:[f64;3]|0.5*((1.+((v[0]*alpha[0]).powi(2)+(v[1]*alpha[1]).powi(2))/(v[2]*v[2]).max(1e-12)).sqrt()-1.);
    let g=1./(1.+lambda(v)+lambda(l));
    let spec=fresnel(dot(v,h),ior)*d*g/(4.*v[2]*l[2]);
    let tr=(1.-fresnel(v[2],ior))*(1.-fresnel(l[2],ior))/pi;
    Some(rho.map(|x|spec+x*tr))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;
    #[test] fn physical_limits() {
        assert!((fresnel(1.,1.5)-0.04).abs()<1e-12);
        assert!((fresnel(0.,1.5)-1.).abs()<1e-12);
        let v=[0.,0.,1.];let a=[0.12,0.42];let rho=[0.3,0.5,0.8];
        assert_eq!(anisotropic_ggx(v,[0.,0.,-1.],a,1.5,rho),Some([0.;3]));
        assert!(anisotropic_ggx(v,v,[f64::NAN,0.3],1.5,rho).is_none());
        for i in 1..100 {
            let z=i as f64/100.;let x=(1.-z*z).sqrt();
            let l=[x,0.,z];let p=anisotropic_ggx(v,l,a,1.5,rho).unwrap();
            let q=anisotropic_ggx(l,v,a,1.5,rho).unwrap();
            assert!(p.iter().zip(q).all(|(p,q)|(p-q).abs()<1e-10));
            let rotated=anisotropic_ggx(v,[0.,x,z],[a[1],a[0]],1.5,rho).unwrap();
            assert!(p.iter().zip(rotated).all(|(p,q)|(p-q).abs()<1e-10));
        }
    }
    #[test] fn sampled_hemisphere_is_bounded() {
        let m=192;let n=384;
        for a in [[0.12,0.42],[0.3,0.3],[0.5,0.08],[0.08,0.54]]{
            for z in [0.2f64,0.5,0.9,1.] {
                let v=[(1.-z*z).sqrt(),0.,z];let mut integral=0.;
                for i in 0..m {
                    let mu=(i as f64+0.5)/m as f64;let r=(1.-mu*mu).sqrt();
                    for j in 0..n {
                        let p=(j as f64+0.5)*TAU/n as f64;
                        let l=[r*p.cos(),r*p.sin(),mu];
                        integral+=anisotropic_ggx(v,l,a,1.5,[0.8;3]).unwrap()[0]*mu*TAU/(m*n) as f64;
                    }
                }
                assert!(integral.is_finite()&&integral>0.&&integral<1.005,"{a:?} {z} {integral}");
            }
        }
    }
}
