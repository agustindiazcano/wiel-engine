//! Same-geometry leaf cuticle witness. Change only the generated material.
use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Vec3,Quat};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::mesh::{optimize,MeshTraits};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_FOLIAGE};
fn main(){
 let mut args=std::env::args().skip(1);
 let output=args.next().expect("output.png");let shader_dir=args.next();
 let mut leaf=MeshBuilder::new(MAT_FOLIAGE);
 // Curved surface independent of a game's LOD, one thin sheet, same
 // geometry for all material variants. 25×9 sample grid.
 let rows:Vec<Vec<Vec3>>=(0..25).map(|i|{
  let s=i as f32/24.;let width=0.42*(std::f32::consts::PI*s).sin().powf(0.68).max(0.018);
  (0..9).map(|j|{let t=j as f32/4.-1.;
   v3(width*t,2.2*(s-0.5),0.17*(1.-t*t)*(std::f32::consts::PI*s).sin()+0.24*(s-0.5)*(s-0.5)+0.10*t*(s-0.5))
  }).collect()
 }).collect();
 let green=[0.22,0.43,0.085];
 leaf.skin(&rows,false,false,green);leaf.skin(&rows,false,true,green);
 let meshes=vec![optimize(leaf.finish_raw(),MeshTraits::default())];
 let content=Content{meshes:&meshes,rigs:&[],creatures:&[],characters:&[]};
 let opts=Options{size:(960,540),shader_dir,..Options::default()};
 let mut renderer=pollster::block_on(Renderer::new(None,&content,&opts));
 let mut camera=TacticalCamera::new(960./540.);camera.target=v3(0.,1.5,0.);camera.cinematic=Some((v3(0.,1.6,4.25),v3(0.,1.5,0.)));
 let sun=v3(0.2,0.12,0.97).normalize();
 let look=SceneLook{lighting:Lighting{sun_dir:sun,sun_color:[1.10,1.06,0.98],ambient:0.27,sky_color:[0.22,0.30,0.38],ground_color:[0.10,0.12,0.12],fog_color:[0.04,0.05,0.07],fog_start:20.,fog_end:50.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
 let _=renderer.acquire();
 renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
 for (x,tilt) in [(-0.85,-0.17),(0.85,0.55)]{
  let at=v3(x,1.5,0.);let trans=Mat4::from_rotation_translation(Quat::from_rotation_y(tilt),at);
  renderer.submit_static(MeshIndex(0),InstanceRaw::new(trans,[1.;4]),at,1.3);
 }
 renderer.screenshot_request=Some(output.into());renderer.render();
}
