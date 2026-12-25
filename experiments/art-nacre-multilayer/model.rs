//! Standalone decorative art study: coherent, isotropic, lossless dielectric
//! multilayers. Not aragonite birefringence, rough-film scattering, or a measured pearl.
use std::f64::consts::PI;
#[derive(Clone,Copy,Debug)]pub struct Layer { pub n:f64,pub d_nm:f64 }
#[derive(Clone,Copy,Debug)]pub struct Power { pub r:f64,pub t:f64 }
/// Characteristic matrix [[a, i b],[i c,d]], for real lossless layers.
/// Fixed external n=1; optical admittances n cos(theta) and n / cos(theta).
pub fn power(layers:&[Layer],substrate:f64,cos0:f64,wavelength:f64,p:bool)->Option<Power>{
 if layers.len()>64||!substrate.is_finite()||!(1.0..=3.0).contains(&substrate)||!(0.0..=1.0).contains(&cos0)||!(380.0..=780.0).contains(&wavelength)||layers.iter().any(|l|!(1.0..=3.0).contains(&l.n)||!(0.0..=2000.0).contains(&l.d_nm)){return None}
 // Approach the grazing limit without loss of precision for n=1 layers.
 // A matched medium (including a zero-thickness stack) then remains transparent.
 let cos0=cos0.max(1e-7);let ct=|n:f64|(((n-1.)*(n+1.)+cos0*cos0)/(n*n)).sqrt();let adm=|n:f64,c:f64|if p{n/c}else{n*c};let q0=adm(1.,cos0);let qs=adm(substrate,ct(substrate));
 let (mut a,mut b,mut c,mut d)=(1.,0.,0.,1.);
 for l in layers{
  let ct=ct(l.n);let q=adm(l.n,ct);let (s,k)=(2.*PI*l.n*l.d_nm*ct/wavelength).sin_cos();
  (a,b,c,d)=(a*k-b*q*s,a*s/q+b*k,c*k+d*q*s,d*k-c*s/q);
 }
 let den=(q0*a+qs*d).powi(2)+(q0*qs*b+c).powi(2);let r=((q0*a-qs*d).powi(2)+(q0*qs*b-c).powi(2))/den;let t=4.*q0*qs/den;
 (r.is_finite()&&t.is_finite()).then_some(Power{r,t})
}
fn gauss(w:f64,p:f64,a:f64,b:f64)->f64{let t=(w-p)*if w<p{a}else{b};(-0.5*t*t).exp()}
/// Wyman et al. (2013) analytic CIE 1931 approximation, as in the prior standalone art optics study.
fn cmf(w:f64)->[f64;3]{[(0.362*gauss(w,442.,0.0624,0.0374)+1.056*gauss(w,599.8,0.0264,0.0323)-0.065*gauss(w,501.1,0.0490,0.0382)).max(0.),0.821*gauss(w,568.8,0.0213,0.0247)+0.286*gauss(w,530.9,0.0613,0.0322),1.217*gauss(w,437.,0.0845,0.0278)+0.681*gauss(w,459.,0.0385,0.0725)]}
fn mul(m:[[f64;3];3],v:[f64;3])->[f64;3]{m.map(|a|a[0]*v[0]+a[1]*v[1]+a[2]*v[2])}
fn rgb(xyz:[f64;3],white:[f64;3])->[f64;3]{
 let m=[[0.8951,0.2664,-0.1614],[-0.7502,1.7135,0.0367],[0.0389,-0.0685,1.0296]];let inv=[[0.9869929,-0.1470543,0.1599627],[0.4323053,0.5183603,0.0492912],[-0.0085287,0.0400428,0.9684867]];
 let a=mul(m,white);let b=mul(m,[0.95047,1.,1.08883]);let p=mul(m,xyz);let v=mul(inv,std::array::from_fn(|i|p[i]*b[i]/a[i]));mul([[3.2404542,-1.5371385,-0.4985314],[-0.9692660,1.8760108,0.0415560],[0.0556434,-0.2040259,1.0572252]],v)
}
/// Deterministic centered thickness disorder; uniform ±span around a nominal tablet,
/// not a measured Gaussian distribution. Incoherent averaging across domains.
pub fn stack(tablet:f64,pairs:usize,domain:usize,spread:f64)->Vec<Layer>{
 (0..pairs).flat_map(|i|{let f=(((i*37+domain*53+11)%101)as f64/50.-1.)*spread;[Layer{n:1.685,d_nm:tablet*(1.+f)},Layer{n:1.30,d_nm:25.}]}).collect()
}
pub fn spectral_rgb(tablet:f64,cos0:f64,pairs:usize,domains:usize,spread:f64,bands:usize)->Option<[f64;3]>{
 if !(275.0..=600.0).contains(&tablet)||!(1..=24).contains(&pairs)||!(1..=12).contains(&domains)||!(0.0..=0.2).contains(&spread)||!(21..=401).contains(&bands)||!(0.0..=1.0).contains(&cos0){return None}
 let layers=(0..domains).map(|d|stack(tablet,pairs,d,spread)).collect::<Vec<_>>();let mut xyz=[0.;3];let mut white=[0.;3];
 for i in 0..bands{let w=380.+400.*i as f64/(bands-1)as f64;let e=(550./w).powi(5)/(1.438776877e7/(w*6500.)).exp_m1();let weight=if i==0||i==bands-1{0.5}else{1.};let c=cmf(w);let mut r=0.;
  for l in &layers{r+=0.5*(power(l,1.60,cos0,w,false)?.r+power(l,1.60,cos0,w,true)?.r)}r/=domains as f64;
  for j in 0..3{white[j]+=c[j]*e*weight;xyz[j]+=c[j]*e*weight*r;}
 }
 let y=white[1];Some(rgb(xyz.map(|x|x/y),white.map(|x|x/y)))
}
pub fn lut(w:usize,h:usize,pairs:usize,domains:usize,spread:f64,bands:usize)->Vec<[f64;3]>{
 assert!(w>=2&&h>=2);(0..h).flat_map(|y|(0..w).map(move|x|spectral_rgb(300.+150.*y as f64/(h-1)as f64,x as f64/(w-1)as f64,pairs,domains,spread,bands).unwrap())).collect()
}
pub fn sample(data:&[[f64;3]],w:usize,h:usize,u:f64,v:f64)->[f64;3]{
 let x=u.clamp(0.,1.)*(w-1)as f64;let y=v.clamp(0.,1.)*(h-1)as f64;let a=x.floor()as usize;let b=y.floor()as usize;let c=(a+1).min(w-1);let d=(b+1).min(h-1);let fx=x-a as f64;let fy=y-b as f64;
 std::array::from_fn(|k|(1.-fy)*((1.-fx)*data[b*w+a][k]+fx*data[b*w+c][k])+fy*((1.-fx)*data[d*w+a][k]+fx*data[d*w+c][k]))
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn energy_conservation(){for i in 1..100{let co=i as f64/100.;for w in [380.,410.,480.,550.,630.,780.]{for p in [false,true]{let z=power(&stack(350.,12,3,0.07),1.60,co,w,p).unwrap();assert!(z.r>=0.&&z.r<=1.+1e-12&&z.t>=0.);assert!((z.r+z.t-1.).abs()<2e-12);}}}}
 #[test]fn normal_fresnel_and_grazing(){let r=((1.-1.6_f64)/(1.+1.6)).powi(2);for p in [false,true]{assert!((power(&[],1.6,1.,550.,p).unwrap().r-r).abs()<1e-14);assert!(power(&[],1.6,0.,550.,p).unwrap().r>1.-1e-6);assert!(power(&[Layer{n:1.,d_nm:300.}],1.,0.,550.,p).unwrap().r<1e-12);}}
 #[test]fn quarter_wave_stack(){let a=1.7_f64;let b=1.3_f64;let l=550.;let n=8;let layers=(0..n).flat_map(|_|[Layer{n:a,d_nm:l/(4.*a)},Layer{n:b,d_nm:l/(4.*b)}]).collect::<Vec<_>>();let q=1.6*(a/b).powi(2*n);let expected=((1.-q)/(1.+q)).powi(2);assert!((power(&layers,1.6,1.,l,false).unwrap().r-expected).abs()<1e-13);}
 #[test]fn identical_layers_equivalence(){let a=[Layer{n:1.5,d_nm:100.},Layer{n:1.5,d_nm:220.}];let b=[Layer{n:1.5,d_nm:320.}];for p in [false,true]{assert!((power(&a,1.3,0.8,550.,p).unwrap().r-power(&b,1.3,0.8,550.,p).unwrap().r).abs()<1e-13)}}
 #[test]fn zero_and_invalid(){let x=[Layer{n:1.5,d_nm:0.}];assert!((power(&x,1.6,0.5,510.,true).unwrap().r-power(&[],1.6,0.5,510.,true).unwrap().r).abs()<1e-13);assert!(power(&x,1.6,f64::NAN,510.,false).is_none());assert!(spectral_rgb(500.,1.,25,1,0.1,81).is_none());}
 #[test]fn spectral_convergence(){for cos in [0.25,0.5,0.9]{for d in [320.,360.,410.]{let a=spectral_rgb(d,cos,12,4,0.065,81).unwrap();let b=spectral_rgb(d,cos,12,4,0.065,161).unwrap();assert!(a.iter().zip(b).all(|(x,y)|(x-y).abs()<0.009),"{a:?} {b:?}");}}}
 #[test]fn independent_recursive_fresnel(){
  // Recursive complex amplitude adding, independent of the characteristic matrix products.
  for j in 1..100{let co=j as f64/100.;let w=380.+400.*((j*43)%101)as f64/100.;let l=stack(300.+(j%70)as f64,12,j%4,0.065);let mut n=vec![1.];n.extend(l.iter().map(|x|x.n));n.push(1.6);let ct=|i:usize|(1.-(1.-co*co)/(n[i]*n[i])).sqrt();
   for p in [false,true]{let q=|i:usize|if p{n[i]/ct(i)}else{n[i]*ct(i)};let fresnel=|i:usize|(q(i)-q(i+1))/(q(i)+q(i+1));let mut a=fresnel(l.len());let mut b=0.;
    for i in (0..l.len()).rev(){let phase=4.*PI*n[i+1]*l[i].d_nm*ct(i+1)/w;let (sp,cp)=phase.sin_cos();let u=a*cp-b*sp;let v=a*sp+b*cp;let r=fresnel(i);let dr=1.+r*u;let di=r*v;let den=dr*dr+di*di;a=((r+u)*dr+v*di)/den;b=(v*dr-(r+u)*di)/den;}
    let expected=a*a+b*b;let actual=power(&l,1.6,co,w,p).unwrap().r;assert!((expected-actual).abs()<2e-12,"{expected} {actual}");
   }
  }
 }
 #[test]fn interpolation_affine(){let a=[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[1.,1.,0.]];assert_eq!(sample(&a,2,2,0.25,0.75),[0.25,0.75,0.]);}
}
