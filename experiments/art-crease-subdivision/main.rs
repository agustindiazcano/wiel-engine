//! Decorative ribbed ceramic seedpod; no engine/application integration.
mod model;
use model::*;
use std::collections::{BTreeMap,BTreeSet};
use std::io::{Write,BufWriter};
const ANG:usize=16;
fn cage()->Mesh{
 let mut p=Vec::new();let mut f=Vec::new();let mut sharp=BTreeMap::new();let mut features=BTreeSet::new();
 // Broad lower lobe, narrowing waist, angular shoulder and rounded crown.
 let profile=[(0.,0.27),(0.11,0.39),(0.29,0.58),(0.53,0.69),(0.78,0.72),(1.02,0.61),(1.22,0.44),(1.43,0.36),(1.64,0.46),(1.84,0.53),(2.02,0.30),(2.10,0.19)];
 for (j,(z,r)) in profile.iter().enumerate(){
   let t=j as f64/(profile.len()-1)as f64;
   let twist=0.38*(std::f64::consts::PI*t).sin()*0.84+0.20*t;
   let amplitude=0.26*(std::f64::consts::PI*t).sin();
   for i in 0..ANG{
     let a=std::f64::consts::TAU*i as f64/ANG as f64+twist;
     let rr=r*(if i%2==0{1.+amplitude*0.9}else{1.-amplitude});
     p.push([rr*a.cos(),rr*a.sin(),*z]);
   }
 }
 let rings=profile.len();
 f.push((0..ANG).rev().collect());
 for j in 0..rings-1{for i in 0..ANG{
    let k=(i+1)%ANG;let a=j*ANG+i;let b=j*ANG+k;let c=(j+1)*ANG+k;let d=(j+1)*ANG+i;
    f.push(vec![a,b,c,d]);
    if i%2==0&&(1..rings-2).contains(&j){let e=key(a,d);sharp.insert(e,2);features.insert(e);}
 }}
 f.push(((rings-1)*ANG..rings*ANG).collect());
 Mesh{p,f,sharp,features}
}
fn save(path:&str,m:&Mesh){
 let mut f=BufWriter::new(std::fs::File::create(path).unwrap());
 for p in &m.p{writeln!(f,"v {:.10} {:.10} {:.10}",p[0],p[1],p[2]).unwrap();}
 writeln!(f,"s 1").unwrap();
 for a in &m.f{writeln!(f,"f {}",a.iter().map(|i|(i+1).to_string()).collect::<Vec<_>>().join(" ")).unwrap();}
}
fn stats(mut a:Vec<f64>)->[f64;3]{
 a.sort_by(f64::total_cmp);[a.iter().sum::<f64>()/a.len()as f64,a[a.len()/2],a[(a.len()*95)/100]]
}
fn metrics(name:&str,mesh:&Mesh,original:&Mesh,prefix:&str)->String{
 let edges=incidence(mesh);let normals=mesh.f.iter().map(|f|normal(mesh,f)).collect::<Vec<_>>();
 let source=original.features.iter().map(|&(a,b)|(original.p[a],original.p[b])).collect::<Vec<_>>();
 let mut drift=Vec::new();let mut angles=Vec::new();let mut off=Vec::new();
 let mut data=String::from("a,b,feature,dihedral_deg,feature_midpoint_distance\n");
 for (&(a,b),f) in &edges{
   let theta=dot(normals[f[0]],normals[f[1]]).clamp(-1.,1.).acos().to_degrees();
   let feature=mesh.features.contains(&(a,b));let mid=mul(add(mesh.p[a],mesh.p[b]),0.5);
   let d=if feature{let d=source.iter().map(|(u,v)|distance_segment(mid,*u,*v)).fold(f64::INFINITY,f64::min);drift.push(d);angles.push(theta);d}
         else{off.push(theta);0.};
   data+=&format!("{a},{b},{},{theta},{d}\n",u8::from(feature));
 }
 std::fs::write(format!("{prefix}-{name}-edges.csv"),data).unwrap();
 let d=stats(drift);let a=stats(angles);let b=stats(off);
 // Bounds witness only; no physical shrinkage/loss certification.
 let max_r=mesh.p.iter().map(|p|p[0].hypot(p[1])).fold(0.,f64::max);
 let min_area=mesh.f.iter().map(|f|{
    let mut a=0.;for j in 1..f.len()-1{a+=0.5*len(cross(sub(mesh.p[f[j]],mesh.p[f[0]]),sub(mesh.p[f[j+1]],mesh.p[f[0]])))}a
 }).fold(f64::INFINITY,f64::min);
 format!("{name},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",mesh.p.len(),edges.len(),mesh.f.len(),mesh.features.len(),mesh.sharp.len(),d[0],d[1],d[2],a[0],a[1],a[2],b[0],b[1],b[2],max_r,min_area)
}
fn main(){
 let prefix=std::env::args().nth(1).expect("output prefix");let original=cage();
 let mut a=original.clone();a.sharp.clear();let mut b=original.clone();
 for _ in 0..3{a=subdivide(&a);b=subdivide(&b);}
 assert_eq!(a.f,b.f);assert_eq!(a.features,b.features);assert_eq!(a.sharp.len(),0);assert_eq!(b.sharp.len(),0);
 assert_eq!(a.p.len(),b.p.len());
 let mut csv=String::from("method,vertices,edges,faces,feature_edges,active_crease_edges,mean_feature_drift,median_feature_drift,p95_feature_drift,mean_feature_dihedral_deg,median_feature_dihedral_deg,p95_feature_dihedral_deg,mean_other_dihedral_deg,median_other_dihedral_deg,p95_other_dihedral_deg,max_radius,min_face_area\n");
 for (name,m) in [("smooth",&a),("crease",&b)]{
   let row=metrics(name,m,&original,&prefix);print!("{row}");csv+=&row;save(&format!("{prefix}-{name}.obj"),m);
 }
 save(&format!("{prefix}-cage.obj"),&original);
 let mut ridge=String::from("a,b\n");for (a,b) in &original.features{ridge+=&format!("{a},{b}\n");}
 std::fs::write(format!("{prefix}-cage-features.csv"),ridge).unwrap();
 std::fs::write(format!("{prefix}-metrics.csv"),csv).unwrap();
}
