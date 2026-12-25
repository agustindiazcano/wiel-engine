//! Finite homogeneous Kubelka–Munk slab. Coefficients in inverse mm,
//! thickness in mm, diffuse flux fractions. No surface Fresnel or lateral
//! transport; independent monochromatic/broadband-channel solution.
#[derive(Clone, Copy, Debug)]
pub struct Flux { pub r: f64, pub t: f64, pub a: f64 }

pub fn slab(k: f64, s: f64, d: f64) -> Option<Flux> {
    if ![k,s,d].iter().all(|v| v.is_finite() && *v >= 0.)
        || k>1e6 || s>1e6 || d>1e4 {return None}
    if d==0. {return Some(Flux{r:0., t:1., a:0.})}
    let g=k.sqrt()*(k+2.*s).sqrt();
    let (r,t)=if g==0. {
        let sd=s*d;
        (sd/(1.+sd),1./(1.+sd))
    } else {
        let u=g*d;
        // Multiply hyperbolic form by exp(-u) to avoid overflow; expm1
        // avoids cancellation for optically thin slabs.
        let q= -(-2.*u).exp_m1()/(2.*g);
        let denom=(1.+(-2.*u).exp())*0.5+(k+s)*q;
        (s*q/denom,(-u).exp()/denom)
    };
    // Preserve energy within rounded floating-point arithmetic, no
    // positive absorptance invented for conservative scattering.
    Some(Flux{r,t,a:(1.-r-t).max(0.)})
}

#[cfg(test)]
mod tests {
    use super::*;
    // Independent transfer via first-order infinitesimal layer and adding
    // 2^n identical layers with all diffuse inter-layer reflections.
    fn doubling(k:f64,s:f64,d:f64,n:u32)->(f64,f64) {
        let h=d/2_f64.powi(n as i32);
        let (mut r,mut t)=(s*h,1.-(k+s)*h);
        for _ in 0..n {
            let den=1.-r*r;
            (r,t)=(r+t*t*r/den,t*t/den);
        }
        (r,t)
    }
    #[test]fn independent_doubling_witness() {
        for k in [0.,0.002,0.08,0.35,2.] {
            for s in [0.,0.1,0.55,2.,5.] {
                for d in [0.,0.1,0.7,1.8,4.,12.] {
                    let f=slab(k,s,d).unwrap();
                    let(r,t)=doubling(k,s,d,22);
                    assert!((f.r-r).abs()<3e-6,"{k} {s} {d}");
                    assert!((f.t-t).abs()<3e-6,"{k} {s} {d}");
                    assert!((f.r+f.t+f.a-1.).abs()<2e-15);
                }
            }
        }
    }
    #[test]fn limits_and_monotone() {
        for d in [0.,1e-9,0.1,1.,8.,400.] {
            let f=slab(0.3,0.,d).unwrap();
            assert!(f.r.abs()<1e-14);
            assert!((f.t-(-0.3*d).exp()).abs()<3e-15);
            let f=slab(0.,0.7,d).unwrap();
            assert!(f.a<3e-16);
            assert!((f.t-1./(1.+0.7*d)).abs()<1e-15);
        }
        for k in [0.,1e-12,0.03,0.2,10.] {
            for s in [0.,1e-12,0.2,2.,100.] {
                let mut prev=slab(k,s,0.).unwrap();
                for i in 1..=100 {
                    let f=slab(k,s,i as f64*0.3).unwrap();
                    assert!(f.t<=prev.t+2e-15 && f.r>=prev.r-2e-15);
                    assert!([f.r,f.t,f.a].iter().all(|x| (0. ..=1.).contains(x)));
                    prev=f;
                }
            }
        }
        assert!(slab(f64::NAN,0.,1.).is_none());
        assert!(slab(1.,-1.,1.).is_none());
        assert!(slab(1.,1.,-1.).is_none());
        assert!(slab(1.,1.,f64::INFINITY).is_none());
    }
}
