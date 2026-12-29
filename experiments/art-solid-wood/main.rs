mod model;
use model::{sample,face};
use std::{fs,path::Path,io::{Write,BufWriter},time::Instant};
fn s8(x:f64)->u8 {let x=x.clamp(0.,1.);(255.*if x<=0.0031308{12.92*x}else{1.055*x.powf(1./2.4)-0.055}).round()as u8}
fn linear(x:f64)->u8{(255.*x.clamp(0.,1.)).round()as u8}
fn main(){
 let folder=std::env::args().nth(1).expect("folder");let n:usize=std::env::args().nth(2).unwrap_or("1024".into()).parse().unwrap();assert!((128..=2048).contains(&n));
 let root=Path::new(&folder);fs::create_dir_all(root).unwrap();
 for (label,detail) in [("baseline",false),("anatomy",true)]{
  let t=Instant::now();let mut pores=[0usize;2];let mut cells=[0usize;2];let mut ray_cells=0usize;
  for f in 0..6{
   let mut colors=BufWriter::new(fs::File::create(root.join(format!("{label}-{f}-color.ppm"))).unwrap());
   let mut height=BufWriter::new(fs::File::create(root.join(format!("{label}-{f}-height.pgm"))).unwrap());
   let mut rough=BufWriter::new(fs::File::create(root.join(format!("{label}-{f}-rough.pgm"))).unwrap());
   write!(colors,"P6\n{n} {n}\n255\n").unwrap();write!(height,"P5\n{n} {n}\n255\n").unwrap();write!(rough,"P5\n{n} {n}\n255\n").unwrap();
   for y in 0..n{for x in 0..n{
     let mut rgb=[0.;3];let(mut roughness,mut relief,mut pore,mut ray,mut growth)=(0.,0.,0.,0.,0.);
     for oy in [0.25,0.75]{for ox in [0.25,0.75]{
        let s=sample(face(f,(x as f64+ox)/n as f64,1.-(y as f64+oy)/n as f64),8127,detail);
        for k in 0..3{rgb[k]+=s.rgb[k]*0.25;}roughness+=s.roughness*0.25;relief+=s.relief_mm*0.25;
        pore+=s.pore*0.25;ray+=s.ray*0.25;growth+=s.growth*0.25;
     }}
     let s=model::Surface{rgb,roughness,relief_mm:relief,pore,ray,growth};
     colors.write_all(&s.rgb.map(s8)).unwrap();height.write_all(&[linear((s.relief_mm+0.21)/0.24)]).unwrap();rough.write_all(&[linear(s.roughness)]).unwrap();
     if f==0{let i=usize::from(s.growth.fract()>=0.32);cells[i]+=1;pores[i]+=usize::from(s.pore>0.5);ray_cells+=usize::from(s.ray>0.35);}
   }}
  }
  println!("{label}: {n}² six faces, {} texels, end-grain pore area early {:.4}% late {:.4}%, ray coverage {:.4}%, {:.3}s",n*n*6,100.*pores[0]as f64/cells[0]as f64,100.*pores[1]as f64/cells[1]as f64,100.*ray_cells as f64/(n*n)as f64,t.elapsed().as_secs_f64());
 }
}
