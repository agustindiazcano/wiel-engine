//! Closed orientable manifold Catmull–Clark with uniform integer
//! semi-sharp masks, deterministic indexing. Isolated neutral geometry.
use std::collections::{BTreeMap,BTreeSet};
pub type V=[f64;3];
pub type Edge=(usize,usize);
pub fn key(a:usize,b:usize)->Edge{if a<b{(a,b)}else{(b,a)}}
pub fn add(a:V,b:V)->V{[a[0]+b[0],a[1]+b[1],a[2]+b[2]]}
pub fn sub(a:V,b:V)->V{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
pub fn mul(a:V,s:f64)->V{a.map(|v|v*s)}
pub fn dot(a:V,b:V)->f64{a.into_iter().zip(b).map(|(a,b)|a*b).sum()}
pub fn cross(a:V,b:V)->V{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
pub fn len(v:V)->f64{dot(v,v).sqrt()}
fn mean<I:Iterator<Item=V>>(iter:I,n:usize)->V{assert!(n>0);mul(iter.fold([0.;3],add),1./n as f64)}
#[derive(Clone,Debug)]
pub struct Mesh{
 pub p:Vec<V>,pub f:Vec<Vec<usize>>,
 pub sharp:BTreeMap<Edge,u32>,
 // Feature lineage persists independently of current crease sharpness.
 pub features:BTreeSet<Edge>,
}
pub fn incidence(m:&Mesh)->BTreeMap<Edge,Vec<usize>>{
 let mut edges:BTreeMap<Edge,Vec<usize>>=BTreeMap::new();
 let mut winding:BTreeMap<Edge,i32>=BTreeMap::new();
 assert!(m.p.iter().flatten().all(|x|x.is_finite()));
 for (i,f) in m.f.iter().enumerate(){
    assert!(f.len()>=3&&f.iter().all(|j|*j<m.p.len()));
    assert_eq!(f.iter().copied().collect::<BTreeSet<_>>().len(),f.len());
    for k in 0..f.len(){
       let(a,b)=(f[k],f[(k+1)%f.len()]);
       edges.entry(key(a,b)).or_default().push(i);
       *winding.entry(key(a,b)).or_default()+=if a<b{1}else{-1};
    }
 }
 assert!(edges.values().all(|v|v.len()==2)&&winding.values().all(|v|*v==0),"closed orientable two-face edge incidence only");
 assert!(m.sharp.keys().all(|e|edges.contains_key(e))&&m.features.iter().all(|e|edges.contains_key(e)));
 edges
}
pub fn subdivide(m:&Mesh)->Mesh{
 let edges=incidence(m);
 let fp=m.f.iter().map(|f|mean(f.iter().map(|i|m.p[*i]),f.len())).collect::<Vec<_>>();
 let mut vertex_faces=vec![vec![];m.p.len()];let mut neighbors=vec![vec![];m.p.len()];let mut crease_neighbors=vec![vec![];m.p.len()];
 for (i,f) in m.f.iter().enumerate(){for j in f{vertex_faces[*j].push(i)}}
 for (&(a,b),_) in &edges{
    neighbors[a].push(b);neighbors[b].push(a);
    if m.sharp.get(&(a,b)).copied().unwrap_or(0)>0{crease_neighbors[a].push(b);crease_neighbors[b].push(a);}
 }
 let mut p=Vec::with_capacity(m.p.len()+edges.len()+m.f.len());
 for i in 0..m.p.len(){
    let n=neighbors[i].len();assert!(n>=3&&n==vertex_faces[i].len());
    let v=m.p[i];
    let q=mean(vertex_faces[i].iter().map(|j|fp[*j]),n);
    let r=mean(neighbors[i].iter().map(|j|mul(add(v,m.p[*j]),0.5)),n);
    let smooth=mul(add(add(q,mul(r,2.)),mul(v,n as f64-3.)),1./n as f64);
    let c=&crease_neighbors[i];
    // Integer sharpness only: smooth/dart, two-edge crease, corner.
    p.push(match c.len(){0|1=>smooth,2=>add(mul(v,0.75),mul(add(m.p[c[0]],m.p[c[1]]),0.125)),_=>v});
 }
 let mut ids=BTreeMap::new();let mut sharp=BTreeMap::new();let mut features=BTreeSet::new();
 for (&(a,b),fs) in &edges{
    let e=p.len();ids.insert((a,b),e);
    let s=m.sharp.get(&(a,b)).copied().unwrap_or(0);
    p.push(if s>0{mul(add(m.p[a],m.p[b]),0.5)}else{mul(add(add(m.p[a],m.p[b]),add(fp[fs[0]],fp[fs[1]])),0.25)});
    if s>1{sharp.insert(key(a,e),s-1);sharp.insert(key(e,b),s-1);}
    if m.features.contains(&(a,b)){features.insert(key(a,e));features.insert(key(e,b));}
 }
 let off=p.len();p.extend(&fp);
 let mut f=Vec::new();
 for (i,face) in m.f.iter().enumerate(){
    for j in 0..face.len(){
      let v=face[j];let next=face[(j+1)%face.len()];let prev=face[(j+face.len()-1)%face.len()];
      f.push(vec![v,ids[&key(v,next)],off+i,ids[&key(prev,v)]]);
    }
 }
 Mesh{p,f,sharp,features}
}
pub fn normal(m:&Mesh,f:&[usize])->V{
 let mut n=[0.;3];let p=m.p[f[0]];
 for j in 1..f.len()-1{n=add(n,cross(sub(m.p[f[j]],p),sub(m.p[f[j+1]],p)))}
 assert!(len(n)>1e-14);mul(n,1./len(n))
}
pub fn distance_segment(p:V,a:V,b:V)->f64{
 let d=sub(b,a);let q=sub(p,a);let ll=dot(d,d);
 if ll<=1e-16{return len(q)}
 len(sub(p,add(a,mul(d,(dot(q,d)/ll).clamp(0.,1.)))))
}
#[cfg(test)]
mod tests{
 use super::*;
 fn cube()->Mesh{
  let p=vec![[-1.,-1.,-1.],[1.,-1.,-1.],[1.,1.,-1.],[-1.,1.,-1.],[-1.,-1.,1.],[1.,-1.,1.],[1.,1.,1.],[-1.,1.,1.]];
  let f=vec![vec![3,2,1,0],vec![4,5,6,7],vec![0,1,5,4],vec![1,2,6,5],vec![2,3,7,6],vec![3,0,4,7]];
  Mesh{p,f,sharp:BTreeMap::new(),features:BTreeSet::new()}
 }
 #[test]fn cube_masks_and_topology(){
   let m=cube();let s=subdivide(&m);assert_eq!((s.p.len(),s.f.len(),incidence(&s).len()),(26,24,48));
   assert!(len(sub(s.p[6],[5./9.;3]))<1e-13);
   assert!(s.f.iter().all(|f|f.len()==4));
 }
 #[test]fn crease_rules_decay_and_lineage(){
   let mut m=cube();m.sharp.insert(key(0,1),2);m.sharp.insert(key(1,2),2);m.features.extend(m.sharp.keys().copied());
   let s=subdivide(&m);
   assert!(len(sub(s.p[1],[0.75,-0.75,-1.]))<1e-13);
   assert_eq!((s.sharp.len(),s.features.len()),(4,4));
   assert_eq!(s.sharp.values().copied().collect::<BTreeSet<_>>(),BTreeSet::from([1]));
   assert!(s.p.iter().any(|p|len(sub(*p,[0.,-1.,-1.]))<1e-13));
   let t=subdivide(&s);assert_eq!(t.sharp.len(),0);assert_eq!(t.features.len(),8);
   let mut baseline=m.clone();baseline.sharp.clear();
   let mut b=subdivide(&baseline);b=subdivide(&b);
   assert_eq!(b.f,t.f);assert_eq!(b.features,t.features);assert_ne!(b.p,t.p);
 }
 #[test]fn affine_translation(){
   let a=cube();let mut b=a.clone();let d=[2.,-3.,4.];for p in &mut b.p{*p=add(*p,d)}
   let a=subdivide(&a);let b=subdivide(&b);
   assert!(a.p.iter().zip(b.p).all(|(x,y)|len(sub(add(*x,d),y))<1e-12));
 }
}
