//! Standalone neutral curved sculpture surfaces. Only packed vertex normals
//! vary; position, index, material, camera and lighting are fixed.
use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Vec3,DVec3};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::{optimize,MeshTraits,MeshKind};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::mesh::normals::{estimate,repack,Method};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_PLAIN,MeshData,Vertex};
const RINGS:usize=12;const SIDES:usize=26;
fn sculpture(scale:Vec3)->(MeshData,Vec<DVec3>){
    // Irregular angular spacing intentionally models nonuniform scan/LOD
    // tessellation. Alternating quad diagonals and unique polar vertices.
    let mut dirs=vec![Vec3::Y];let mut weights=Vec::new();
    for i in 0..SIDES {weights.push(0.29+1.42*((i as f32*2.13).sin()*0.5+0.5));}
    let total=weights.iter().sum::<f32>();
    for i in 1..=RINGS{
        let t=i as f32/(RINGS+1)as f32;
        let theta=std::f32::consts::PI*(t+0.020*(t*std::f32::consts::TAU*2.).sin());
        let mut phi=0.;
        for w in &weights{
            let p=phi+0.045*(i as f32*1.7).sin();
            dirs.push(Vec3::new(theta.sin()*p.cos(),theta.cos(),theta.sin()*p.sin()));
            phi+=std::f32::consts::TAU*w/total;
        }
    }
    dirs.push(-Vec3::Y);
    let mut idx=Vec::new();
    let mut tri=|a:usize,b:usize,c:usize|{
        let pa=dirs[a];let pb=dirs[b];let pc=dirs[c];
        if (pb-pa).cross(pc-pa).dot(pa)>0.{idx.extend([a as u16,b as u16,c as u16])}
        else{idx.extend([a as u16,c as u16,b as u16])}
    };
    for j in 0..SIDES {
        let k=(j+1)%SIDES;
        tri(0,1+j,1+k);
        for i in 0..RINGS-1 {
            let a=1+i*SIDES+j;let b=1+i*SIDES+k;let c=a+SIDES;let d=b+SIDES;
            if (i+j)%2==0 {tri(a,c,d);tri(a,d,b);}else{tri(a,c,b);tri(b,c,d);}
        }
        tri(dirs.len()-1,1+(RINGS-1)*SIDES+j,1+(RINGS-1)*SIDES+k);
    }
    let analytic=dirs.iter().map(|d|{let n=(*d/scale).normalize();DVec3::new(n.x as f64,n.y as f64,n.z as f64).normalize()}).collect::<Vec<_>>();
    let vertices=dirs.iter().zip(&analytic).map(|(d,n)|Vertex::pack_full((*d*scale).to_array(),n.as_vec3().to_array(),[0.23,0.32,0.38],0,MAT_PLAIN)).collect();
    (MeshData{vertices,indices:idx},analytic)
}
fn error(a:&[DVec3],b:&[DVec3])->(f64,f64,f64){
    let mut e=a.iter().zip(b).map(|(a,b)|a.dot(*b).clamp(-1.,1.).acos().to_degrees()).collect::<Vec<_>>();
    e.sort_by(f64::total_cmp);
    (e.iter().sum::<f64>()/e.len()as f64,e[(e.len()*95/100).min(e.len()-1)],*e.last().unwrap())
}
fn main(){
 let mode=std::env::args().nth(1).expect("uniform|area|angle|max|analytic");let out=std::env::args().nth(2).expect("prefix");
 let method=match mode.as_str(){"uniform"=>Some(Method::Uniform),"area"=>Some(Method::Area),"angle"=>Some(Method::Angle),"max"=>Some(Method::Max),"analytic"=>None,_=>panic!("invalid mode")};
 let mut csv=String::from("shape,vertex,x,y,z,analytic_x,analytic_y,analytic_z,estimated_x,estimated_y,estimated_z,packed_x,packed_y,packed_z\n");
 let mut shapes=Vec::new();
 for (name,scale) in [("sphere",Vec3::splat(0.71)),("ellipsoid",v3(0.65,0.94,0.51))]{
    let (mut mesh,analytic)=sculpture(scale);
    let p=mesh.vertices.iter().map(|v|v.position).collect::<Vec<_>>();
    let n=if let Some(m)=method{let n=estimate(&p,&mesh.indices,m).unwrap();mesh.vertices=repack(&mesh,m).unwrap();n}else{analytic.clone()};
    let packed=mesh.vertices.iter().map(|v|DVec3::new(v.normal[0]as f64,v.normal[1]as f64,v.normal[2]as f64).normalize()).collect::<Vec<_>>();
    println!("{name} mode={mode} vertices={} indices={} error_raw={:?} error_packed={:?}",p.len(),mesh.indices.len(),error(&n,&analytic),error(&packed,&analytic));
    for i in 0..p.len(){let a=analytic[i];let b=n[i];let c=packed[i];csv.push_str(&format!("{name},{i},{},{},{},{},{},{},{},{},{},{},{},{}\n",p[i][0],p[i][1],p[i][2],a.x,a.y,a.z,b.x,b.y,b.z,c.x,c.y,c.z));}
    shapes.push(optimize(mesh,MeshTraits{kind:MeshKind::Full,organic:true,..MeshTraits::default()}));
 }
 std::fs::write(format!("{out}-normals.csv"),csv).unwrap();
 let mut ground=MeshBuilder::new(MAT_PLAIN);ground.bx(Vec3::new(0.,-0.09,0.),Vec3::new(4.4,0.14,2.),[0.065,0.073,0.084]);
 shapes.push(optimize(ground.finish_raw(),MeshTraits::default()));
 let content=Content{meshes:&shapes,rigs:&[],creatures:&[],characters:&[]};
 let mut renderer=pollster::block_on(Renderer::new(None,&content,&Options{size:(960,540),..Options::default()}));
 println!("CPU mesh payload bytes before GPU packing: vertex={}, index={}",content.meshes.iter().map(|m|m.vertices.len()*std::mem::size_of::<wiel_engine::types::Vertex>()).sum::<usize>(),content.meshes.iter().map(|m|m.indices.len()*std::mem::size_of::<u16>()).sum::<usize>());
 let mut camera=TacticalCamera::new(960./540.);
 for (name,eye,target,sun) in [("front",v3(0.,1.7,4.6),v3(0.,0.78,0.),v3(-0.50,0.58,0.65)),("grazing",v3(0.35,1.6,4.15),v3(0.,0.82,0.),v3(0.72,0.33,0.45))]{
    camera.target=target;camera.cinematic=Some((eye,target));
    let look=SceneLook{lighting:Lighting{sun_dir:sun.normalize(),sun_color:[1.35,1.28,1.20],ambient:0.32,sky_color:[0.38,0.47,0.58],ground_color:[0.12,0.13,0.14],fog_color:[0.04,0.055,0.06],fog_start:20.,fog_end:60.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
    for _ in 0..2 {
      let _=renderer.acquire();
      renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
      for (id,at,rad) in [(0,v3(-0.92,0.69,0.),0.73),(1,v3(0.92,0.92,0.),1.),(2,Vec3::ZERO,2.5)]{
        renderer.submit_static(MeshIndex(id),InstanceRaw::new(Mat4::from_translation(at),[1.;4]),at,rad);
      }
      renderer.screenshot_request=Some(format!("{out}-{name}.png").into());let s=renderer.render();
      println!("stats {name} {} {} {}",s.draw_calls,s.total_instances,s.triangles);
    }
 }
}
