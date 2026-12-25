//! Standalone decorative gathered textile. No engine or application code.
#[path="../src/art_cloth_drape.rs"]mod art_cloth_drape;
use art_cloth_drape::{V,Edge,Method,len,sub,step,loaded_spring};
use std::io::{Write,BufWriter};
use std::time::Instant;
const NX:usize=31;const NY:usize=37;
const W:f64=1.4;const H:f64=1.55;const DENSITY:f64=0.22;
const SECONDS:f64=6.;
fn initial()->(Vec<V>,Vec<f64>,Vec<Edge>,f64){
 let dx=W/(NX-1)as f64;let dz=H/(NY-1)as f64;
 let mass=DENSITY*dx*dz;
 let mut p=Vec::new();let mut inv=Vec::new();
 for j in 0..NY{for i in 0..NX{
   let u=i as f64/(NX-1)as f64;let v=j as f64/(NY-1)as f64;
   // Gathered header (seven sewn support loops), widening toward free hem.
   let x=W*(u-0.5)*(0.72+0.28*v);
   let y=0.073*(std::f64::consts::TAU*3.*u+0.18).sin()*(1.-0.62*v)
     +0.012*(std::f64::consts::TAU*(1.5*u+1.7*v)).sin()*v;
   let z=-H*v+0.026*(std::f64::consts::TAU*u).sin()*v;
   p.push([x,y,z]);inv.push(if j==0&&i%5==0{0.}else{1./mass});
 }}
 let mut edges=Vec::new();
 // In-plane structural, diagonal shear; soft two-hop chord bending proxy.
 let offsets=[(1,0,0.012,0),(0,1,0.012,0),(1,1,0.025,1),(-1,1,0.025,1),(2,0,0.32,2),(0,2,0.32,2)];
 for j in 0..NY{for i in 0..NX{for (di,dj,alpha,kind) in offsets{
    let a=i as i32+di;let b=j as i32+dj;
    if a>=0&&a<NX as i32&&b>=0&&b<NY as i32{
       let rest=(di as f64*dx).hypot(dj as f64*dz);
       edges.push(Edge{a:i+j*NX,b:a as usize+b as usize*NX,rest,compliance:alpha,kind,lambda:0.});
    }
 }}}
 (p,inv,edges,mass)
}
fn save(path:&str,p:&[V]){
 let mut f=BufWriter::new(std::fs::File::create(path).unwrap());
 for x in p{writeln!(f,"v {:.9} {:.9} {:.9}",x[0],x[1],x[2]).unwrap();}
 for j in 0..NY{for i in 0..NX{writeln!(f,"vt {:.8} {:.8}",i as f64/(NX-1)as f64,1.-j as f64/(NY-1)as f64).unwrap();}}
 writeln!(f,"s 1").unwrap();
 for j in 0..NY-1{for i in 0..NX-1{
  let a=i+j*NX+1;let b=a+1;let c=a+NX;let d=c+1;
  writeln!(f,"f {a}/{a} {b}/{b} {c}/{c}\nf {b}/{b} {d}/{d} {c}/{c}").unwrap();
 }}
}
#[derive(Clone,Copy)]
struct Def{label:&'static str,hz:f64,iters:usize}
fn run(d:Def,method:Method)->(Vec<V>,Vec<f64>){
 let(mutu,weights,mut edges,mass)=initial();let mut p=mutu.clone();let mut v=vec![[0.;3];p.len()];let mut old=p.clone();
 let start=Instant::now();let dt=1./d.hz;
 for _ in 0..(SECONDS*d.hz) as usize{step(&mut p,&mut v,&weights,&mut edges,&mut old,dt,d.iters,method,5.);}
 let elapsed=start.elapsed().as_secs_f64();
 assert!(p.iter().flatten().all(|x|x.is_finite()));
 for i in 0..p.len(){if weights[i]==0.{assert_eq!(p[i],mutu[i]);}}
 let mut strains:Vec<f64>=edges.iter().filter(|e|e.kind==0).map(|e|(len(sub(p[e.a],p[e.b]))/e.rest-1.).abs()).collect();
 strains.sort_by(f64::total_cmp);
 let max_strain=*strains.last().unwrap();let p95=strains[(strains.len()*95)/100];
 let avg=strains.iter().sum::<f64>()/strains.len()as f64;
 let zmin=p.iter().map(|x|x[2]).fold(f64::INFINITY,f64::min);
 let y_min=p.iter().map(|x|x[1]).fold(f64::INFINITY,f64::min);
 let y_max=p.iter().map(|x|x[1]).fold(f64::NEG_INFINITY,f64::max);
 let kinetic=v.iter().zip(&weights).filter(|(_,w)|**w>0.).map(|(x,_)|0.5*mass*len(*x).powi(2)).sum::<f64>();
 // The elastic energy is physical only for the stated XPBD spring model;
 // report as a common diagnostic for both methods, not PBD energy law.
 let elastic=edges.iter().map(|e|0.5*(len(sub(p[e.a],p[e.b]))-e.rest).powi(2)/e.compliance).sum::<f64>();
 (p,vec![avg,p95,max_strain,zmin,y_max-y_min,kinetic,elastic,elapsed])
}
fn main(){
 let prefix=std::env::args().nth(1).expect("output prefix");
 let mut spring=String::from("method,hz,iterations,actual_extension_m,analytic_extension_m\n");
 for method in [Method::Pbd,Method::Xpbd]{for hz in [30.,60.,120.]{for n in [2,8,16]{
   spring+=&format!("{method:?},{hz},{n},{},{}\n",loaded_spring(1./hz,n,method),0.1*9.81*0.02);
 }}}
 std::fs::write(format!("{prefix}-spring.csv"),spring).unwrap();
 let reference=Def{label:"fine",hz:240.,iters:32};
 let (reference_p,reference_v)=run(reference,Method::Xpbd);
 save(&format!("{prefix}-xpbd-fine.obj"),&reference_p);
 let mut csv=String::from("method,setting,hz,iterations,mean_abs_strain,p95_abs_strain,max_abs_strain,lowest_z_m,depth_range_m,kinetic_j,elastic_diagnostic_j,elapsed_s,rms_to_fine_m\n");
 let mut record=|method:Method,d:Def,p:&[V],m:&[f64]| {
   let rms=(p.iter().zip(&reference_p).map(|(a,b)|len(sub(*a,*b)).powi(2)).sum::<f64>()/p.len()as f64).sqrt();
   let line=format!("{method:?},{},{},{},{},{},{},{},{},{},{},{},{}\n",d.label,d.hz,d.iters,m[0],m[1],m[2],m[3],m[4],m[5],m[6],m[7],rms);
   print!("{line}");csv+=&line;
 };
 record(Method::Xpbd,reference,&reference_p,&reference_v);
 for d in [Def{label:"low",hz:30.,iters:3},Def{label:"nominal",hz:60.,iters:8},Def{label:"high",hz:120.,iters:16}]{
   for method in [Method::Pbd,Method::Xpbd]{
      let (p,m)=run(d,method);
      let name=match method{Method::Pbd=>"pbd",Method::Xpbd=>"xpbd"};
      save(&format!("{prefix}-{name}-{}.obj",d.label),&p);record(method,d,&p,&m);
   }
 }
 std::fs::write(format!("{prefix}-cloth.csv"),csv).unwrap();
}
