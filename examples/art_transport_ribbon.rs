//! Standalone native decorative ribbon: identical samples and section budget.
use wiel_engine::art_transport::{double_reflection,frenet,witness};
use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4,Vec3};
use wiel_engine::lighting::{Lighting,SceneLook,Sky,View};
use wiel_engine::mesh::{optimize,MeshTraits,MeshKind};
use wiel_engine::mesh::builder::{v3,MeshBuilder};
use wiel_engine::renderer::{Options,Renderer};
use wiel_engine::types::{GraphicsMode,InstanceRaw,MeshIndex,MAT_PLAIN,MeshData,Vertex};
fn main(){
 let mode=std::env::args().nth(1).expect("frenet|transport");
 let prefix=std::env::args().nth(2).expect("prefix");
 let ts=(0..96).map(|i|0.02+0.96*i as f64/95.).collect::<Vec<_>>();
 let data=ts.iter().map(|&t|witness(t)).collect::<Vec<_>>();
 let x=data.iter().map(|v|v.0).collect::<Vec<_>>();
 let d=data.iter().map(|v|v.1).collect::<Vec<_>>();
 let ff=data.iter().map(|p|frenet(p.1,p.2).unwrap()).collect::<Vec<_>>();
 let frames=if mode=="transport"{double_reflection(&x,&d,ff[0].normal).unwrap()}else{assert_eq!(mode,"frenet");ff};
 let mut csv=String::from("t,x,y,z,tx,ty,tz,nx,ny,nz,bx,by,bz\n");let mut verts=Vec::new();let mut idx=Vec::<u16>::new();
 for(i,f)in frames.iter().enumerate(){
  let p=x[i];csv+=&format!("{},{},{},{},{},{},{},{},{},{},{},{},{}\n",ts[i],p.x,p.y,p.z,f.tangent.x,f.tangent.y,f.tangent.z,f.normal.x,f.normal.y,f.normal.z,f.binormal.x,f.binormal.y,f.binormal.z);
  let p=p.as_vec3();let n=f.normal.as_vec3();let b=f.binormal.as_vec3();
  let w=(0.14+0.06*(std::f64::consts::PI*ts[i]).sin())as f32;let h=0.015;
  // Four cross-section sides; asymmetric face colours expose flips.
  let corners=[p-n*w-b*h,p+n*w-b*h,p+n*w+b*h,p-n*w+b*h];
  let normals=[-b,n,b,-n];
  let colors=[[0.12,0.27,0.36],[0.72,0.44,0.14],[0.48,0.24,0.075],[0.15,0.42,0.49]];
  for j in 0..4{for k in [j,(j+1)%4]{
    verts.push(Vertex::pack_full(corners[k].to_array(),normals[j].to_array(),colors[j],0,MAT_PLAIN));
  }}
 }
 // Same fixed topology and vertex count in both variants. Inter-ring winding
 // follows the shared parameter domain rather than masking inverted strips.
 for i in 0..95{for j in 0..4{
    let a=(i*8+j*2)as u16;let b=a+1;let c=a+8;let d=c+1;
    idx.extend([a,b,c,b,d,c]);
 }}
 std::fs::write(format!("{prefix}-frames.csv"),csv).unwrap();
 println!("{mode} vertices={} triangles={}",verts.len(),idx.len()/3);
 let mut shapes=vec![optimize(MeshData{vertices:verts,indices:idx},MeshTraits{kind:MeshKind::Full,organic:true,..MeshTraits::default()})];
 let mut backdrop=MeshBuilder::new(MAT_PLAIN);
 backdrop.bx(v3(0.,1.2,-1.6),v3(20.,12.,0.12),[0.042,0.054,0.072]);
 shapes.push(optimize(backdrop.finish_raw(),MeshTraits::default()));
 let content=Content{meshes:&shapes,rigs:&[],creatures:&[],characters:&[]};
 let mut renderer=pollster::block_on(Renderer::new(None,&content,&Options{size:(960,480),..Options::default()}));
 println!("CPU mesh payload bytes before GPU packing: vertex={}, index={}",content.meshes.iter().map(|m|m.vertices.len()*std::mem::size_of::<wiel_engine::types::Vertex>()).sum::<usize>(),content.meshes.iter().map(|m|m.indices.len()*std::mem::size_of::<u16>()).sum::<usize>());
 let mut camera=TacticalCamera::new(960./480.);
 for (name,eye,sun) in [("front",v3(0.,1.7,4.8),v3(-0.50,0.58,0.65)),("oblique",v3(1.6,2.5,4.35),v3(0.72,0.33,0.45))]{
  let target=v3(0.,1.2,0.);camera.target=target;camera.cinematic=Some((eye,target));
  let look=SceneLook{lighting:Lighting{sun_dir:sun.normalize(),sun_color:[1.35,1.28,1.20],ambient:0.36,sky_color:[0.38,0.47,0.58],ground_color:[0.12,0.13,0.14],fog_color:[0.04,0.055,0.06],fog_start:25.,fog_end:60.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
  for _ in 0..2{
    let _=renderer.acquire();
    renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),GraphicsMode::Photoreal,&look,0.,Vec3::ZERO,Vec3::Z,0.);
    renderer.submit_static(MeshIndex(0),InstanceRaw::new(Mat4::from_translation(target),[1.;4]),target,2.6);
    renderer.submit_static(MeshIndex(1),InstanceRaw::new(Mat4::IDENTITY,[1.;4]),Vec3::ZERO,15.);
    renderer.screenshot_request=Some(format!("{prefix}-{name}.png").into());let s=renderer.render();
    println!("stats {name} {} {} {}",s.draw_calls,s.total_instances,s.triangles);
  }
 }
}
