//! Isolated fixed-domain, open-tree venation geometry. Inspired by
//! geometric attraction, not an auxin concentration/transport model.
pub type P=[f64;2];
pub const LENGTH:f64=1.5;
pub const STEP:f64=0.021;
pub fn width(y:f64)->f64{
    let t=(y/LENGTH).clamp(0.,1.);
    0.465*(std::f64::consts::PI*t).sin().max(0.).powf(0.73)*(0.86+0.19*t)
}
pub fn inside(p:P)->bool{p[1]>=0.&&p[1]<=LENGTH&&p[0].abs()<=width(p[1])+1e-10}
pub fn sub(a:P,b:P)->P{[a[0]-b[0],a[1]-b[1]]}
pub fn add(a:P,b:P)->P{[a[0]+b[0],a[1]+b[1]]}
pub fn mul(a:P,k:f64)->P{[a[0]*k,a[1]*k]}
pub fn norm(a:P)->f64{a[0].hypot(a[1])}
pub fn cross(a:P,b:P)->f64{a[0]*b[1]-a[1]*b[0]}
#[derive(Clone,Copy,Debug)]
pub struct Node{pub p:P,pub parent:Option<usize>}
#[derive(Clone,Debug)]
pub struct Graph{pub nodes:Vec<Node>}
impl Graph{
 pub fn new(p:P)->Self{Self{nodes:vec![Node{p,parent:None}]}}
 pub fn length(&self)->f64{self.nodes.iter().filter_map(|n|n.parent.map(|j|norm(sub(n.p,self.nodes[j].p)))).sum()}
 pub fn append(&mut self,parent:usize,p:P)->Option<usize>{
    if !inside(p)||self.nodes.len()>=5000||norm(sub(p,self.nodes[parent].p))<1e-6{return None}
    let from=self.nodes[parent].p;
    for (i,n) in self.nodes.iter().enumerate(){
       if i!=parent&&norm(sub(n.p,p))<STEP*0.29{return None}
       if let Some(j)=n.parent{
          if i==parent||j==parent{continue}
          if crosses(from,p,self.nodes[j].p,n.p){return None}
       }
    }
    let id=self.nodes.len();self.nodes.push(Node{p,parent:Some(parent)});Some(id)
 }
 pub fn distance(&self,p:P)->f64 {
    self.nodes.iter().filter_map(|n|n.parent.map(|j|segment_distance(p,self.nodes[j].p,n.p))).fold(f64::INFINITY,f64::min)
 }
 pub fn descendants(&self)->Vec<usize>{
    let mut children=vec![0;self.nodes.len()];
    for n in &self.nodes[1..]{children[n.parent.unwrap()]+=1;}
    let mut tips=children.iter().map(|c|usize::from(*c==0)).collect::<Vec<_>>();
    for i in (1..self.nodes.len()).rev(){tips[self.nodes[i].parent.unwrap()]+=tips[i];}
    tips
 }
 pub fn truncate_length(&mut self,target:f64){
    let mut sum=0.;
    for i in 1..self.nodes.len(){
        let parent=self.nodes[i].parent.unwrap();
        let edge=sub(self.nodes[i].p,self.nodes[parent].p);
        let l=norm(edge);
        if sum+l>=target{
           // Remove the residual if too small to render stably.
           let residual=target-sum;
           if residual>1e-5{self.nodes[i].p=add(self.nodes[parent].p,mul(edge,residual/l));self.nodes.truncate(i+1);}
           else{self.nodes.truncate(i)}
           break
        }
        sum+=l;
    }
 }
}
pub fn crosses(a:P,b:P,c:P,d:P)->bool{
   let ab=sub(b,a);let cd=sub(d,c);
   let x=cross(ab,sub(c,a));let y=cross(ab,sub(d,a));
   let z=cross(cd,sub(a,c));let w=cross(cd,sub(b,c));
   x*y< -1e-14&&z*w< -1e-14
}
pub fn segment_distance(p:P,a:P,b:P)->f64{
   let v=sub(b,a);let d=v[0]*v[0]+v[1]*v[1];
   if d<1e-18{return norm(sub(p,a))}
   let q=sub(p,a);let t=((v[0]*q[0]+v[1]*q[1])/d).clamp(0.,1.);
   norm(sub(p,add(a,mul(v,t))))
}
pub fn line(g:&mut Graph,start:usize,to:P)->Vec<usize>{
   let a=g.nodes[start].p;
   let delta=sub(to,a);let n=(norm(delta)/STEP).ceil().max(1.)as usize;
   let mut prev=start;let mut ids=vec![start];
   for k in 1..=n{
      let p=add(a,mul(delta,k as f64/n as f64));
      if let Some(i)=g.append(prev,p){ids.push(i);prev=i;}else{break}
   }
   ids
}
pub fn grow(mut graph:Graph,sources:&[P],influence:f64,kill:f64,max_rounds:usize,max_length:f64)->(Graph,usize){
 let mut remaining=sources.to_vec();
 let mut rounds=0;
 for round in 0..max_rounds{
   let n=graph.nodes.len();
   let mut sum=vec![[0.;2];n];let mut used=vec![0usize;n];
   let mut keep=Vec::new();
   for p in remaining{
      let(mut best,mut r)=(0,f64::INFINITY);
      for (i,node) in graph.nodes.iter().enumerate(){let d=norm(sub(p,node.p));if d<r{best=i;r=d;}}
      if r<=kill{continue}
      keep.push(p);
      if r<=influence{
        sum[best]=add(sum[best],mul(sub(p,graph.nodes[best].p),1./r));used[best]+=1;
      }
   }
   remaining=keep;
   if remaining.is_empty(){break}
   let mut new=0;
   let mut length=graph.length();
   for i in 0..n{
     if used[i]==0{continue}
     let v=sum[i];let r=norm(v);
     if r<1e-8{continue}
     let p=add(graph.nodes[i].p,mul(v,STEP/r));
     if graph.append(i,p).is_some(){new+=1;length+=STEP;}
     if length>=max_length{break}
   }
   rounds=round+1;
   if new==0||length>=max_length{break}
 }
 (graph,rounds)
}
pub struct Rng(pub u64);
impl Rng{
 pub fn unit(&mut self)->f64{self.0=self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((self.0>>32)as u32)as f64/4294967296.}
 pub fn leaf(&mut self)->P{
    loop{let p=[(self.unit()-0.5)*0.96,0.005+1.49*self.unit()];if inside(p){return p}}
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn primitives(){
   assert!((segment_distance([0.2,0.2],[0.,0.],[0.4,0.])-0.2).abs()<1e-12);
   assert!(crosses([0.,0.],[1.,1.],[1.,0.],[0.,1.]));
   assert!(!crosses([0.,0.],[1.,1.],[1.,1.],[0.,1.]));
 }
 #[test]fn growth_and_budget(){
   let mut g=Graph::new([0.,0.07]);line(&mut g,0,[0.,0.7]);
   let before=g.length();let sources=[[0.18,0.5],[-0.18,0.45],[0.13,0.7]];
   let (mut a,_)=grow(g,&sources,0.4,0.025,40,2.);
   assert!(a.length()>before+0.2);
   assert!(sources.iter().all(|p|a.distance(*p)<0.04));
   let cap=a.length()-0.1;a.truncate_length(cap);
   assert!((a.length()-cap).abs()<1e-5);
   assert!(a.nodes.iter().enumerate().all(|(i,n)|inside(n.p)&&n.parent.map_or(i==0,|j|j<i)));
 }
}
