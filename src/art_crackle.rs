//! Offline neutral ceramic-art crack patterns. Hierarchical convex domain
//! subdivision is a geometric analogy to sequential fracture, not an
//! elastic fracture or shrinkage simulation.
pub type P=[f64;2];
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Crack {pub a:P,pub b:P,pub generation:u16}
#[derive(Clone,Debug)]
pub struct Pattern {pub cells:Vec<Vec<P>>,pub cracks:Vec<Crack>}
fn sub(a:P,b:P)->P{[a[0]-b[0],a[1]-b[1]]}
fn dot(a:P,b:P)->f64{a[0]*b[0]+a[1]*b[1]}
fn cross(a:P,b:P)->f64{a[0]*b[1]-a[1]*b[0]}
fn len(a:P)->f64{dot(a,a).sqrt()}
fn lerp(a:P,b:P,t:f64)->P{[a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t]}
fn rect()->Vec<P>{vec![[0.,0.],[1.,0.],[1.,1.],[0.,1.]]}
pub fn area(poly:&[P])->f64{
    poly.iter().zip(poly.iter().cycle().skip(1)).map(|(&a,&b)|cross(a,b)).sum::<f64>().abs()*0.5
}
fn clip(poly:&[P],n:P,k:f64,sign:f64)->Vec<P>{
    let mut out=Vec::new();
    for (&a,&b) in poly.iter().zip(poly.iter().cycle().skip(1)){
        let da=sign*(dot(a,n)-k);let db=sign*(dot(b,n)-k);
        if da<=1e-12{out.push(a);}
        if (da>1e-12)!=(db>1e-12){out.push(lerp(a,b,da/(da-db)));}
    }
    out
}
fn random(seed:&mut u64)->f64{
    *seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*seed>>32)as u32)as f64/(u32::MAX as f64+1.)
}
fn boundary(p:P)->bool{p.iter().any(|v|*v<1e-8||*v>1.-1e-8)}
fn on_outer_edge(a:P,b:P)->bool{(0..2).any(|i|(a[i]<1e-8&&b[i]<1e-8)||(a[i]>1.-1e-8&&b[i]>1.-1e-8))}
pub fn distance(p:P,c:Crack)->f64{
    let d=sub(c.b,c.a);let t=(dot(sub(p,c.a),d)/dot(d,d)).clamp(0.,1.);
    len(sub(p,lerp(c.a,c.b,t)))
}
/// Split the largest convex cell. Crack orientation tends toward
/// perpendicular to a long boundary, with bounded stochastic perturbation.
/// Every new segment terminates at existing boundaries; no line overshoot.
/// Bounded deterministic output, unit square; 4..=128 domains.
pub fn hierarchical(mut seed:u64,count:usize)->Option<Pattern>{
    if !(4..=128).contains(&count){return None;}
    let mut cells=vec![rect()];
    let mut cracks=Vec::with_capacity(count-1);
    while cells.len()<count{
        let index=cells.iter().enumerate().max_by(|a,b|area(a.1).total_cmp(&area(b.1)))?.0;
        let poly=cells.swap_remove(index);
        let center=poly.iter().fold([0.;2],|a,p|[a[0]+p[0]/poly.len()as f64,a[1]+p[1]/poly.len()as f64]);
        // The crack is normal to a selected edge, so its line-normal is
        // parallel to that edge. Long-edge weighting favours compact cells.
        let edges=poly.iter().zip(poly.iter().cycle().skip(1)).map(|(&a,&b)|(sub(b,a),len(sub(b,a)))).collect::<Vec<_>>();
        let total=edges.iter().map(|(_,l)|l*l).sum::<f64>();
        let mut sample=random(&mut seed)*total;let mut chosen=edges[0].0;
        for &(e,l) in &edges{sample-=l*l;if sample<=0.{chosen=e;break;}}
        let theta=chosen[1].atan2(chosen[0])+(random(&mut seed)-0.5)*0.50;
        let n=[theta.cos(),theta.sin()];
        let (lo,hi)=poly.iter().map(|&p|dot(p,n)).fold((f64::INFINITY,f64::NEG_INFINITY),|(a,b),x|(a.min(x),b.max(x)));
        let mut k=dot(center,n)+(random(&mut seed)-0.5)*(hi-lo)*0.26;
        k=k.clamp(lo+0.24*(hi-lo),hi-0.24*(hi-lo));
        let mut left=clip(&poly,n,k,1.);let mut right=clip(&poly,n,k,-1.);
        // Reject very small slivers and retry the centred cut once.
        let old=area(&poly);
        if area(&left)<old*0.15||area(&right)<old*0.15{
            k=(lo+hi)*0.5;left=clip(&poly,n,k,1.);right=clip(&poly,n,k,-1.);
        }
        if left.len()<3||right.len()<3||area(&left)<1e-8||area(&right)<1e-8{return None;}
        let pts=left.iter().filter(|&&p|(dot(p,n)-k).abs()<1e-8).copied().collect::<Vec<_>>();
        let (a,b)=pts.iter().flat_map(|&a|pts.iter().map(move|&b|(a,b))).max_by(|&(a,b),&(c,d)|len(sub(a,b)).total_cmp(&len(sub(c,d))))?;
        if len(sub(a,b))<1e-8{return None;}
        cracks.push(Crack{a,b,generation:cracks.len()as u16});
        cells.push(left);cells.push(right);
    }
    Some(Pattern{cells,cracks})
}
/// Simultaneous nearest-site partition comparator: same number of domains,
/// stratified seeded sites, shared edges deduplicated.
pub fn voronoi(mut seed:u64,count:usize)->Option<Pattern>{
    if !(4..=128).contains(&count){return None;}
    let side=(count as f64).sqrt().ceil()as usize;
    let mut sites=Vec::new();
    for i in 0..count{
        sites.push([(i%side)as f64+(0.18+0.64*random(&mut seed)),(i/side)as f64+(0.18+0.64*random(&mut seed))]);
    }
    for p in &mut sites{p[0]/=side as f64;p[1]/=side as f64;}
    let mut cells=Vec::new();let mut cracks:Vec<Crack>=Vec::new();
    for (i,&a) in sites.iter().enumerate(){
        let mut poly=rect();
        for (j,&b) in sites.iter().enumerate(){
            if i==j{continue;}
            let n=sub(b,a);let k=(dot(b,b)-dot(a,a))*0.5;
            poly=clip(&poly,n,k,1.);
            if poly.is_empty(){break;}
        }
        if poly.len()<3{return None;}
        for (&a,&b) in poly.iter().zip(poly.iter().cycle().skip(1)){
            if on_outer_edge(a,b)||len(sub(a,b))<1e-8{continue;}
            let duplicate=cracks.iter().any(|c|(len(sub(a,c.a))<1e-7&&len(sub(b,c.b))<1e-7)||(len(sub(a,c.b))<1e-7&&len(sub(b,c.a))<1e-7));
            if !duplicate{cracks.push(Crack{a,b,generation:0});}
        }
        cells.push(poly);
    }
    Some(Pattern{cells,cracks})
}
/// Interior sequential endpoints and angle with the older intersected line.
pub fn junction_angles(p:&Pattern)->Vec<f64>{
    let mut angles=Vec::new();
    for (i,c) in p.cracks.iter().enumerate(){
        for at in [c.a,c.b]{
            if boundary(at){continue;}
            if let Some(parent)=p.cracks[..i].iter().find(|&&old|distance(at,old)<1e-7){
                let u=sub(c.b,c.a);let v=sub(parent.b,parent.a);
                let cos=(dot(u,v)/(len(u)*len(v))).abs().clamp(0.,1.);
                angles.push(cos.acos().to_degrees());
            }
        }
    }
    angles
}
/// Bake crack depth in [0,1] using a bounded smooth Gaussian profile.
/// Width is specified in normalized square units. This has no material
/// calibration. Optional earlier/wider cracks illustrate hierarchy.
pub fn depth(p:&Pattern,n:usize,width:f64,age:bool)->Option<Vec<f32>>{
    if !(32..=1024).contains(&n)||!width.is_finite()||!(0.0003..=0.02).contains(&width)||p.cracks.is_empty()||p.cracks.len()>512||p.cracks.iter().any(|c|c.a.iter().chain(&c.b).any(|v|!(0.0..=1.0).contains(v))||len(sub(c.a,c.b))<1e-9){return None;}
    let mut result=vec![0f32;n*n];
    // Rasterize only the finite support of each segment rather than testing
    // every crack for every texel. Full distance stays analytic locally.
    for c in &p.cracks{
        let f=if age{1.45-0.70*c.generation as f64/(p.cracks.len()-1).max(1)as f64}else{1.};
        let w=width*f;let pad=4.*w;
        let x0=((c.a[0].min(c.b[0])-pad)*n as f64).floor().max(0.)as usize;
        let x1=((c.a[0].max(c.b[0])+pad)*n as f64).ceil().min(n as f64)as usize;
        let y0=((c.a[1].min(c.b[1])-pad)*n as f64).floor().max(0.)as usize;
        let y1=((c.a[1].max(c.b[1])+pad)*n as f64).ceil().min(n as f64)as usize;
        for y in y0..y1{for x in x0..x1{
            let q=[(x as f64+0.5)/n as f64,(y as f64+0.5)/n as f64];
            let d=distance(q,*c)/w;
            if d<=4.{let h=(-0.5*d*d).exp()as f32;result[y*n+x]=result[y*n+x].max(h);}
        }}
    }
    Some(result)
}
/// Boundary-fixed smooth coordinate distortion of a baked map. The
/// displacement has a conservative infinity-norm derivative bound <0.75
/// for these two sine modes and envelope, so the continuous mapping is
/// injective. Resampling is bilinear; not a fracture physics simulation.
pub fn warp_uv(p:P)->P{
    let [x,y]=p;
    let e=16.*x*(1.-x)*y*(1.-y);
    let tau=std::f64::consts::TAU;
    [x+e*(0.016*(tau*(1.4*x+2.1*y)+0.5).sin()+0.004*(tau*(3.*x-2.*y)).sin()),
     y+e*(0.016*(tau*(-2.1*x+1.4*y)+1.2).sin()+0.004*(tau*(2.*x+3.*y)).sin())]
}
pub fn warp_depth(src:&[f32],n:usize)->Option<Vec<f32>>{
    if !(32..=1024).contains(&n)||src.len()!=n*n||!src.iter().all(|v|(0.0..=1.0).contains(v)){return None;}
    let mut out=Vec::with_capacity(n*n);
    let sample=|x:isize,y:isize|src[y.clamp(0,n as isize-1)as usize*n+x.clamp(0,n as isize-1)as usize];
    for y in 0..n{for x in 0..n{
        let q=warp_uv([(x as f64+0.5)/n as f64,(y as f64+0.5)/n as f64]);
        let a=q[0]*n as f64-0.5;let b=q[1]*n as f64-0.5;
        let i=a.floor()as isize;let j=b.floor()as isize;
        let f=(a-i as f64)as f32;let g=(b-j as f64)as f32;
        let t=sample(i,j)*(1.-f)+sample(i+1,j)*f;
        let u=sample(i,j+1)*(1.-f)+sample(i+1,j+1)*f;
        out.push(t*(1.-g)+u*g);
    }}
    Some(out)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn area_and_repeatability(){
        for seed in 0..20{
            for count in [9,36,81]{
                let a=hierarchical(seed,count).unwrap();let b=hierarchical(seed,count).unwrap();
                assert_eq!(a.cracks,b.cracks);
                assert_eq!(a.cells.len(),count);assert_eq!(a.cracks.len(),count-1);
                assert!((a.cells.iter().map(|x|area(x)).sum::<f64>()-1.).abs()<1e-10);
                assert!(a.cells.iter().all(|x|area(x)>0.));
                let angles=junction_angles(&a);
                assert!(angles.len()>count/2);
                // Intersections of any later/earlier segment can only touch
                // boundaries; they cannot cross strictly inside both.
                for (i,c) in a.cracks.iter().enumerate(){for d in &a.cracks[..i]{
                    let u=sub(c.b,c.a);let v=sub(d.b,d.a);let denom=cross(u,v);
                    if denom.abs()>1e-10{let w=sub(d.a,c.a);let t=cross(w,v)/denom;let s=cross(w,u)/denom;
                        assert!(!(t>1e-7&&t<1.-1e-7&&s>1e-7&&s<1.-1e-7));
                    }
                }}
            }
        }
    }
    #[test]fn sparse_bake_equivalent(){
        let a=hierarchical(14,36).unwrap();let v=voronoi(14,36).unwrap();
        assert!((v.cells.iter().map(|p|area(p)).sum::<f64>()-1.).abs()<1e-10);
        let d=depth(&a,64,0.004,false).unwrap();
        for y in 0..64{for x in 0..64{
            let q=[(x as f64+0.5)/64.,(y as f64+0.5)/64.];
            let expected=a.cracks.iter().map(|c|distance(q,*c)/0.004).filter(|d|*d<=4.).map(|d|(-0.5*d*d).exp()).fold(0.,f64::max);
            assert!((d[y*64+x]as f64-expected).abs()<1e-7);
        }}
        assert!(depth(&a,0,0.004,false).is_none());
        let mut invalid=a.clone();invalid.cracks[0].a=[f64::NAN,0.];assert!(depth(&invalid,64,0.004,false).is_none());
        let warped=warp_depth(&d,64).unwrap();
        assert!(warped.iter().all(|v|(0.0..=1.0).contains(v)));
        for j in 0..=100 {let t=j as f64/100.;
            for p in [[0.,t],[1.,t],[t,0.],[t,1.]]{assert_eq!(warp_uv(p),p);}
        }
        for y in 1..100 {for x in 1..100 {
            let p=[x as f64/100.,y as f64/100.];
            let q=warp_uv(p);let px=warp_uv([p[0]+0.0001,p[1]]);let py=warp_uv([p[0],p[1]+0.0001]);
            assert!(cross(sub(px,q),sub(py,q))>0.);
        }}

    }
}
