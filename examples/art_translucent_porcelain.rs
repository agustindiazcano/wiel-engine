//! Neutral decorative porcelain relief. Standalone CPU art witness.
//! No link to production rendering, game code, or asset pipeline.
#[path="../src/art_porcelain.rs"] mod art_porcelain;
use art_porcelain::slab;
use std::io::{BufWriter,Write};
use std::time::Instant;
const W:usize=840;
const H:usize=720;
const K:[f64;3]=[0.10,0.23,0.45];
const S:[f64;3]=[0.76,0.92,1.19];
const RADIUS:f64=0.83;
const TILT:f64=0.41;
const TWO_PI:f64=std::f64::consts::TAU;
fn smooth(a:f64,b:f64,x:f64)->f64 {
    let q=((x-a)/(b-a)).clamp(0.,1.);
    q*q*(3.-2.*q)
}
fn norm(v:[f64;3])->[f64;3] {
    let l=(v.iter().map(|x|x*x).sum::<f64>()).sqrt();
    v.map(|n|n/l)
}
fn dot(x:[f64;3],y:[f64;3])->f64 {
    x.into_iter().zip(y).map(|(a,b)|a*b).sum()
}
fn gaussian(x:f64,w:f64)->f64 {(-0.5*(x/w).powi(2)).exp()}
/// Thickness (mm); an original annular botanical carving, tapered veins
/// in alternating curved leaves; thicker collar and central rosette.
fn thickness(x:f64,y:f64)->f64 {
    let r=x.hypot(y)/RADIUS;
    let a=y.atan2(x);
    let sector=6.;
    let phase=(a*sector/TWO_PI+0.57*r).rem_euclid(1.)-0.5;
    let wing=phase.abs();
    let rad=(r-0.22)/0.65;
    let envelope=smooth(0.,0.13,rad)*(1.-smooth(0.8,1.,rad));
    let leaf_width=0.32*(std::f64::consts::PI*rad.clamp(0.,1.)).sin().powf(0.72)+0.025;
    let blade=(1.-smooth(leaf_width*0.72,leaf_width,wing))*envelope;
    // Fine engraved secondary veins follow the curved midrib and taper at edges.
    let rib=gaussian(phase,0.022)*envelope;
    let branch=gaussian((r*19.-wing*6.1).rem_euclid(1.)-0.5,0.085)*blade*(1.-rib*0.7);
    let edge=gaussian(wing-leaf_width*0.84,0.024)*envelope;
    // Modest central floral rosette and engraved collar.
    let bud=gaussian(r-0.15-0.039*(6.*a).cos(),0.036);
    let ring=gaussian(r-0.91,0.014)+0.62*gaussian(r-0.953,0.008);
    let rim=smooth(0.91,0.98,r);
    let pore=0.033*(67.*x+29.*y).sin()*(83.*y-15.*x).sin()
        +0.018*(181.*x-103.*y).sin()*(153.*y+119.*x).cos();
    (2.9-1.36*blade-0.46*rib-0.33*branch+0.23*edge-0.88*bud
        -0.23*ring+0.9*rim+pore).clamp(0.72,3.86)
}
/// Actual front relief height in normalized world units; geometry identical
/// in candidate and constant-optical-thickness negative control.
fn height(x:f64,y:f64)->f64 {
    let r=x.hypot(y)/RADIUS;
    0.12*(1.-r*r)+0.009*(thickness(x,y)-2.6)
}
fn surface(x:f64,screen_y:f64)->Option<(f64,[f64;3],f64,f64)> {
    // Orthographic tilt about x; Newton-like contraction to invert screen y.
    let (sn,cs)=TILT.sin_cos();
    let mut y=screen_y/cs;
    for _ in 0..7 { y=(screen_y-sn*height(x,y))/cs; }
    let r=x.hypot(y)/RADIUS;
    if r>1. {return None}
    let h=0.00025;
    let dx=(height(x+h,y)-height(x-h,y))/(2.*h);
    let dy=(height(x,y+h)-height(x,y-h))/(2.*h);
    Some((thickness(x,y),norm([-dx,-dy,1.]),r,y))
}
fn srgb(x:f64)->u8 {
    let y=x.max(0.)/(1.+x.max(0.)); // explicit common Reinhard display map
    let v=if y<=0.0031308 {12.92*y} else {1.055*y.powf(1./2.4)-0.055};
    (v*255.).round().clamp(0.,255.) as u8
}
fn shade(x:f64,y:f64,a:Option<(f64,[f64;3],f64,f64)>, enabled:bool)->[f64;3] {
    let bg=0.003+0.014*(-1.6*(x*x+y*y)).exp();
    let shadow=1.-0.46*(-9.*(x*x+(y+0.67).powi(2))).exp();
    let Some((d,n,r,local_y))=a else {return [bg*0.63*shadow,bg*0.86*shadow,bg*1.4*shadow]};
    let optical_d=if enabled {d} else {2.55};
    // Two broad diffuse incident fields. Illumination held identical.
    // Varying source intensity across screen is a deliberately smooth studio
    // backlight, not extra detail driven by the carving.
    let front_dir=norm([-0.55,0.52,0.80]);
    let view=[0.,-TILT.sin(),TILT.cos()];
    let nl=dot(n,front_dir).max(0.);
    let half=norm([front_dir[0]+view[0],front_dir[1]+view[1],front_dir[2]+view[2]]);
    let back=3.1*(0.65+0.35*(-2.4*(x*x+local_y*local_y)).exp())*
        (0.89+0.11*(x*1.4).cos());
    let collar=1.-0.79*smooth(0.969,1.,r);
    let front=0.045+0.09*nl;
    // Small same-scene display glaze accent, separate from slab accounting.
    // Not counted as KM flux; no measured Fresnel or BSSRDF claim.
    let glaze=0.059*dot(n,half).max(0.).powf(65.);
    let source=[1.,0.82,0.56];
    let fill=[0.57,0.78,1.];
    let mut rgb=[0.;3];
    for j in 0..3 {
        let f=slab(K[j],S[j],optical_d).unwrap();
        rgb[j]=(back*source[j]*f.t+front*fill[j]*f.r)*collar+glaze*fill[j];
    }
    rgb
}
fn write_ppm(path:&str,rgb:&[u8]) {
    let mut out=BufWriter::new(std::fs::File::create(path).unwrap());
    write!(out,"P6\n{W} {H}\n255\n").unwrap();out.write_all(rgb).unwrap();
}
fn main() {
    let prefix=std::env::args().nth(1).expect("output prefix");
    let start=Instant::now();
    let mut base=vec![0u8;W*H*3];
    let mut candidate=base.clone();
    let mut same=[0usize;2];
    let mut total_abs=0u64;
    let mut thickness_extrema=[f64::INFINITY,0.0_f64];
    for j in 0..H { for i in 0..W {
        let(mut prior,mut changed)=([0.;3],[0.;3]);
        let mut inside=false;
        for (dx,dy) in [(0.25,0.25),(0.75,0.25),(0.25,0.75),(0.75,0.75)] {
            let x=(2.*(i as f64+dx)/W as f64-1.)*1.04;
            let y=(1.-2.*(j as f64+dy)/H as f64)*1.04*H as f64/W as f64+0.045;
            let a=surface(x,y);
            if let Some((d,_,_,_))=a {
                inside=true;
                thickness_extrema=[thickness_extrema[0].min(d),thickness_extrema[1].max(d)];
            }
            let b=shade(x,y,a,false);
            let c=shade(x,y,a,true);
            for k in 0..3 {prior[k]+=b[k]*0.25;changed[k]+=c[k]*0.25;}
        }
        for k in 0..3 {
            let ix=3*(i+W*j)+k;
            base[ix]=srgb(prior[k]);candidate[ix]=srgb(changed[k]);
            if inside {total_abs+=base[ix].abs_diff(candidate[ix]) as u64;}
            else {assert_eq!(base[ix],candidate[ix]);}
        }
        same[usize::from(inside)]+=1;
    }}
    write_ppm(&format!("{prefix}-constant.ppm"),&base);
    write_ppm(&format!("{prefix}-finite.ppm"),&candidate);
    let mut csv=String::from("channel,K_mm_inv,S_mm_inv,d_mm,R,T,A\n");
    let mut energy_max=0.0_f64;
    for j in 0..3 { for i in 0..=400 {
        let d=i as f64*0.01;
        let f=slab(K[j],S[j],d).unwrap();
        energy_max=energy_max.max((f.r+f.t+f.a-1.).abs());
        csv+=&format!("{j},{},{},{d},{},{},{}\n",K[j],S[j],f.r,f.t,f.a);
    }}
    std::fs::write(format!("{prefix}-flux.csv"),csv).unwrap();
    println!("scene_pixels={} unchanged_background_pixels={} changed_region_mean_abs_display_code={:.4} thickness_mm={:.4}..{:.4} flux_energy_error={:.3e} wall_s={:.3}",same[1],same[0],total_abs as f64/(same[1]*3)as f64,thickness_extrema[0],thickness_extrema[1],energy_max,start.elapsed().as_secs_f64());
}
