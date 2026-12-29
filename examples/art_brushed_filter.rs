//! Standalone decorative enamel/silver pendant. Isolated slope-density
//! experiment, no engine renderer/game integration.
#[path="../src/art_slope_filter.rs"] mod art_slope_filter;
use art_slope_filter::{Tone,Moments,slope,box_moments,density};
use std::io::{BufWriter,Write};
use std::time::Instant;
const W:usize=416; const H:usize=300; const FRAMES:usize=9;
const SX:f64=0.035; const SY:f64=0.052;
const XSPAN:f64=2.02; const YSPAN:f64=1.45673;
const TAU:f64=std::f64::consts::TAU;
const TX:[Tone;5]=[
 Tone{amplitude:0.048,omega:TAU*161.,phase:0.13},
 Tone{amplitude:0.041,omega:TAU*227.,phase:1.42},
 Tone{amplitude:0.039,omega:TAU*307.,phase:2.26},
 Tone{amplitude:0.029,omega:TAU*391.,phase:4.72},
 Tone{amplitude:0.027,omega:TAU*509.,phase:0.85}];
const TY:[Tone;3]=[
 Tone{amplitude:0.011,omega:TAU*157.,phase:1.3},
 Tone{amplitude:0.012,omega:TAU*281.,phase:3.5},
 Tone{amplitude:0.009,omega:TAU*419.,phase:5.4}];
