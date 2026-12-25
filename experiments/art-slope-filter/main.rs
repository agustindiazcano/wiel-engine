mod model;
use model::{Moments,fit_split,Lobe,Filter};
use std::{fs,io::Write,path::Path,time::Instant};
const W:usize=384;const H:usize=320;
fn rand(seed:&mut u64)->f64{*seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((*seed>>11) as f64+0.5)/9007199254740992.}
fn samples(seed:u64,grooves:bool)->Vec<[f64;2]>{
    let mut s=seed;let mut out=Vec::new();
    for i in 0..256 {let r=(-2.*rand(&mut s).ln()).sqrt();let t=std::f64::consts::TAU*rand(&mut s);
        let x=if grooves{(if i%2==0{0.21}else{-0.21})+0.025*r*t.cos()}else{0.15*r*t.cos()};
        out.push([x,0.040*r*t.sin()]);
    } out
}
fn norm(v:[f64;3])->[f64;3]{let l=dot(v,v).sqrt();[v[0]/l,v[1]/l,v[2]/l]}
fn dot(a:[f64;3],b:[f64;3])->f64{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn cross(a:[f64;3],b:[f64;3])->[f64;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn slope(x:f64,y:f64,a:f64)->[f64;2] {let (s,c)=a.sin_cos();[c*x+s*y,-s*x+c*y]}
fn display(v:f64)->u8{let t=(v/(1.+v)).clamp(0.,1.);(255.*if t<0.0031308{12.92*t}else{1.055*t.powf(1./2.4)-0.055}).round() as u8}
fn ppm(path:&Path, pixels:&[[f64;3]]){let mut f=fs::File::create(path).unwrap();write!(f,"P6\n{W} {H}\n255\n").unwrap();for p in pixels{f.write_all(&p.map(display)).unwrap();}}
fn main(){
 let folder=std::env::args().nth(1).expect("output folder");let folder=Path::new(&folder);fs::create_dir_all(folder).unwrap();
 for (kind,seed,grooves) in [("glaze",101,false),("glaze-heldout",202,false),("grooves",303,true),("grooves-heldout",404,true)]{
  let t=Instant::now();let slopes=samples(seed,grooves);let mut m=Moments::default();for &p in &slopes{m.add(p)};let cov=m.covariance();let sigma=0.075; let split=fit_split(&slopes,m); println!("{kind} split_selected={}",split.is_some()); let baseline=Lobe::new(m.mean,[0.;3],sigma);let single=Lobe::new(m.mean,cov,sigma);let selected=Filter::new(m,split,sigma);let reference:Vec<_>=slopes.iter().map(|&p|Lobe::new(p,[0.;3],sigma)).collect();
  // Same geometry, fixed camera and two studio lights in all three comparisons.
  let lights=[(norm([-0.52,0.67,1.0]),[1.2,1.07,0.93]),(norm([0.76,0.14,0.9]),[0.36,0.55,0.85])];
  let mut all=[Vec::new(),Vec::new(),Vec::new(),Vec::new()];let mut squared=[0.;3];let mut n=0usize;
  for py in 0..H {for px in 0..W {
   let x=(px as f64+0.5-W as f64/2.)/(H as f64*0.43);let y=(H as f64/2.-py as f64-0.5)/(H as f64*0.43);let r2=x*x+y*y;
   if r2>=1. {let v=0.015+0.018*(-(x*x+y*y)*0.7).exp();for buf in &mut all{buf.push([v*0.84,v,v*1.12]);}continue;}
   let z=(1.-r2).sqrt();let normal=[x,y,z];let tan=norm(cross([0.,1.,0.],normal));let bit=cross(normal,tan);
   let rot=0.85+1.25*y+0.13*(12.*x+8.*y).sin();let band=0.5+0.5*(18.*x+6.*(y*4.).cos()).sin();
   let base=[0.035+0.012*band,0.105+0.038*band,0.14+0.042*band];
   let mut rgb=[[0.;3];4];for row in &mut rgb{for c in 0..3{row[c]=base[c]*0.23;}}
   for (l,col) in lights{
    let ndl=dot(normal,l).max(0.);if ndl==0.{continue;}
    let half=norm([l[0],l[1],l[2]+1.]);let nh=dot(normal,half);
    if nh<=0.01{continue;}
    let h=slope(dot(half,tan)/nh,dot(half,bit)/nh,rot);
    let vals=[baseline.eval(h),single.eval(h),selected.eval(h),reference.iter().map(|&p|p.eval(h)).sum::<f64>()/slopes.len() as f64];
    // Fixed radiance proxy: this isolates the slope-distribution error, rather than
    // claiming the full masking/geometric/Fresnel factors in a microfacet BRDF.
    for i in 0..4{for c in 0..3{rgb[i][c]+=col[c]*ndl*(base[c]*0.50+0.047*vals[i]);}}
   }
   for i in 0..3{for c in 0..3{squared[i]+=(rgb[i][c]-rgb[3][c]).powi(2);}}
   n+=3;for i in 0..4{all[i].push(rgb[i]);}
  }}
  for (i,name) in ["mean","moments","selected","reference"].iter().enumerate(){ppm(&folder.join(format!("{kind}-{name}.ppm")),&all[i]);}
  println!("{kind}: selected_RMSE={:.7}",(squared[2]/n as f64).sqrt());
  println!("{kind}: mean_RMSE={:.7} moment_RMSE={:.7} improvement={:.3}% samples={} elapsed={:.3}s",(squared[0]/n as f64).sqrt(),(squared[1]/n as f64).sqrt(),100.*(1.-(squared[1]/squared[0]).sqrt()),n/3,t.elapsed().as_secs_f64());
  // Separate microbenchmark: density-only evaluation, no file IO or GPU claims.
  let queries:Vec<_>=(0..65536).map(|i|[0.4*(i as f64*0.031).sin(),0.2*(i as f64*0.029).cos()]).collect();
  for pass in 0..4{let t=Instant::now();let mut sum=0.;for &h in &queries{sum+=match pass{0=>baseline.eval(h),1=>single.eval(h),2=>selected.eval(h),_=>reference.iter().map(|&p|p.eval(h)).sum::<f64>()/slopes.len() as f64};} println!("{kind} density pass {pass}: {:.4} s, checksum {:.4}",t.elapsed().as_secs_f64(),sum);}
  // Check merging separate texel blocks at this seed, not only synthetic unit tests.
  let mut chunked=Moments::default();for group in slopes.chunks(16){let mut block=Moments::default();for &p in group{block.add(p)}chunked=chunked.merge(block);}
  assert!(chunked.covariance().iter().zip(cov).all(|(a,b)|(a-b).abs()<1e-12));
 }
}
