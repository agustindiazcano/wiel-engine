//! Neutral standalone environment exhibit, exact vertex byte compaction comparison.
use std::time::Instant;
use wiel_engine::camera::TacticalCamera;
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4, Vec3};
use wiel_engine::lighting::{Lighting, SceneLook, Sky, View};
use wiel_engine::mesh::builder::{v3, MeshBuilder};
use wiel_engine::mesh::compact::compact_exact_static_vertices;
use wiel_engine::mesh::{optimize, MeshTraits, OptimizedMesh};
use wiel_engine::renderer::{Options, Renderer};
use wiel_engine::types::{GraphicsMode, InstanceRaw, MeshIndex, MAT_BARK, MAT_STONE, MAT_TERRAIN, MAT_WOOD, Vertex};

fn exact_stream(m: &OptimizedMesh) -> Vec<[u32; 5]> {
    m.indices.iter().map(|i| bytemuck::cast::<Vertex,[u32;5]>(m.vertices[*i as usize])).collect()
}

fn prepared(variant: &str) -> Vec<OptimizedMesh> {
    let mut ground = MeshBuilder::new(MAT_TERRAIN);
    ground.quad([v3(-18.,-0.08,-18.),v3(-18.,-0.08,18.),v3(18.,-0.08,18.),v3(18.,-0.08,-18.)],[0.32,0.34,0.26],Vec3::Y);
    let mut plaza = MeshBuilder::new(MAT_STONE);
    // Build ordinary tiled surfaces through the preexisting quad builder.
    // Coordinate/color sharing reflects continuous stone slab surfaces;
    // bounded variation across several tiles leaves material seams intact.
    for z in 0..48 {
        for x in 0..64 {
            let (px,pz)=(x as f32*0.25-8.,z as f32*0.25-6.);
            let band=((x/8+z/8*7)%5) as f32;
            let c=0.26+band*0.018;
            plaza.quad([v3(px,0.,pz),v3(px,0.,pz+0.25),v3(px+0.25,0.,pz+0.25),v3(px+0.25,0.,pz)],[c,c*0.96,c*0.90],Vec3::Y);
        }
    }
    let mut wall = MeshBuilder::new(MAT_STONE);
    for y in 0..20 {
        for x in 0..48 {
            let (px,py)=(x as f32*0.25-6.,y as f32*0.125);
            let c=0.29+((x/8+y/5)%4) as f32*0.018;
            wall.quad([v3(px,py,-4.5),v3(px+0.25,py,-4.5),v3(px+0.25,py+0.125,-4.5),v3(px,py+0.125,-4.5)],[c,c*0.95,c*0.85],Vec3::Z);
        }
    }
    for x in [-6.0,0.0,6.0]{
        wall.bx(v3(x,1.35,-4.54),v3(0.48,2.70,0.62),[0.36,0.33,0.29]);
    }
    wall.bx(v3(0.,2.60,-4.55),v3(12.5,0.22,0.65),[0.36,0.33,0.29]);
    let mut deck = MeshBuilder::new(MAT_WOOD);
    for z in 0..12 {
        for x in 0..40 {
            let (px,pz)=(x as f32*0.125-2.5,z as f32*0.125-0.75);
            let c=0.33+((z/3)%4) as f32*0.025;
            deck.quad([v3(px,0.43,pz),v3(px,0.43,pz+0.125),v3(px+0.125,0.43,pz+0.125),v3(px+0.125,0.43,pz)],[c,c*0.62,c*0.37],Vec3::Y);
        }
    }
    deck.bx(v3(0.,0.34,0.),v3(5.1,0.15,1.57),[0.32,0.20,0.12]);
    for x in [-2.,-0.65,0.65,2.]{
        deck.bx(v3(x,0.15,0.),v3(0.19,0.3,1.2),[0.29,0.19,0.11]);
    }
    let mut planter=MeshBuilder::new(MAT_STONE);
    // Already indexed or curved primitives act as controls where little
    // duplicate reduction is expected.
    planter.cyl(v3(0.,0.,0.),v3(0.,0.6,0.),0.57,0.82,48,[0.38,0.35,0.30]);
    let mut trunk=MeshBuilder::new(MAT_BARK);
    trunk.tube(&[v3(0.,0.6,0.),v3(0.10,1.4,0.),v3(0.02,2.4,0.1),v3(0.10,3.8,0.03)],0.16,0.07,24,[0.24,0.14,0.085]);
    trunk.tube(&[v3(0.,1.7,0.),v3(0.65,2.4,0.04),v3(1.1,3.,0.2)],0.08,0.025,16,[0.24,0.14,0.085]);
    let names=["ground","paving","wall","deck","planter","trunk"];
    let mut result=Vec::new();
    for (name,b) in names.into_iter().zip([ground,plaza,wall,deck,planter,trunk]){
        let start=Instant::now();
        let mut m=optimize(b.finish_raw(),MeshTraits::default());
        let prep=start.elapsed().as_secs_f64()*1000.;
        let before=m.vertices.len();let count=m.indices.len();
        let data=exact_stream(&m);let metadata=format!("{:?}{:?}{:?}",m.lods,m.shadow,m.chunks);
        let start=Instant::now();
        let after=if variant=="compact" { compact_exact_static_vertices(&mut m).unwrap().vertices_after } else {before};
        let ms=start.elapsed().as_secs_f64()*1000.;
        assert_eq!(exact_stream(&m),data);
        assert_eq!(format!("{:?}{:?}{:?}",m.lods,m.shadow,m.chunks),metadata);
        assert_eq!(m.indices.len(),count);
        let fnv=data.iter().flatten().fold(0xcbf29ce484222325u64,|h,&n|n.to_ne_bytes().iter().fold(h,|h,b|(h^*b as u64).wrapping_mul(0x100000001b3)));
        println!("{name},{before},{after},{count},{prep:.4},{ms:.4},{fnv:016x},{}",m.vertices.capacity());
        result.push(m);
    }
    result
}

