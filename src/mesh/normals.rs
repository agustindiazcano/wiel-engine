//! Opt-in offline smooth normal estimation for indexed art meshes.
//! Preserves explicit vertex splits, geometry, indices, material and metadata.
//! It does not detect hard edges or weld seams. Rejects malformed topology.
use glam::DVec3;
use crate::types::{MeshData,Vertex};
#[derive(Clone,Copy,Debug)]
pub enum Method{Uniform,Area,Angle,Max}
/// Estimate unit normals from consistently wound indexed triangles.
/// Corner weighting: equal, face area, corner angle, or Nelson Max
/// sin(angle)/(edge1_length*edge2_length). Relative degeneracy threshold
/// is dimensionless; all calculations in f64. No adjacency allocations.
pub fn estimate(positions:&[[f32;3]],indices:&[u16],method:Method)->Option<Vec<DVec3>>{
    if positions.is_empty()||positions.len()>u16::MAX as usize+1||indices.is_empty()||
       indices.len()%3!=0||positions.iter().flatten().any(|v|!v.is_finite()){return None;}
    let p=positions.iter().map(|x|DVec3::new(x[0]as f64,x[1]as f64,x[2]as f64)).collect::<Vec<_>>();
    let mut sum=vec![DVec3::ZERO;p.len()];
    for tri in indices.chunks_exact(3){
        let ids=[tri[0]as usize,tri[1]as usize,tri[2]as usize];
        if ids.iter().any(|&i|i>=p.len())||ids[0]==ids[1]||ids[1]==ids[2]||ids[2]==ids[0]{return None;}
        let q=ids.map(|i|p[i]);
        for i in 0..3{
            let a=q[(i+1)%3]-q[i];let b=q[(i+2)%3]-q[i];
            let a2=a.length_squared();let b2=b.length_squared();
            let cross=a.cross(b);let c=cross.length();let ab=(a2*b2).sqrt();
            if !c.is_finite()||ab<=0.||c/ab<=1e-12{return None;}
            // Cross product already incorporates twice face area.
            let value=match method{
                Method::Uniform=>cross/c,
                Method::Area=>cross,
                Method::Angle=>cross/c*c.atan2(a.dot(b)),
                Method::Max=>cross/(a2*b2),
            };
            sum[ids[i]]+=value;
        }
    }
    sum.into_iter().map(|n|{
        let l=n.length();if l.is_finite()&&l>0.{Some(n/l)}else{None}
    }).collect()
}
/// Update only three signed-normal bytes after successful validation;
/// input is immutable and all other packed bytes and indices remain intact.
pub fn repack(mesh:&MeshData,method:Method)->Option<Vec<Vertex>>{
    let positions=mesh.vertices.iter().map(|v|v.position).collect::<Vec<_>>();
    let normals=estimate(&positions,&mesh.indices,method)?;
    Some(mesh.vertices.iter().zip(normals).map(|(v,n)|{
        let mut out=*v;
        for (i,x) in n.to_array().into_iter().enumerate(){out.normal[i]=(x.clamp(-1.,1.)*127.).round() as i8;}
        out
    }).collect())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn planar_and_split_seam(){
        // Two perpendicular planes explicitly split along hard edge.
        let p=[[0.,0.,0.],[1.,0.,0.],[1.,1.,0.],[0.,1.,0.],[0.,0.,0.],[1.,0.,0.],[1.,0.,1.],[0.,0.,1.]];
        let i=[0,1,2,0,2,3,4,7,6,4,6,5];
        for m in [Method::Uniform,Method::Area,Method::Angle,Method::Max]{
            let n=estimate(&p,&i,m).unwrap();
            assert_eq!(n[..4],[DVec3::Z;4]);assert_eq!(n[4..],[DVec3::Y;4]);
            let mesh=MeshData{vertices:p.iter().map(|&x|Vertex::pack_full(x,[1.,0.,0.],[0.2,0.3,0.4],42,4)).collect(),indices:i.to_vec()};
            let v=repack(&mesh,m).unwrap();
            for (a,b) in mesh.vertices.iter().zip(v){assert_eq!(a.position,b.position);assert_eq!(a.color,b.color);assert_eq!(a.normal[3],b.normal[3]);}
        }
    }
    #[test]fn invalid_mesh_rejected(){
        let p=[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[0.,0.,1.]];
        assert!(estimate(&p,&[0,1,2],Method::Max).is_none()); // orphan vertex
        assert!(estimate(&p,&[0,1,4],Method::Max).is_none());
        assert!(estimate(&p,&[0,1,1,0,1,3],Method::Max).is_none());
        assert!(estimate(&p,&[0,1,2,0],Method::Max).is_none());
        assert!(estimate(&[[f32::NAN,0.,0.],[1.,0.,0.],[0.,1.,0.]],&[0,1,2],Method::Max).is_none());
    }
}
