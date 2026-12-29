//! Standalone botanical art witness, not production or game code.
#[path="../src/art_leaf_growth.rs"]mod art_leaf_growth;
use art_leaf_growth::{P,Graph,Rng,line,grow,width,inside,STEP,LENGTH};
use std::io::{Write,BufWriter};
use std::time::Instant;
fn scaffold()->(Graph,Vec<(f64,Vec<usize>)>){
 let mut g=Graph::new([0.,0.015]);
 let trunk=line(&mut g,0,[0.,1.485]);
 let mut ribs=Vec::new();
 for level in 0..8{
   let y=0.16+0.145*level as f64;
   let p=*trunk.iter().min_by(|a,b|(g.nodes[**a].p[1]-y).abs().total_cmp(&(g.nodes[**b].p[1]-y).abs())).unwrap();
   for sign in [-1.,1.]{
      // Shared regularly spaced pinnate primary veins, curved through a
      // midpoint then ending short of the lamina edge.
      let yy=(y+0.14).min(1.44);
      let xx=sign*width(yy)*0.80;
      let first=line(&mut g,p,[xx*0.54,y+0.045]);
      if first.len()<2{continue}
      let second=line(&mut g,*first.last().unwrap(),[xx,yy]);
      let mut path=first;path.extend(second.into_iter().skip(1));
      ribs.push((sign,path));
   }
 }
 (g,ribs)
}
fn uniform_template(mut g:Graph,ribs:&[(f64,Vec<usize>)],limit:f64)->Graph{
 // Fixed regular branching schedule, independent of attractor locations.
 // Alternate sides/levels, then add tertiary branches from branch tips.
 let mut branches=Vec::new();
 for frac in [0.24,0.48,0.72,0.90]{
   for (sign,path) in ribs{
     let i=path[((path.len()-1)as f64*frac).round()as usize];
     let p=g.nodes[i].p;
     for side in [-1.,1.]{
        let y=(p[1]+side*(0.064+0.035*(1.-frac))).clamp(0.02,1.48);
        let x=sign*(p[0].abs()+0.08+0.035*(1.-frac)).min(width(y)*0.94);
        let end=[x,y];
        if inside(end){let ids=line(&mut g,i,end);if ids.len()>2{branches.push((*sign,ids));}}
        if g.length()>=limit{return g}
     }
   }
 }
 for frac in [0.5,0.82]{
   for (sign,path) in &branches{
      let i=path[((path.len()-1)as f64*frac).round()as usize];
      let p=g.nodes[i].p;
      for dy in [0.035,-0.035]{
        let y=(p[1]+dy).clamp(0.02,1.48);let x=sign*(p[0].abs()+0.045).min(width(y)*0.96);
        line(&mut g,i,[x,y]);if g.length()>=limit{return g}
      }
   }
 }
 g
}
fn save(path:&str,g:&Graph){
 let tips=g.descendants();let mut f=BufWriter::new(std::fs::File::create(path).unwrap());
 writeln!(f,"id,parent,x,y,radius").unwrap();
 for (i,n) in g.nodes.iter().enumerate(){
    // All variants use the same descendant-tip weighting rule and root
    // caliber. A visual heuristic, not vascular flow or Murray-law proof.
    let radius=0.00065+0.010*(tips[i]as f64/tips[0]as f64).powf(0.44);
    writeln!(f,"{i},{},{:.9},{:.9},{:.9}",n.parent.map(|p|p as i32).unwrap_or(-1),n.p[0],n.p[1],radius).unwrap();
 }
}
fn metrics(g:&Graph,held:&[P],sources:&[P])->(f64,f64,f64,f64,usize,usize){
 let mut d=held.iter().map(|p|g.distance(*p)).collect::<Vec<_>>();d.sort_by(f64::total_cmp);
 let mean=d.iter().sum::<f64>()/d.len()as f64;
 let p95=d[(d.len()*95)/100];
 let coverage=d.iter().filter(|x|**x<=0.035).count()as f64/d.len()as f64;
 let killed=sources.iter().filter(|p|g.distance(**p)<=0.03).count()as f64/sources.len()as f64;
 let mut children=vec![0;g.nodes.len()];
 for (i,node) in g.nodes.iter().enumerate(){assert!(inside(node.p));if let Some(j)=node.parent{assert!(j<i);children[j]+=1;}else{assert_eq!(i,0)}}
 let tips=children.iter().filter(|x|**x==0).count();
 let branches=children.iter().filter(|x|**x>=2).count();
 for i in 1..g.nodes.len(){for j in 1..i{
   let a=g.nodes[i].parent.unwrap();let b=g.nodes[j].parent.unwrap();
   if a==j||b==i||a==b{continue}
   assert!(!art_leaf_growth::crosses(g.nodes[a].p,g.nodes[i].p,g.nodes[b].p,g.nodes[j].p));
 }}
 (mean,p95,coverage,killed,tips,branches)
}
fn main(){
 let prefix=std::env::args().nth(1).expect("output prefix");
 let start=Instant::now();let(g,ribs)=scaffold();
 let mut rng=Rng(8271);let mut sources=Vec::<P>::new();
 // Deterministic rejection-sampled minimum spacing; independent held-out
 // evaluation points do not reuse these attractors.
 for _ in 0..80000{
    let p=rng.leaf();if sources.iter().all(|q|art_leaf_growth::norm(art_leaf_growth::sub(p,*q))>=0.039){sources.push(p)}
    if sources.len()>=380{break}
 }
 let mut h=Rng(99173);let held=(0..4096).map(|_|h.leaf()).collect::<Vec<_>>();
 let s=Instant::now();
 let (mut grown,rounds)=grow(g.clone(),&sources,0.20,0.029,60,20.);
 let grow_s=s.elapsed().as_secs_f64();
 let s=Instant::now();let mut baseline=uniform_template(g.clone(),&ribs,grown.length());let base_s=s.elapsed().as_secs_f64();
 let cap=baseline.length().min(grown.length());
 baseline.truncate_length(cap);grown.truncate_length(cap);
 let mut csv=String::from("method,nodes,edges,length,tips,branches,mean_dist,p95_dist,coverage_0.035,attractor_segment_proximity_0.03,seconds\n");
 for (name,graph,time) in [("uniform",&baseline,base_s),("attracted",&grown,grow_s)]{
   let(m,p,c,k,t,b)=metrics(graph,&held,&sources);
   let line=format!("{name},{},{},{},{t},{b},{m},{p},{c},{k},{time}\n",graph.nodes.len(),graph.nodes.len()-1,graph.length());
   print!("{line}");csv+=&line;save(&format!("{prefix}-{name}.csv"),graph);
 }
 let coords=|p:&[P]|{p.iter().map(|x|format!("{:.9},{:.9}\n",x[0],x[1])).collect::<String>()};
 std::fs::write(format!("{prefix}-sources.csv"),format!("x,y\n{}",coords(&sources))).unwrap();
 std::fs::write(format!("{prefix}-heldout.csv"),format!("x,y\n{}",coords(&held))).unwrap();
 let mut outline=String::from("x,y\n");
 for j in 0..=200{let y=LENGTH*j as f64/200.;outline+=&format!("{},{}\n",width(y),y)}
 for j in (0..=200).rev(){let y=LENGTH*j as f64/200.;outline+=&format!("{},{}\n",-width(y),y)}
 std::fs::write(format!("{prefix}-outline.csv"),outline).unwrap();
 std::fs::write(format!("{prefix}-metrics.csv"),csv).unwrap();
 println!("shared_scaffold_nodes={} attractors={} heldout={} growth_rounds={} equal_length_cap={cap:.6} step={STEP} wall_s={:.3}",g.nodes.len(),sources.len(),held.len(),rounds,start.elapsed().as_secs_f64());
}