fn main(){
    let mut args=std::env::args().skip(1);
    let variant=args.next().expect("base|compact");assert!(variant=="base" || variant=="compact");
    let prefix=args.next().expect("prefix");let shader_dir=args.next();
    println!("mesh,before,after,index_count,optimize_ms,compact_ms,expanded_hash,vertex_capacity");
    let meshes=prepared(&variant);
    if prefix=="bench-only" {return;}
    let content=Content{meshes:&meshes,rigs:&[],creatures:&[],characters:&[]};
    let opts=Options{size:(960,540),shader_dir,..Options::default()};
    let tick=Instant::now();let mut renderer=pollster::block_on(Renderer::new(None,&content,&opts));
    eprintln!("init_ms={:.4}",tick.elapsed().as_secs_f64()*1000.);
    let vb=meshes.iter().map(|m|m.vertices.len()*std::mem::size_of::<wiel_engine::types::Vertex>()).sum::<usize>();
    let ib=meshes.iter().map(|m|m.indices.len()*std::mem::size_of::<u16>()).sum::<usize>();
    eprintln!("cpu_vertex_payload_bytes={vb},cpu_index_payload_bytes={ib}");
    let mut camera=TacticalCamera::new(960./540.);
    for (name,eye,target,mode) in [
        ("overview",v3(9.,6.5,10.),v3(0.,0.9,-1.5),GraphicsMode::Photoreal),
        ("macro",v3(-2.,1.6,4.8),v3(0.,0.6,-1.5),GraphicsMode::Photoreal),
        ("side",v3(-8.,4.1,5.),v3(0.,1.2,-2.2),GraphicsMode::Photoreal),
        ("toaster",v3(9.,6.5,10.),v3(0.,0.9,-1.5),GraphicsMode::Toaster),
    ] {
        camera.target=target;camera.cinematic=Some((eye,target));
        let look=SceneLook{lighting:Lighting{sun_dir:v3(-0.65,0.65,0.55).normalize(),sun_color:[1.10,1.04,0.97],ambient:0.34,sky_color:[0.42,0.48,0.60],ground_color:[0.16,0.15,0.135],fog_color:[0.43,0.50,0.61],fog_start:40.,fog_end:90.,flashlight:0.},sky:Sky::default(),clear_water:false,waves:0.,sea:None,view:View::Eye,scene:1};
        for _ in 0..2 {
            let _=renderer.acquire();renderer.begin_frame(camera.eye_position(),camera.target,camera.view_proj(),camera.frustum(),mode,&look,0.,Vec3::ZERO,Vec3::Z,0.);
            for (id,at,rad) in [(0,Vec3::ZERO,30.),(1,Vec3::ZERO,10.),(2,Vec3::ZERO,8.),(3,v3(0.,0.,0.8),3.),(4,v3(-4.,0.,-1.3),1.),(5,v3(-4.,0.,-1.3),4.),(4,v3(4.,0.,-1.3),1.),(5,v3(4.,0.,-1.3),4.)] {
                renderer.submit_static(MeshIndex(id),InstanceRaw::new(Mat4::from_translation(at),[1.;4]),at,rad);
            }
            renderer.screenshot_request=Some(format!("{prefix}-{name}.png").into());
            let stats=renderer.render();
            eprintln!("stats:{name},{},{},{},{}",stats.draw_calls,stats.total_instances,stats.culled_instances,stats.triangles);
        }
    }
}
