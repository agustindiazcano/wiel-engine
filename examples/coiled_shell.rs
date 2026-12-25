use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Vec3};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::{optimize,MeshTraits,MeshKind};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::mesh::shell::{generate,Shell,Sampling,chord_error};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_PLAIN};
fn main(){
 let mut args=std::env::args().skip(1);let mode=args.next().unwrap();let out=args.next().unwrap();
 let sampling=match mode.as_str(){"uniform"=>Sampling::Uniform,"adaptive"=>Sampling::Adaptive,"reference"=>Sampling::Reference,_=>panic!("uniform|adaptive|reference")};
 let s=Shell::default();
 let raw=generate(s,sampling).unwrap();
 let e=chord_error(s,&raw);
 eprintln!("rings={}, sides={}, raw vertices={}, triangles={}, bytes={}, chord={:?}",raw.angles.len(),raw.sides,raw.mesh.vertices.len(),raw.mesh.indices.len()/3,raw.mesh.vertices.len()*20+raw.mesh.indices.len()*2,e);
 let mut ground=MeshBuilder::new(MAT_PLAIN);
 ground.bx(Vec3::new(0.,-0.08,0.),Vec3::new(2.0,0.12,1.9),[0.08,0.11,0.12]);
 let reference=generate(s,Sampling::Reference).unwrap();let min_y=reference.mesh.vertices.iter().map(|v|v.position[1]).fold(f32::INFINITY,f32::min);
 let meshes=[optimize(ground.finish_raw(),MeshTraits::default()),optimize(raw.mesh,MeshTraits{kind:MeshKind::Full,organic:true,..MeshTraits::default()})];
 let content=Content{meshes:&meshes,rigs:&[],creatures:&[],characters:&[]};
 let mut renderer=pollster::block_on(Renderer::new(None,&content,&Options{size:(960,540),..Options::default()}));
 eprintln!("CPU mesh payload bytes before GPU packing: vertex={}, index={}",content.meshes.iter().map(|m|m.vertices.len()*std::mem::size_of::<wiel_engine::types::Vertex>()).sum::<usize>(),content.meshes.iter().map(|m|m.indices.len()*std::mem::size_of::<u16>()).sum::<usize>());
 let mut camera=TacticalCamera::new(960./540.);
 for (name,eye,target) in [("whole",v3(0.45,1.65,2.05),v3(0.1,0.22,0.)),("mouth",v3(0.95,0.72,1.5),v3(0.3,0.21,0.)),("top",v3(0.0,2.4,0.04),v3(0.05,0.1,0.))]{
   camera.target=target;camera.cinematic=Some((eye,target));
   let look=SceneLook{lighting:Lighting{sun_dir:v3(-0.40,0.83,0.40).normalize(),sun_color:[1.25,1.18,1.07],ambient:0.40,sky_color:[0.38,0.47,0.58],ground_color:[0.15,0.12,0.09],fog_color:[0.04,0.055,0.06],fog_start:20.,fog_end:60.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
   for _ in 0..2 {
     let _=renderer.acquire();
     renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
     renderer.submit_static(MeshIndex(0),InstanceRaw::new(Mat4::IDENTITY,[1.;4]),Vec3::ZERO,1.4);
     let at=v3(0.,-0.02-min_y,0.);
     renderer.submit_static(MeshIndex(1),InstanceRaw::new(Mat4::from_translation(at),[1.;4]),at,1.);
     renderer.screenshot_request=Some(format!("{out}-{name}.png").into());let s=renderer.render();
     eprintln!("stats {name} {} {} {}",s.draw_calls,s.total_instances,s.triangles);
   }
 }
}
