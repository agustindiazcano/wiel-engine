//! Decorative glazed ceramic study. No engine/application integration.
mod model;
use model::{Field,Diff,Params,integrate,metrics};
use std::io::{Write,BufWriter};
use std::time::Instant;
const N:usize=152;
const T:f64=4200.;
const DT:f64=0.65;
const IMG:usize=800;
fn params(axis:usize)->Params{
 let (x,y)=match axis {0=>(1.,1.),1=>(2.,0.5),_=>(0.5,2.)};
 Params{du:Diff{x:0.16*x,y:0.16*y},dv:Diff{x:0.08*x,y:0.08*y},feed:0.032,kill:0.056}
}
fn sample(f:&Field,x:f64,y:f64)->f64{
 let n=f.n;let qx=x.rem_euclid(1.)*n as f64;let qy=y.rem_euclid(1.)*n as f64;
 let i=qx.floor()as usize%n;let j=qy.floor()as usize%n;
 let s=qx.fract();let t=qy.fract();
 let a=f.v[i+n*j]*(1.-s)+f.v[(i+1)%n+n*j]*s;
 let b=f.v[i+n*((j+1)%n)]*(1.-s)+f.v[(i+1)%n+n*((j+1)%n)]*s;
 a*(1.-t)+b*t
}
fn smooth(a:f64,b:f64,x:f64)->f64{let p=((x-a)/(b-a)).clamp(0.,1.);p*p*(3.-2.*p)}
fn mix(a:[f64;3],b:[f64;3],t:f64)->[f64;3]{[a[0]*(1.-t)+b[0]*t,a[1]*(1.-t)+b[1]*t,a[2]*(1.-t)+b[2]*t]}
fn dot(a:[f64;3],b:[f64;3])->f64{a.into_iter().zip(b).map(|(x,y)|x*y).sum()}
fn norm(a:[f64;3])->[f64;3]{let n=dot(a,a).sqrt();a.map(|x|x/n)}
// Arbitrary glaze color and shallow relief from the scalar field, same
// calibration for both. No per-image normalization or simulated firing.
fn glaze(v:f64)->[f64;3]{
 let ivory=[0.70,0.61,0.44];let teal=[0.065,0.26,0.31];let cobalt=[0.007,0.025,0.08];
 let a=mix(ivory,teal,smooth(0.105,0.165,v));
 mix(a,cobalt,smooth(0.17,0.275,v))
}
fn encode(x:f64)->u8{
 let y=x.clamp(0.,1.);let c=if y<=0.0031308{12.92*y}else{1.055*y.powf(1./2.4)-0.055};
 (c*255.).round()as u8
}
fn tile_height(x:f64,y:f64,f:&Field)->f64{
 let u=(4.*x).rem_euclid(1.);let v=(4.*y).rem_euclid(1.);
 let edge=u.min(1.-u).min(v.min(1.-v));
 let bevel=smooth(0.018,0.048,edge);
 (0.008+0.0011*sample(f,x,y))*bevel
}
fn render(f:&Field,path:&str){
 let mut out=BufWriter::new(std::fs::File::create(path).unwrap());write!(out,"P6\n{IMG} {IMG}\n255\n").unwrap();
 let light=norm([-0.45,-0.58,0.80]);let half=norm([light[0],light[1],light[2]+1.]);
 for j in 0..IMG{for i in 0..IMG{
   let x=(i as f64+0.5)/IMG as f64;let y=(j as f64+0.5)/IMG as f64;
   let border=0.055;let mut rgb=[0.016,0.022,0.032];
   if x>border&&x<1.-border&&y>border&&y<1.-border{
      let x=(x-border)/(1.-2.*border);let y=(y-border)/(1.-2.*border);
      let u=(4.*x).rem_euclid(1.);let v=(4.*y).rem_euclid(1.);
      let edge=u.min(1.-u).min(v.min(1.-v));
      if edge>0.018{
         let h=1./IMG as f64;
         let dx=(tile_height(x+h,y,f)-tile_height(x-h,y,f))/(2.*h);
         let dy=(tile_height(x,y+h,f)-tile_height(x,y-h,f))/(2.*h);
         let nor=norm([-dx,-dy,1.]);let g=sample(f,x,y);
         let base=glaze(g);
         let nl=dot(nor,light).max(0.);
         let spec=0.22*dot(nor,half).max(0.).powf(48.);
         // Same gentle broad window reflection on all tiles.
         let soft=0.025*(-18.*(x+0.6*y-0.43).powi(2)).exp();
         let glow=0.55+0.46*nl;
         rgb=[base[0]*glow+spec+soft,base[1]*glow+spec+soft,base[2]*glow+spec+soft];
      }else{
         rgb=[0.040,0.036,0.029].map(|c|c*(0.8+0.2*smooth(0.,0.018,edge)));
      }
   }
   out.write_all(&rgb.map(encode)).unwrap();
 }}
}
fn save_field(f:&Field,path:&str){
 let mut b=BufWriter::new(std::fs::File::create(path).unwrap());
 writeln!(b,"x,y,u,v").unwrap();
 for y in 0..f.n{for x in 0..f.n{let i=x+y*f.n;writeln!(b,"{x},{y},{:.10},{:.10}",f.u[i],f.v[i]).unwrap();}}
}
fn run(prefix:&str,name:&str,axis:usize,seed:u64,dt:f64,save:bool)->(Field,String){
 let steps=(T/dt).round()as usize;let dt=T/steps as f64;
 let p=params(axis);let s=Instant::now();
 let f=integrate(Field::seeded(N,seed),&p,dt,steps);let secs=s.elapsed().as_secs_f64();
 let m=metrics(&f);let(lo,hi)=(f.v.iter().copied().fold(f64::INFINITY,f64::min),f.v.iter().copied().fold(f64::NEG_INFINITY,f64::max));
 let row=format!("{name},{seed},{axis},{steps},{dt},{},{},{},{},{},{},{},{lo},{hi},{secs}\n",m[0],m[1],m[2],m[3],m[4],m[5],m[6]);
 print!("{row}");
 if save{save_field(&f,&format!("{prefix}-{name}.csv"));render(&f,&format!("{prefix}-{name}.ppm"));}
 (f,row)
}
fn main(){
 let prefix=std::env::args().nth(1).expect("output prefix");
 let mut csv=String::from("case,seed,axis,steps,dt,order,tangent_angle_deg,gradient_y_over_x,mean_v,std_v,fraction_v_ge_0.2,gradient_energy,min_v,max_v,seconds\n");
 let(_,a)=run(&prefix,"iso",0,8271,DT,true);csv+=&a;
 let(f,b)=run(&prefix,"x",1,8271,DT,true);csv+=&b;
 let(_,c)=run(&prefix,"y",2,8271,DT,true);csv+=&c;
 let(_,d)=run(&prefix,"iso-seed2",0,44297,DT,false);csv+=&d;
 let(_,e)=run(&prefix,"x-seed2",1,44297,DT,false);csv+=&e;
 let (fine,r)=run(&prefix,"x-dt-half",1,8271,DT*0.5,false);csv+=&r;
 let rmse=(f.v.iter().zip(&fine.v).map(|(a,b)|(a-b).powi(2)).sum::<f64>()/(N*N)as f64).sqrt();
 println!("halved_dt_field_rmse={rmse:.7} (nonlinear dynamics; compare orientation also)");
 std::fs::write(format!("{prefix}-metrics.csv"),csv).unwrap();
}