fn smooth(a:f64,b:f64,x:f64)->f64 {let t=((x-a)/(b-a)).clamp(0.,1.);t*t*(3.-2.*t)}
fn xy(i:usize,j:usize,dx:f64,dy:f64)->(f64,f64) {
 ((i as f64+dx-W as f64*0.5)*XSPAN/W as f64,(H as f64*0.5-j as f64-dy)*YSPAN/H as f64)
}
#[derive(Clone,Copy)]
struct Surface{base:[f64;3], mx:f64,my:f64, ring:f64, roi:bool, inside:bool}
fn geometry(x:f64,y:f64)->Surface {
 let (sn,cs)=(0.28_f64).sin_cos();
 let u=(cs*x+sn*y)/0.82;
 let v=(-sn*x+cs*y)/0.49;
 let q=(u*u+v*v).sqrt();
 let shade=0.006+0.023*(-1.8*(x*x+y*y)).exp();
 let bg=[shade*0.58,shade*0.80,shade*1.25];
 if q>=1. {return Surface{base:bg,mx:0.,my:0.,ring:0.,roi:false,inside:false}}
 // Elliptical convex dome plus smooth bevel; derivative wrt q².
 let f=-0.14-0.10*smooth(0.78,0.99,q);
 let mx=2.*f*(u*cs/0.82-v*sn/0.49);
 let my=2.*f*(u*sn/0.82+v*cs/0.49);
 let l=(1.+mx*mx+my*my).sqrt();
 let diffuse=((0.4*mx-0.35*my+0.83)/l).max(0.);
 let ring=smooth(0.66,0.70,q);
 let a=v.atan2(u);
 // Enamel inset: delicate engraved radial guilloché and quiet blue coating.
 let ornamental=(1.-smooth(0.0,0.07,(q-0.38-0.09*(10.*a+4.*q).cos()).abs()))
     *(1.-smooth(0.58,0.64,q))*smooth(0.10,0.23,q);
 let inner_line=1.-smooth(0.004,0.011,(q-0.64).abs());
 let thin_line=1.-smooth(0.004,0.009,(q-0.89).abs());
 let gold=(inner_line+0.6*thin_line).min(1.);
 let edge=1.-0.77*smooth(0.964,1.,q);
 let enamel=[0.012+0.022*diffuse,0.035+0.075*diffuse,0.060+0.14*diffuse];
 let metal=[0.105+0.11*diffuse,0.13+0.12*diffuse,0.17+0.125*diffuse];
 let detail=[0.12,0.18,0.21];
 let mut base=[0.;3];
 for k in 0..3 {base[k]=(enamel[k]*(1.-ring)+metal[k]*ring+detail[k]*ornamental)*edge;}
 base[0]+=0.23*gold; base[1]+=0.14*gold;base[2]+=0.045*gold;
 Surface{base,mx,my,ring:ring*edge*(1.-0.75*gold),roi:q>0.72&&q<0.87,inside:true}
}
fn light(frame:usize)->[f64;2] {let f=frame as f64/(FRAMES-1) as f64;[-0.32+0.64*f,0.115+0.055*(std::f64::consts::PI*f).sin()]}
fn shade(g:Surface,h:[f64;2],x:f64,y:f64,sx:f64,sy:f64)->[f32;3] {
 if !g.inside{return g.base.map(|v|v as f32)}
 // Slope-space response only. Fresnel/masking are omitted; overall
 // scale and colors are constant art illumination, not calibrated BRDF.
 let spec=0.013*density(h[0]-g.mx-x,h[1]-g.my-y,sx,sy)*g.ring;
 let enamel=0.16*(-0.5*((h[0]-g.mx).powi(2)+(h[1]-g.my).powi(2))/0.14_f64.powi(2)).exp()*(1.-g.ring);
 [(g.base[0]+spec*1.0+enamel*0.73)as f32,(g.base[1]+spec*0.91+enamel*0.88)as f32,(g.base[2]+spec*0.79+enamel)as f32]
}
fn encode(x:f32)->u8 {
 let y=x.max(0.)/(1.+x.max(0.));
 let a=if y<=0.0031308{12.92*y}else{1.055*y.powf(1./2.4)-0.055};
 (a*255.).round().clamp(0.,255.)as u8
}
fn write(path:&str,data:&[[f32;3]]) {
 let mut f=BufWriter::new(std::fs::File::create(path).unwrap());
 write!(f,"P6\n{W} {H}\n255\n").unwrap();
 for p in data {f.write_all(&p.map(encode)).unwrap();}
}
fn sample_reference(i:usize,j:usize,h:[f64;2],n:usize,
 xs:&[f64],ys:&[f64])->[f32;3] {
 let mut total=[0.;3];
 for a in 0..n {for b in 0..n{
   let (x,y)=xy(i,j,(b as f64+0.5)/n as f64,(a as f64+0.5)/n as f64);
   let p=shade(geometry(x,y),h,xs[i*n+b],ys[j*n+a],SX,SY);
   for k in 0..3 {total[k]+=p[k] as f64;}
 }}
 total.map(|x|(x/(n*n)as f64)as f32)
}
fn subslopes(n:usize)->(Vec<f64>,Vec<f64>) {
 let xs=(0..W*n).map(|p|slope(&TX,xy(p/n,0,((p%n)as f64+0.5)/n as f64,0.).0)).collect();
 let ys=(0..H*n).map(|p|slope(&TY,xy(0,p/n,0.,((p%n)as f64+0.5)/n as f64).1)).collect();(xs,ys)
}
fn one_sample(g:&[Surface],h:[f64;2],xs:&[Moments],ys:&[Moments])->Vec<[f32;3]> {
 let mut out=Vec::with_capacity(W*H);
 for j in 0..H {for i in 0..W {
    let x=xs[i];let y=ys[j];
    out.push(shade(g[i+W*j],h,x.mean,y.mean,(SX*SX+x.variance).sqrt(),(SY*SY+y.variance).sqrt()));
 }}
 out
}
fn main(){
 let prefix=std::env::args().nth(1).expect("output prefix");
 let start=Instant::now();
 let n=12;
 let(xr,yr)=subslopes(n);
 let(xhi,yhi)=subslopes(24);
 let geometrys:Vec<_>=(0..W*H).map(|p|{let(x,y)=xy(p%W,p/W,0.5,0.5);geometry(x,y)}).collect();
 let roi:Vec<_>=(0..W*H).filter(|p|geometrys[*p].roi).collect();
 let make_x=|w:f64|->Vec<Moments>{(0..W).map(|i|box_moments(&TX,xy(i,0,0.5,0.5).0,w).unwrap()).collect()};
 let make_y=|w:f64|->Vec<Moments>{(0..H).map(|j|box_moments(&TY,xy(0,j,0.5,0.5).1,w).unwrap()).collect()};
 let bx=make_x(0.);let by=make_y(0.);
 let s=Instant::now();let cx=make_x(XSPAN/W as f64);let cy=make_y(YSPAN/H as f64);let prep=s.elapsed().as_secs_f64();
 let mut timings=[0.;3];
 let mut csv=String::from("frame,reference_samples,roi_pixels,center_mae,filtered_mae,center_rmse,filtered_rmse,center_temporal_mae,filtered_temporal_mae,ref24_subset_mae\n");
 let(mut priorb,mut priorc,mut priorr):(Vec<[f32;3]>,Vec<[f32;3]>,Vec<[f32;3]>)=(vec![],vec![],vec![]);
 for t in 0..FRAMES{
    let h=light(t);
    let s=Instant::now();let b=one_sample(&geometrys,h,&bx,&by);timings[0]+=s.elapsed().as_secs_f64();
    let s=Instant::now();let c=one_sample(&geometrys,h,&cx,&cy);timings[1]+=s.elapsed().as_secs_f64();
    let s=Instant::now();let mut r=Vec::with_capacity(W*H);
    for j in 0..H{for i in 0..W{r.push(sample_reference(i,j,h,n,&xr,&yr))}}
    timings[2]+=s.elapsed().as_secs_f64();
    let(mut be,mut ce,mut b2,mut c2,mut bt,mut ct)=(0.,0.,0.,0.,0.,0.);
    for &p in &roi{for k in 0..3 {
      let(db,dc)=(b[p][k]as f64-r[p][k]as f64,c[p][k]as f64-r[p][k]as f64);
      be+=db.abs();ce+=dc.abs();b2+=db*db;c2+=dc*dc;
      if t>0{
       let ref_delta=r[p][k]as f64-priorr[p][k]as f64;
       bt+=(b[p][k]as f64-priorb[p][k]as f64-ref_delta).abs();
       ct+=(c[p][k]as f64-priorc[p][k]as f64-ref_delta).abs();
      }
    }}
    let m=(roi.len()*3)as f64;
    let(mut hi_err,mut hi_count)=(0.,0);
    for &p in roi.iter().step_by(97){
       let hi=sample_reference(p%W,p/W,h,24,&xhi,&yhi);
       for k in 0..3 {hi_err+=(hi[k]as f64-r[p][k]as f64).abs();hi_count+=1;}
    }
    csv+=&format!("{t},{},{},{},{},{},{},{},{},{}\n",n*n,roi.len(),be/m,ce/m,(b2/m).sqrt(),(c2/m).sqrt(),bt/m,ct/m,hi_err/hi_count as f64);
    // Fixed transform shared by all variants; raw linear metrics above.
    write(&format!("{prefix}-center-{t:02}.ppm"),&b);
    write(&format!("{prefix}-filtered-{t:02}.ppm"),&c);
    write(&format!("{prefix}-ref-{t:02}.ppm"),&r);
    priorb=b;priorc=c;priorr=r;
 }
 std::fs::write(format!("{prefix}-metrics.csv"),csv).unwrap();
 println!("roi={} frames={FRAMES} center_seconds={:.6} filter_seconds={:.6} analytic_precompute_seconds={:.6} ref_seconds={:.6} total_seconds={:.3}",roi.len(),timings[0],timings[1],prep,timings[2],start.elapsed().as_secs_f64());
}
