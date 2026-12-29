//! Controlled thin-leaf shadow witness (two identical back-lit leaves).
//! cargo run --profile iter --example foliage_transmission -- output.png [shader_dir]
//! The right leaf is occluded by a shadow-only panel. This is not a measured botanical material.
use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Vec3};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::mesh::{optimize,MeshTraits};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_FOLIAGE,MAT_WOOD};
fn main(){
 let mut args=std::env::args().skip(1);
 let output=args.next().expect("output.png");let shader_dir=args.next();
 let mut leaf=MeshBuilder::new(MAT_FOLIAGE);
 let green=[0.28,0.57,0.14];let p=v3(0.,-0.66,0.);let q=v3(0.,0.66,0.);let l=v3(-0.45,0.,0.);let r=v3(0.45,0.,0.);let mid=v3(0.,0.0,0.06);
 for n in [Vec3::Z,-Vec3::Z] {leaf.tri(p,l,mid,green,n);leaf.tri(l,q,mid,green,n);leaf.tri(q,r,mid,green,n);leaf.tri(r,p,mid,green,n);}
 let mut panel=MeshBuilder::new(MAT_WOOD);
 panel.rbox(Vec3::ZERO,v3(1.65,2.2,0.15),0.03,[0.25;3]);
 let meshes=vec![optimize(leaf.finish(),MeshTraits::default()),optimize(panel.finish(),MeshTraits::default())];
 let content=Content{meshes:&meshes,rigs:&[],creatures:&[],characters:&[]};
 let opts=Options{size:(800,480),shader_dir,..Options::default()};
 let mut renderer=pollster::block_on(Renderer::new(None,&content,&opts));
 let mut camera=TacticalCamera::new(800./480.);camera.target=v3(0.,1.5,0.);camera.cinematic=Some((v3(0.,1.6,5.5),v3(0.,1.5,0.)));
 let sun=v3(0.,0.30,-1.).normalize();
 let look=SceneLook{lighting:Lighting{sun_dir:sun,sun_color:[1.15,1.10,0.95],ambient:0.16,sky_color:[0.32,0.42,0.52],ground_color:[0.12,0.14,0.12],fog_color:[0.06,0.10,0.14],fog_start:20.,fog_end:50.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
 let _=renderer.acquire();
 renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
 for x in [-1.15,1.15]{let at=v3(x,1.5,0.);renderer.submit_static(MeshIndex(0),InstanceRaw::new(Mat4::from_translation(at),[1.;4]),at,1.);}
 let block=v3(1.15,1.5,0.)+sun*1.4;
 renderer.submit_static_shadow(MeshIndex(1),InstanceRaw::new(Mat4::from_translation(block),[1.;4]),block,1.5);
 renderer.screenshot_request=Some(output.into());renderer.render();
}
