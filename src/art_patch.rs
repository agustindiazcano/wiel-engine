//! Opt-in bicubic decorative patch tessellation with conservative parameter-
//! matched error bound and explicit intra-patch dyadic edge stitching.
use glam::DVec3;
use std::collections::{BTreeMap,BTreeSet};
pub type Patch=[[DVec3;4];4];
const GRID:u32=256; // max depth 7 leaves, with integral centre coordinates.
fn split(c:[DVec3;4])->([DVec3;4],[DVec3;4]){
 let a=c[0].lerp(c[1],0.5);let b=c[1].lerp(c[2],0.5);let d=c[2].lerp(c[3],0.5);
 let e=a.lerp(b,0.5);let f=b.lerp(d,0.5);let g=e.lerp(f,0.5);
 ([c[0],a,e,g],[g,f,d,c[3]])
}
fn split_u(p:Patch)->[Patch;2]{
 let mut out=[[[DVec3::ZERO;4];4];2];
 for j in 0..4{let(a,b)=split([p[0][j],p[1][j],p[2][j],p[3][j]]);
  for i in 0..4{out[0][i][j]=a[i];out[1][i][j]=b[i];}}
 out
}
fn transpose(p:Patch)->Patch{std::array::from_fn(|i|std::array::from_fn(|j|p[j][i]))}
fn split_v(p:Patch)->[Patch;2]{split_u(transpose(p)).map(transpose)}
pub fn bound(p:&Patch)->f64{
 let(mut uu,mut uv,mut vv)=(0f64,0f64,0f64);
 for i in 0..2{for j in 0..4{uu=uu.max((6.*(p[i+2][j]-2.*p[i+1][j]+p[i][j])).length());}}
 for i in 0..4{for j in 0..2{vv=vv.max((6.*(p[i][j+2]-2.*p[i][j+1]+p[i][j])).length());}}
 for i in 0..3{for j in 0..3{uv=uv.max((9.*(p[i+1][j+1]-p[i+1][j]-p[i][j+1]+p[i][j])).length());}}
 (uu+2.*uv+vv)/8.
}
fn b3(t:f64)->[f64;4]{let s=1.-t;[s*s*s,3.*s*s*t,3.*s*t*t,t*t*t]}
fn b2(t:f64)->[f64;3]{let s=1.-t;[s*s,2.*s*t,t*t]}
pub fn eval(p:&Patch,u:f64,v:f64)->(DVec3,DVec3,DVec3){
 let a=b3(u);let b=b3(v);let c=b2(u);let d=b2(v);
 let(mut x,mut du,mut dv)=(DVec3::ZERO,DVec3::ZERO,DVec3::ZERO);
 for i in 0..4{for j in 0..4{x+=p[i][j]*a[i]*b[j];}}
 for i in 0..3{for j in 0..4{du+=(p[i+1][j]-p[i][j])*3.*c[i]*b[j];}}
 for i in 0..4{for j in 0..3{dv+=(p[i][j+1]-p[i][j])*3.*a[i]*d[j];}}
 (x,du,dv)
}
#[derive(Clone,Copy,Debug)]
struct Leaf{u:u32,v:u32,w:u32,depth:u32,b:f64}
#[derive(Debug)]
pub struct Tessellation{
 pub uv:Vec<[f64;2]>,pub indices:Vec<u32>,pub leaves:usize,pub max_bound:f64,pub max_depth:u32
}
fn collect(p:Patch,u:u32,v:u32,w:u32,depth:u32,tolerance:f64,uniform:Option<u32>,out:&mut Vec<Leaf>)->Option<()>{
 let b=bound(&p);
 let stop=uniform.map(|d|depth==d).unwrap_or(b<=tolerance);
 if stop{
  if b>tolerance{return None}
  out.push(Leaf{u,v,w,depth,b});return Some(());
 }
 if depth>=7||w<4{return None}
 let half=w/2;
 for(i,a) in split_u(p).into_iter().enumerate(){for(j,b) in split_v(a).into_iter().enumerate(){
    collect(b,u+i as u32*half,v+j as u32*half,half,depth+1,tolerance,uniform,out)?;
 }}
 Some(())
}
/// Uniform depth chosen from the adaptive worst leaf, or adaptive stitched
/// leaves. Bound guarantees distance to corresponding parameter-plane
/// interpolant, not full inter-patch watertightness nor topology.
pub fn tessellate(p:Patch,tolerance:f64,uniform:bool)->Option<Tessellation>{
 if !tolerance.is_finite()||tolerance<=0.||!p.iter().flatten().all(|x|x.is_finite()){return None}
 let mut leaves=Vec::new();collect(p,0,0,GRID,0,tolerance,None,&mut leaves)?;
 let max_depth=leaves.iter().map(|l|l.depth).max()?;
 if uniform{leaves.clear();collect(p,0,0,GRID,0,tolerance,Some(max_depth),&mut leaves)?;}
 let mut horiz:BTreeMap<u32,BTreeSet<u32>>=BTreeMap::new();
 let mut vert:BTreeMap<u32,BTreeSet<u32>>=BTreeMap::new();
 for l in &leaves{for x in [l.u,l.u+l.w]{for y in [l.v,l.v+l.w]{
  horiz.entry(y).or_default().insert(x);vert.entry(x).or_default().insert(y);
 }}}
 let(mut uv,mut indices,mut map)=(Vec::new(),Vec::new(),BTreeMap::new());
 let mut vertex=|x:u32,y:u32|->u32{
  *map.entry((x,y)).or_insert_with(||{let n=uv.len()as u32;uv.push([x as f64/GRID as f64,y as f64/GRID as f64]);n})
 };
 for l in &leaves{
  let(x,y,w)=(l.u,l.v,l.w);
  let mut edge=Vec::new();
  for &a in horiz[&y].range(x..x+w){edge.push(vertex(a,y));}
  for &b in vert[&(x+w)].range(y..y+w){edge.push(vertex(x+w,b));}
  for &a in horiz[&(y+w)].range((x+1)..=x+w).rev(){edge.push(vertex(a,y+w));}
  for &b in vert[&x].range((y+1)..=y+w).rev(){edge.push(vertex(x,b));}
  if edge.len()==4{indices.extend([edge[0],edge[1],edge[2],edge[0],edge[2],edge[3]]);}
  else {let c=vertex(x+w/2,y+w/2);for i in 0..edge.len(){indices.extend([c,edge[i],edge[(i+1)%edge.len()]]);}}
 }
 Some(Tessellation{uv,indices,leaves:leaves.len(),max_bound:leaves.iter().map(|l|l.b).fold(0.,f64::max),max_depth})
}
/// One stylized open petal, defined in xy with curvature into z.
pub fn petal()->Patch{
 let radii=[0.09,0.6,1.27,1.55];let widths=[0.045,0.36,0.40,0.04];
 let spine=[0.,0.03,-0.18,0.46];let curl=[0.,0.34,0.13,0.09];
 std::array::from_fn(|i|std::array::from_fn(|j|{
  let v=[-1.,-0.42,0.42,1.][j];DVec3::new(v*widths[i],radii[i]+0.015*v*v,spine[i]+curl[i]*v*v+v*0.027*i as f64)
 }))
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn topology_and_bound(){
  for tol in [0.004,0.009,0.021]{
   let p=petal();let q=tessellate(p,tol,false).unwrap();
   let mut edges=BTreeMap::new();let mut area=0.;
   for t in q.indices.chunks_exact(3){
    let a=q.uv[t[0]as usize];let b=q.uv[t[1]as usize];let c=q.uv[t[2]as usize];
    let signed=((b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]))/2.;
    assert!(signed>0.);area+=signed;
    for k in 0..3{let mut e=[t[k],t[(k+1)%3]];e.sort();*edges.entry(e).or_insert(0)+=1;}
    let pa=eval(&p,a[0],a[1]).0;let pb=eval(&p,b[0],b[1]).0;let pc=eval(&p,c[0],c[1]).0;
    for i in 0..=8{for j in 0..=8-i{let x=i as f64/8.;let y=j as f64/8.;let z=1.-x-y;
      let uv=[a[0]*x+b[0]*y+c[0]*z,a[1]*x+b[1]*y+c[1]*z];
      assert!((eval(&p,uv[0],uv[1]).0-(pa*x+pb*y+pc*z)).length()<=tol);
    }}
   }
   assert!((area-1.).abs()<1e-12);
   for(e,n)in edges{
     let a=q.uv[e[0]as usize];let b=q.uv[e[1]as usize];
     assert_eq!(n,if (a[0]==b[0]&&(a[0]==0.||a[0]==1.))||(a[1]==b[1]&&(a[1]==0.||a[1]==1.)){1}else{2});
   }
  }
 }
 #[test]fn invalid_or_too_fine(){
   assert!(tessellate(petal(),0.,false).is_none());
   assert!(tessellate(petal(),1e-12,false).is_none());
 }
}
