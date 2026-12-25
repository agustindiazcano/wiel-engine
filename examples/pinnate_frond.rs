use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Quat,Vec3};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::{optimize,MeshTraits,MeshKind};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::mesh::frond::{generate,Frond,Detail};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_CONCRETE};
fn main(){
 let mut args=std::env::args().skip(1);let mode=args.next().unwrap();let out=args.next().unwrap();
 let d=match mode.as_str(){"flat"=>Detail::Flat,"medium"=>Detail::Medium,"fine"=>Detail::Fine,_=>panic!("flat|medium|fine")};
 let raw=generate(Frond::default(),d).unwrap();
 eprintln!("raw vertices={}, triangles={}, bytes={}",raw.vertices.len(),raw.indices.len()/3,raw.vertices.len()*20+raw.indices.len()*2);
 let mut ground=MeshBuilder::new(MAT_CONCRETE);
 ground.bx(Vec3::new(0.,-0.09,0.),Vec3::new(1.65,0.16,1.65),[0.10,0.09,0.075]);
 let meshes=[optimize(ground.finish_raw(),MeshTraits::default()),optimize(raw,MeshTraits{kind:MeshKind::Full,organic:true,..MeshTraits::default()})];
 let content=Content{meshes:&meshes,rigs:&[],creatures:&[],characters:&[]};
 let mut renderer=pollster::block_on(Renderer::new(None,&content,&Options{size:(960,540),..Options::default()}));
 eprintln!("CPU mesh payload bytes before GPU packing: vertex={}, index={}",content.meshes.iter().map(|m|m.vertices.len()*std::mem::size_of::<wiel_engine::types::Vertex>()).sum::<usize>(),content.meshes.iter().map(|m|m.indices.len()*std::mem::size_of::<u16>()).sum::<usize>());
 let mut camera=TacticalCamera::new(960./540.);
 for (name,eye,target) in [("whole",v3(1.05,1.65,2.9),v3(0.,0.53,0.2)),("macro",v3(0.4,1.16,1.75),v3(0.,0.61,0.32)),("top",v3(0.,2.9,1.25),v3(0.,0.48,0.26))]{
   camera.target=target;camera.cinematic=Some((eye,target));
   let look=SceneLook{lighting:Lighting{sun_dir:v3(-0.4,0.83,0.4).normalize(),sun_color:[1.4,1.31,1.12],ambient:0.40,sky_color:[0.38,0.47,0.58],ground_color:[0.15,0.12,0.09],fog_color:[0.04,0.055,0.06],fog_start:20.,fog_end:60.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
   for _ in 0..2 {
     let _=renderer.acquire();
     renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
     renderer.submit_static(MeshIndex(0),InstanceRaw::new(Mat4::IDENTITY,[1.;4]),Vec3::ZERO,1.4);
     for i in 0..5{
       let angle=i as f32*std::f32::consts::TAU/5.;
       let q=Quat::from_rotation_y(angle)*Quat::from_rotation_x((i as f32*1.71).sin()*0.15);let x=Mat4::from_scale_rotation_translation(Vec3::splat(0.86+0.06*(i%3) as f32),q,Vec3::ZERO);
       renderer.submit_static(MeshIndex(1),InstanceRaw::new(x,[1.;4]),v3(0.,0.5,0.),1.7);
     }
     renderer.screenshot_request=Some(format!("{out}-{name}.png").into());let s=renderer.render();
     eprintln!("stats {name} {} {} {}",s.draw_calls,s.total_instances,s.triangles);
   }
 }
}
