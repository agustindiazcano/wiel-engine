//! Standalone native decorative faceted sculpture; synthetic energies.
use wiel_engine::art_wulff::{cubic_families,intersect,rescale,energy,Plane};
use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Vec3,Quat};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::{optimize,MeshTraits,MeshKind};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_PLAIN,MeshData,Vertex};
fn main(){
 let mode=std::env::args().nth(1).expect("cube|octa|wulff");
 let prefix=std::env::args().nth(2).expect("prefix");
 let all=cubic_families(1.,1.07,0.91);
 let planes:Vec<Plane>=all.iter().copied().filter(|q|{
   let k=q.n.to_array().into_iter().filter(|x|x.abs()>1e-8).count();
   match mode.as_str(){"cube"=>k==1,"octa"=>k==3,"wulff"=>true,_=>panic!("unknown")}
 }).collect();
 let raw=intersect(&planes).unwrap();
 let shape=rescale(&raw,1.65).unwrap();
 println!("{mode} vertices={} faces={} raw_volume={} volume={} anisotropic_energy={}",shape.vertices.len(),shape.faces.len(),raw.volume,shape.volume,energy(&shape,&planes,&all).unwrap());
 let mut csv=String::from("x,y,z\n");
 for v in &shape.vertices{csv+=&format!("{},{},{}\n",v.x,v.y,v.z);}
 std::fs::write(format!("{prefix}-verts.csv"),csv).unwrap();
 let mut data=String::new();let mut vtx=Vec::new();let mut ids=Vec::new();
 let rot=Quat::from_rotation_y(0.36)*Quat::from_rotation_x(0.21);
 let bottom=shape.vertices.iter().map(|p|(rot*p.as_vec3()).y).fold(f32::INFINITY,f32::min);
 for f in &shape.faces{
  let p=planes[f.plane];let n=rot*p.n.as_vec3();let b=vtx.len()as u16;
  let row=f.indices.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(";");
  data+=&format!("{},{},{},{},{},{}\n",p.n.x,p.n.y,p.n.z,p.gamma,f.area,row);
  // Constant mineral palette, flat face normals. Optics not calibrated.
  for &i in &f.indices{
   let mut x=rot*shape.vertices[i].as_vec3();x.y-=bottom;
   vtx.push(Vertex::pack_full(x.to_array(),n.to_array(),[0.23,0.41,0.49],0,MAT_PLAIN));
  }
  for i in 1..f.indices.len()-1{ids.extend([b,b+i as u16,b+i as u16+1]);}
 }
 std::fs::write(format!("{prefix}-faces.csv"),data).unwrap();
 let mesh=MeshData{vertices:vtx,indices:ids};
 let mut shapes=vec![optimize(mesh,MeshTraits{kind:MeshKind::Full,..MeshTraits::default()})];
 let mut plinth=MeshBuilder::new(MAT_PLAIN);
 plinth.bx(v3(0.,-0.10,0.),v3(1.74,0.20,1.62),[0.09,0.075,0.06]);
 shapes.push(optimize(plinth.finish_raw(),MeshTraits::default()));
 let mut backdrop=MeshBuilder::new(MAT_PLAIN);
 backdrop.bx(v3(0.,0.,-2.9),v3(18.,12.,0.12),[0.034,0.046,0.063]);
 backdrop.bx(v3(0.,-0.27,0.),v3(22.,0.14,22.),[0.045,0.053,0.062]);
 shapes.push(optimize(backdrop.finish_raw(),MeshTraits::default()));
 let content=Content{meshes:&shapes,rigs:&[],creatures:&[],characters:&[]};
 let mut renderer=pollster::block_on(Renderer::new(None,&content,&Options{size:(800,480),..Options::default()}));
 println!("CPU mesh payload bytes before GPU packing: vertex={}, index={}",content.meshes.iter().map(|m|m.vertices.len()*std::mem::size_of::<wiel_engine::types::Vertex>()).sum::<usize>(),content.meshes.iter().map(|m|m.indices.len()*std::mem::size_of::<u16>()).sum::<usize>());
 let mut camera=TacticalCamera::new(800./480.);
 for(name,eye,sun)in[("front",v3(1.68,1.85,3.35),v3(-0.5,0.65,0.65)),("side",v3(-1.48,2.25,3.3),v3(0.62,0.45,0.5))]{
   let target=v3(0.,0.78,0.);camera.target=target;camera.cinematic=Some((eye,target));
   let look=SceneLook{lighting:Lighting{sun_dir:sun.normalize(),sun_color:[1.32,1.20,1.14],ambient:0.35,sky_color:[0.42,0.47,0.58],ground_color:[0.12,0.13,0.14],fog_color:[0.04,0.055,0.06],fog_start:25.,fog_end:60.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
   for _ in 0..2{
    let _=renderer.acquire();
    renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
    for (id,r) in [(0,2.0),(1,2.0),(2,15.)] {renderer.submit_static(MeshIndex(id),InstanceRaw::new(Mat4::IDENTITY,[1.;4]),Vec3::ZERO,r);}
    renderer.screenshot_request=Some(format!("{prefix}-{name}.png").into());let s=renderer.render();
    println!("stats {name} {} {} {}",s.draw_calls,s.total_instances,s.triangles);
   }
 }
}
