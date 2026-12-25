//! Environment-only sky witness. No game content, visibility or gameplay systems.
use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Vec3};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::mesh::{optimize,MeshTraits};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_STONE,TimeOfDay};
fn main(){
    let mut args=std::env::args().skip(1);let prefix=args.next().expect("output prefix");let shader_dir=args.next();
    let scale=args.next().map(|x|x.parse::<u32>().expect("reference scale")).unwrap_or(1);
    assert!((1..=2).contains(&scale));
    let mut stage=MeshBuilder::new(MAT_STONE);
    stage.quad([v3(-100.,-1.,-100.),v3(-100.,-1.,100.),v3(100.,-1.,100.),v3(100.,-1.,-100.)],[0.24,0.23,0.20],Vec3::Y);
    let meshes=vec![optimize(stage.finish(),MeshTraits{casts_shadow:false,..Default::default()})];
    let content=Content{meshes:&meshes,rigs:&[],creatures:&[],characters:&[]};
    let opts=Options{size:(960*scale,540*scale),shader_dir,..Options::default()};
    let mut renderer=pollster::block_on(Renderer::new(None,&content,&opts));let mut camera=TacticalCamera::new(960./540.);camera.fov_y=67.0f32.to_radians();
    let day_sun=v3(0.38,0.62,0.70).normalize();
    let sunset_sun=v3(0.58,0.14,0.81).normalize();
    let night_sun=v3(0.40,0.08,0.91).normalize();
    for (name,dir,tod,mode,alien,space,sun) in [
     ("day",v3(0.0,0.47,1.),TimeOfDay::Day,GraphicsMode::Photoreal,false,None,day_sun),
     ("light-east",v3(0.0,0.76,1.),TimeOfDay::Day,GraphicsMode::Photoreal,false,None,v3(0.83,0.55,-0.12).normalize()),
     ("light-west",v3(0.0,0.76,1.),TimeOfDay::Day,GraphicsMode::Photoreal,false,None,v3(-0.83,0.55,-0.12).normalize()),
     ("away",v3(-0.6,0.74,-1.),TimeOfDay::Day,GraphicsMode::Photoreal,false,None,day_sun),
     ("sunset",v3(0.52,0.29,0.84),TimeOfDay::Sunset,GraphicsMode::Photoreal,false,None,sunset_sun),
     ("night",v3(0.0,0.56,1.),TimeOfDay::Night,GraphicsMode::Photoreal,false,None,night_sun),
     ("toaster",v3(0.0,0.47,1.),TimeOfDay::Day,GraphicsMode::Toaster,false,None,day_sun),
     ("alien",v3(0.0,0.47,1.),TimeOfDay::Day,GraphicsMode::Photoreal,true,None,day_sun),
     ("storm",v3(0.0,0.47,1.),TimeOfDay::Day,GraphicsMode::Photoreal,false,None,day_sun),
     ("space",v3(0.0,0.47,1.),TimeOfDay::Day,GraphicsMode::Photoreal,false,Some(0.19),day_sun)]{
       let eye=v3(0.,1.6,0.);let target=eye+dir*10.;camera.target=target;camera.cinematic=Some((eye,target));
       let (sun_color,sky_color,fog_color,ambient)=match tod{
          TimeOfDay::Day=>([1.1,1.04,0.91],[0.42,0.59,0.83],[0.52,0.62,0.73],0.38),
          TimeOfDay::Sunset=>([1.2,0.66,0.30],[0.24,0.32,0.52],[0.54,0.31,0.24],0.26),
          TimeOfDay::Night=>([0.10,0.13,0.20],[0.035,0.055,0.10],[0.025,0.04,0.075],0.10)
       };
       let look=SceneLook{lighting:Lighting{sun_dir:sun,sun_color,ambient,sky_color,ground_color:[0.12,0.11,0.09],fog_color,fog_start:80.,fog_end:150.,flashlight:0.},sky:Sky{time_of_day:tod,alien,scorched:if name=="storm"{0.5}else{0.},space},clear_water:false,waves:0.,sea:None,view:View::Eye,scene:0};
       let _=renderer.acquire();renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),mode,&look,15.,Vec3::ZERO,Vec3::Z,0.);
       renderer.submit_static(MeshIndex(0),InstanceRaw::new(Mat4::IDENTITY,[1.;4]),Vec3::ZERO,100.);
       renderer.screenshot_request=Some(format!("{prefix}-{name}.png").into());renderer.render();
    }
}
