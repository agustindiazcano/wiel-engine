//! Sculptural elliptical sweep. Neutral standalone art geometry only.
mod model;
use model::*;
use std::io::{Write,BufWriter};
const N:usize=160;const SIDES:usize=24;
const A:f64=0.14;const B:f64=0.043;
fn t(i:usize)->f64{-2.8+5.6*i as f64/(N-1)as f64}
fn point(i:usize,j:usize,n:V)->V{
 let t=t(i);let theta=std::f64::consts::TAU*j as f64/SIDES as f64;
 let bin=cross(tangent(t),n);
 add(curve(t),add(mul(n,A*theta.cos()),mul(bin,B*theta.sin())))
}
fn write_obj(path:&str,normals:&[V]){
 let mut f=BufWriter::new(std::fs::File::create(path).unwrap());
 for i in 0..N{for j in 0..SIDES{
   let p=point(i,j,normals[i]);writeln!(f,"v {:.10} {:.10} {:.10}",p[0],p[1],p[2]).unwrap();
 }}
 for i in [0,N-1]{let p=curve(t(i));writeln!(f,"v {:.10} {:.10} {:.10}",p[0],p[1],p[2]).unwrap();}
 writeln!(f,"s 1").unwrap();
 for j in 0..SIDES {
   let material=if j<=2||j==SIDES-1 {"warm-inlay"} else if (11..=12).contains(&j) {"dark-inlay"}else{"blue-enamel"};
   writeln!(f,"usemtl {material}").unwrap();
   let k=(j+1)%SIDES;
   for i in 0..N-1{
       let a=i*SIDES+j+1;let b=i*SIDES+k+1;let c=(i+1)*SIDES+j+1;let d=(i+1)*SIDES+k+1;
       // Outward winding: cross-sectional angular derivative × spine.
       writeln!(f,"f {a} {b} {c}\nf {b} {d} {c}").unwrap();
   }
 }
 writeln!(f,"usemtl warm-inlay").unwrap();
 for j in 0..SIDES{
   let k=(j+1)%SIDES;
   writeln!(f,"f {} {} {}",N*SIDES+1,k+1,j+1).unwrap();
   writeln!(f,"f {} {} {}",N*SIDES+2,(N-1)*SIDES+j+1,(N-1)*SIDES+k+1).unwrap();
 }
}
fn report(name:&str,normals:&[V],reference:&[V],prefix:&str)->String {
 let mut sum=0.;let mut max=0.0_f64;let mut twist_sum=0.;let mut max_twist=0.0_f64;let mut max_long=0.0_f64;
 let mut min_area=f64::INFINITY;let mut max_aspect=0.0_f64;let mut max_ring_error=0.0_f64;let mut max_frame_error=0.0_f64;
 let mut trace=String::from("ring,t,curvature,twist_deg,max_longitudinal_edge,normal_error_to_ode\n");
 for i in 0..N{
    let frame_error=dot(normals[i],tangent(t(i))).abs().max((len(normals[i])-1.).abs());max_frame_error=max_frame_error.max(frame_error);
    let theta=if i==0{0.}else{axial_twist(tangent(t(i-1)),tangent(t(i)),normals[i-1],normals[i])};
    twist_sum+=theta.abs();max_twist=max_twist.max(theta.abs());
    let mut ring_long=0.0_f64;
    for j in 0..SIDES{
      let p=point(i,j,normals[i]);let q=point(i,j,reference[i]);let err=len(sub(p,q));sum+=err*err;max=max.max(err);
      let radial=sub(p,curve(t(i)));let a=dot(radial,normals[i])/A;let b=dot(radial,cross(tangent(t(i)),normals[i]))/B;
      max_ring_error=max_ring_error.max((a*a+b*b-1.).abs()).max(dot(radial,tangent(t(i))).abs());
      if i>0{
        let previous=point(i-1,j,normals[i-1]);let edge=len(sub(p,previous));ring_long=ring_long.max(edge);max_long=max_long.max(edge);
        let k=(j+1)%SIDES;let prev_k=point(i-1,k,normals[i-1]);let curr_k=point(i,k,normals[i]);
        for (a,b,c) in [(previous,prev_k,p),(prev_k,curr_k,p)]{
          let area=0.5*len(cross(sub(b,a),sub(c,a)));min_area=min_area.min(area);
          let longest=len(sub(a,b)).max(len(sub(b,c))).max(len(sub(c,a)));
          if area>1e-16{max_aspect=max_aspect.max(longest*longest/(2.*area));}
        }
      }
    }
    trace+=&format!("{i},{},{},{},{},{}\n",t(i),curvature(t(i)),theta.to_degrees(),ring_long,len(sub(normals[i],reference[i])));
 }
 std::fs::write(format!("{prefix}-{name}-trace.csv"),trace).unwrap();
 format!("{name},{N},{SIDES},{},{},{},{},{},{},{},{},{},{},{}\n",N*SIDES+2,2*(N-1)*SIDES+2*SIDES,
 twist_sum.to_degrees(),max_twist.to_degrees(),(sum/(N*SIDES)as f64).sqrt(),max,max_long,min_area,max_aspect,max_ring_error,max_frame_error)
}
fn main(){
 let prefix=std::env::args().nth(1).expect("output prefix");
 let mut f=vec![frenet(t(0)).unwrap()];let mut m=f.clone();let mut reference=f.clone();let mut fine=f.clone();
 for i in 1..N{
   f.push(frenet(t(i)).unwrap());
   m.push(double_reflection(curve(t(i-1)),curve(t(i)),tangent(t(i-1)),tangent(t(i)),m[i-1]));
   reference.push(rk4(t(i-1),t(i),reference[i-1],96));
   fine.push(rk4(t(i-1),t(i),fine[i-1],192));
 }
 let convergence=reference.iter().zip(&fine).map(|(a,b)|len(sub(*a,*b))).fold(0.,f64::max);
 let mut csv=String::from("method,rings,sides,vertices,triangles,sum_abs_axial_twist_deg,max_step_twist_deg,rms_corresponding_vertex_to_ode,max_vertex_to_ode,max_longitudinal_edge,min_triangle_area,max_triangle_aspect,max_section_residual,max_frame_residual\n");
 for (name,n) in [("frenet",&f),("rmf",&m)]{
    let row=report(name,n,&reference,&prefix);print!("{row}");csv+=&row;
    write_obj(&format!("{prefix}-{name}.obj"),n);
 }
 std::fs::write(format!("{prefix}-metrics.csv"),csv).unwrap();
 let center=(0..N).map(|i|{let p=curve(t(i));format!("{i},{},{},{},{}\n",t(i),p[0],p[1],p[2])}).collect::<String>();
 std::fs::write(format!("{prefix}-center.csv"),format!("ring,t,x,y,z\n{center}")).unwrap();
 println!("RK4 doubled-substeps max normal difference={convergence:.4e}; min curvature sampled={:.6}; max A*kappa sampled={:.6}; half step both methods use identical analytic spine", (0..N).map(|i|curvature(t(i))).fold(f64::INFINITY,f64::min),A*(0..N).map(|i|curvature(t(i))).fold(0.,f64::max));
}
