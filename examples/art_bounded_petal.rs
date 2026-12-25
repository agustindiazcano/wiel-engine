//! Standalone neutral floral relief, same analytic patch/material/camera.
use wiel_engine::art_patch::{petal,tessellate,eval};
use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Vec3,Quat};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::{optimize,MeshTraits,MeshKind};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_PLAIN,MeshData,Vertex};
fn main(){
 let mode=std::env::args().nth(1).expect("uniform|adaptive|reference");
 let prefix=std::env::args().nth(2).expect("prefix");
 let tol=if mode=="reference"{0.0015}else{0.014};
 let p=petal();let mesh=tessellate(p,tol,mode=="uniform").unwrap();
 println!("mode={mode} petal vertices={} triangles={} leaves={} bound={} depth={}",mesh.uv.len(),mesh.indices.len()/3,mesh.leaves,mesh.max_bound,mesh.max_depth);
 let mut csv=String::from("u,v,x,y,z\n");
 let mut verts=Vec::new();let mut idx=Vec::new();
 for a in &mesh.uv{let (x,_,_)=eval(&p,a[0],a[1]);csv+=&format!("{},{},{},{},{}\n",a[0],a[1],x.x,x.y,x.z);}
 std::fs::write(format!("{prefix}-verts.csv"),csv).unwrap();
 std::fs::write(format!("{prefix}-indices.csv"),mesh.indices.chunks_exact(3).map(|s|format!("{},{},{}\n",s[0],s[1],s[2])).collect::<String>()).unwrap();
 // Six identical patches arranged as a sculptural flower; not a species model.
 for k in 0..6{
   let angle=k as f32*std::f32::consts::TAU/6.;
   let rot=Quat::from_rotation_z(angle);
   let base=verts.len();
   for a in &mesh.uv{
     let (x,du,dv)=eval(&p,a[0],a[1]);
     let n=dv.cross(du).normalize().as_vec3();
     let t=a[0]as f32;let side=((a[1]as f32-0.5)*2.).abs();
     let col=[0.48+0.25*t,0.12+0.20*t+0.05*side,0.19+0.25*t];
     // Winding reversed to match dv × du outward toward camera.
     verts.push(Vertex::pack_full((rot*x.as_vec3()).to_array(),(rot*n).to_array(),col,0,MAT_PLAIN));
   }
   for t in mesh.indices.chunks_exact(3){idx.extend([u16::try_from(base+t[0]as usize).unwrap(),u16::try_from(base+t[2]as usize).unwrap(),u16::try_from(base+t[1]as usize).unwrap()]);}
 }
 let m=MeshData{vertices:verts,indices:idx};
 let mut shapes=vec![optimize(m,MeshTraits{kind:MeshKind::Full,organic:true,..MeshTraits::default()})];
 let mut center=MeshBuilder::new(MAT_PLAIN);
 center.blob(Vec3::new(0.,0.,0.16),Vec3::new(0.23,0.23,0.14),2.,Quat::IDENTITY,20,[0.7,0.45,0.08]);
 for i in 0..12{
   let a=i as f32*std::f32::consts::TAU/12.;
   center.blob(Vec3::new(0.16*a.cos(),0.16*a.sin(),0.275),Vec3::splat(0.026),2.,Quat::IDENTITY,8,[0.72,0.45,0.09]);
 }
 shapes.push(optimize(center.finish_raw(),MeshTraits::default()));
 let mut backdrop=MeshBuilder::new(MAT_PLAIN);
 backdrop.bx(v3(0.,0.,-0.95),v3(20.,20.,0.12),[0.042,0.054,0.072]);
 shapes.push(optimize(backdrop.finish_raw(),MeshTraits::default()));
 let content=Content{meshes:&shapes,rigs:&[],creatures:&[],characters:&[]};
 let mut renderer=pollster::block_on(Renderer::new(None,&content,&Options{size:(960,540),..Options::default()}));
 println!("CPU mesh payload bytes before GPU packing: vertex={}, index={}",content.meshes.iter().map(|m|m.vertices.len()*std::mem::size_of::<wiel_engine::types::Vertex>()).sum::<usize>(),content.meshes.iter().map(|m|m.indices.len()*std::mem::size_of::<u16>()).sum::<usize>());
 let mut camera=TacticalCamera::new(960./540.);
 for(name,eye,sun)in[("front",v3(0.,1.8,5.2),v3(-0.5,0.65,0.65)),("oblique",v3(2.6,2.4,4.4),v3(0.62,0.45,0.5))]{
   let target=v3(0.,1.8,0.);camera.target=target;camera.cinematic=Some((eye,target));
   let look=SceneLook{lighting:Lighting{sun_dir:sun.normalize(),sun_color:[1.32,1.20,1.14],ambient:0.38,sky_color:[0.42,0.47,0.58],ground_color:[0.12,0.13,0.14],fog_color:[0.04,0.055,0.06],fog_start:25.,fog_end:60.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
   for _ in 0..2{
    let _=renderer.acquire();
    renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
    let at=v3(0.,1.8,0.);
    for (id,r) in [(0,1.8),(1,0.35),(2,15.)]{renderer.submit_static(MeshIndex(id),InstanceRaw::new(Mat4::from_translation(at),[1.;4]),at,r);}
    renderer.screenshot_request=Some(format!("{prefix}-{name}.png").into());let s=renderer.render();
    println!("stats {name} {} {} {}",s.draw_calls,s.total_instances,s.triangles);
   }
 }
}
