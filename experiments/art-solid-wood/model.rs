//! Standalone neutral solid-wood art material. Millimetres; procedural
//! approximation of ring-porous anatomy, not a species-identification model.
use std::f64::consts::TAU;
#[derive(Clone,Copy,Debug)]
pub struct Surface {pub rgb:[f64;3],pub roughness:f64,pub relief_mm:f64,pub pore:f64,pub ray:f64,pub growth:f64}
pub fn hash(mut x:u64)->u64{x^=x>>30;x=x.wrapping_mul(0xbf58476d1ce4e5b9);x^=x>>27;x=x.wrapping_mul(0x94d049bb133111eb);x^(x>>31)}
fn rand(seed:u64, a:i64,b:i64,c:i64)->f64{
    let k=seed^((a as u64).wrapping_mul(0x9e3779b97f4a7c15))^((b as u64).wrapping_mul(0xc2b2ae3d27d4eb4f))^((c as u64).wrapping_mul(0x85ebca77c2b2ae63));
    ((hash(k)>>11) as f64)/9007199254740992.
}
fn smooth(a:f64,b:f64,x:f64)->f64{let t=((x-a)/(b-a)).clamp(0.,1.);t*t*(3.-2.*t)}
fn lerp(a:f64,b:f64,t:f64)->f64{a+(b-a)*t}
fn noise(p:[f64;3],seed:u64)->f64{
    let cells=p.map(|x|x.floor() as i64);let a=p.map(|x|{let t=x-x.floor();t*t*(3.-2.*t)});
    let mut sum=0.;
    for z in 0..2{for y in 0..2{for x in 0..2{
        let wx=if x==0{1.-a[0]}else{a[0]};let wy=if y==0{1.-a[1]}else{a[1]};let wz=if z==0{1.-a[2]}else{a[2]};
        sum+=wx*wy*wz*rand(seed,cells[0]+x,cells[1]+y,cells[2]+z);
    }}}
    sum
}
/// One global growth coordinate: annual surfaces extend through every cut.
pub fn coordinates(p:[f64;3],seed:u64)->(f64,f64,f64){
    assert!(p.iter().all(|v|v.is_finite()&&v.abs()<10000.));
    let phase=TAU*rand(seed,0,0,0);
    let x=p[0]-2.4*(p[2]*0.028+phase).sin();
    let y=(p[1]-1.7*(p[2]*0.023+phase*0.71).cos())*1.08;
    let theta=y.atan2(x);let r=x.hypot(y);
    let warped=r*(1.+0.038*(3.*theta+0.017*p[2]+phase).sin()+0.018*(5.*theta-0.012*p[2]).cos());
    let g=warped/3.6+0.10*(warped*0.63+phase).sin()+0.055*(warped*1.21).sin()+0.08*(noise([x*0.075,y*0.075,p[2]*0.025],seed^88)-0.5);
    (g,theta.rem_euclid(TAU),r)
}
fn pore_row(g:f64,theta:f64,r:f64,ring:i64,row:i64,seed:u64)->f64{
    let early=row<2;
    let phase=match row{0=>0.10,1=>0.22,2=>0.48,_=>0.76};
    let rr=(ring as f64+phase)*3.6;
    let period=if early {0.48}else{0.23};
    let count=(TAU*rr.max(2.)/period).round().max(8.) as i64;
    let k=(theta/TAU*count as f64).floor() as i64;
    let mut opacity: f64=0.;
    for j in k-1..=k+1{
        let cell=j.rem_euclid(count);
        // No pore crosses its annual ring boundary. The radial/tangential
        // coordinates persist along the grain, unlike painted independent faces.
        let occupancy=if early{0.65+0.22*(theta*9.+ring as f64*0.73).sin()}else{0.72};
        if rand(seed,ring,cell,row*17+8)>occupancy{continue;}
        let center=ring as f64+(phase+(rand(seed,ring,cell,row*17+1)-0.5)*0.090).clamp(0.083,0.90);
        let angle=TAU*(j as f64+0.5+(rand(seed,ring,cell,row*17+2)-0.5)*0.68)/count as f64;
        let delta=(theta-angle+std::f64::consts::PI).rem_euclid(TAU)-std::f64::consts::PI;
        let radius=if early {lerp(0.075,0.15,rand(seed,ring,cell,row*17+3))}else{lerp(0.025,0.045,rand(seed,ring,cell,row*17+3))};
        let radial=(g-center)*3.6/(radius*lerp(0.62,1.06,rand(seed,ring,cell,row*17+4)));let tangential=delta*r.max(2.)/radius;
        let d=radial.hypot(tangential);
        let wall=1.-smooth(0.44,1.02,d);
        let filled=lerp(0.56,1.0,rand(seed,ring,cell,row*17+5));
        opacity=opacity.max(wall*filled);
    }
    opacity
}
pub fn sample(p:[f64;3],seed:u64,anatomy:bool)->Surface{
    let (g,theta,r)=coordinates(p,seed);
    let ring=g.floor() as i64;let f=g.fract();
    let early=1.-smooth(0.26,0.78,f);
    let fibers=0.014*(r*6.8+2.7*(theta*9.+p[2]*0.08).sin()).sin()
        +0.009*(r*15.1+theta*28.+0.05*p[2]).sin()
        +0.009*(p[2]*0.097+theta*4.).sin();
    let micro=(noise([p[0]*2.1,p[1]*2.1,p[2]*0.055],seed^371)-0.5)*0.060
        +(noise([p[0]*7.0,p[1]*7.0,p[2]*0.24],seed^7701)-0.5)*0.022;
    let var=(rand(seed,ring,0,1)-0.5)*0.036+fibers*0.7+micro;
    let mut rgb=[lerp(0.39,0.49,early)+var,lerp(0.23,0.31,early)+var*0.66,lerp(0.107,0.17,early)+var*0.42];
    let mut pore: f64=0.;let mut ray:f64=0.;
    if anatomy{
        for k in (ring-1)..=ring+1{for row in 0..4{
            // Only evaluate the nearby radial band: longest radius 0.245 mm.
            let phase=match row{0=>0.10,1=>0.22,2=>0.48,_=>0.76};
            if (g-(k as f64+phase)).abs()<0.15{pore=pore.max(pore_row(g,theta,r,k,row,seed));}
        }}
        let n=113i64;let j=(theta/TAU*n as f64).floor()as i64;
        for k in j-1..=j+1{
            let id=k.rem_euclid(n);if rand(seed,id,0,34)>0.78{continue;}
            let a=TAU*(k as f64+0.5+(rand(seed,id,0,27)-0.5)*0.6)/n as f64;
            let delta=(theta-a+std::f64::consts::PI).rem_euclid(TAU)-std::f64::consts::PI;
            let w=lerp(0.055,0.16,rand(seed,id,0,28));
            let axial=0.4+0.6*(0.5+0.5*(p[2]*(0.22+0.08*rand(seed,id,0,31))+TAU*rand(seed,id,0,29)).sin()).powi(2);
            let v=(-(delta*r/w).powi(2)).exp()*axial;
            ray=ray.max(v);
        }
        for (i,c) in rgb.iter_mut().enumerate(){
            *c=lerp(*c, [0.61,0.42,0.235][i],ray*0.25);
            *c=lerp(*c, [0.041,0.018,0.006][i],pore*0.79);
        }
    }
    Surface{rgb:rgb.map(|x|x.clamp(0.,1.)),roughness:(0.40+0.10*(1.-early)+0.17*pore-0.06*ray).clamp(0.21,0.85),
        relief_mm:-0.19*pore+0.024*ray+0.006*fibers,growth:g,pore,ray}
}
/// Corners/edges on these six faces evaluate the same coordinates.
pub fn face(face:usize,u:f64,v:f64)->[f64;3]{
    let (x,y,z)=(lerp(12.,76.,u),lerp(-23.,23.,v),lerp(0.,64.,v));
    match face{0=>[x,y,64.],1=>[x,y,0.],2=>[x,-23.,z],3=>[x,23.,z],
        4=>[12.,lerp(-23.,23.,u),z],5=>[76.,lerp(-23.,23.,u),z],_=>panic!("invalid face")}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn shared_face_edges(){for i in 0..=100{let u=i as f64/100.;assert_eq!(face(0,u,0.),face(2,u,1.));assert_eq!(face(0,u,1.),face(3,u,1.));assert_eq!(face(0,0.,u),face(4,u,1.));assert_eq!(face(0,1.,u),face(5,u,1.));
 assert_eq!(face(1,u,0.),face(2,u,0.));assert_eq!(face(1,u,1.),face(3,u,0.));
 assert_eq!(face(1,0.,u),face(4,u,0.));assert_eq!(face(1,1.,u),face(5,u,0.));
 assert_eq!(face(2,0.,u),face(4,0.,u));assert_eq!(face(2,1.,u),face(5,0.,u));
 assert_eq!(face(3,0.,u),face(4,1.,u));assert_eq!(face(3,1.,u),face(5,1.,u));}}
 #[test] fn radial_growth_monotonic(){for z in [0.,20.,64.]{for th in [0.0_f64,1.,2.,3.]{let mut prev=-1.;for i in 8..100{let r=i as f64;let g=coordinates([r*th.cos(),r*th.sin(),z],9).0;assert!(g>prev);prev=g;}}}}
 #[test] fn deterministic_and_bounded(){for k in 0..10000{let p=face(k%6,(k as f64*0.31).sin()*0.5+0.5,(k as f64*0.35).cos()*0.5+0.5);let a=sample(p,7,true);let b=sample(p,7,true);assert_eq!(a.rgb,b.rgb);assert!(a.rgb.iter().all(|v|*v>=0.&&*v<=1.));assert!((-0.21..=0.03).contains(&a.relief_mm));}}
 #[test] fn pores_do_not_cross_ring_boundary(){for i in 0..60{for j in 0..40{let (r,theta)=(i as f64+15.,j as f64*TAU/40.);let p=[r*theta.cos(),r*theta.sin(),0.];let a=sample(p,7,true);if a.growth.fract()<0.015||a.growth.fract()>0.985{assert_eq!(a.pore,0.)}}}}
 #[test] fn ring_porous_distribution_two_unseen_seeds(){for seed in [12,746]{let mut hit=[0;2];let mut count=[0;2];for y in 0..256{for x in 0..256{let a=sample(face(0,(x as f64+0.5)/256.,(y as f64+0.5)/256.),seed,true);let i=usize::from(a.growth.fract()>=0.32);count[i]+=1;hit[i]+=usize::from(a.pore>0.5);}}let early=hit[0] as f64/count[0] as f64;let late=hit[1] as f64/count[1] as f64;assert!(early>5.*late&&early>0.015);}}
 #[test] fn no_artificial_feature_in_baseline(){let a=sample([37.,12.,30.],10,false);assert_eq!(a.pore,0.);assert_eq!(a.ray,0.);}
}
