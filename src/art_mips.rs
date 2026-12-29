//! Offline mip generation for transparent color artwork (not data maps or
//! alpha-thresholded geometry). The result is **premultiplied**, not glTF's
//! straight-alpha interchange encoding. No default renderer integration.
#[derive(Clone,Debug)]
pub struct ArtMip { pub width:u32, pub height:u32, pub rgba:Vec<u8> }
/// IEC sRGB EOTF. Inputs and outputs represent normalized [0,1].
pub fn srgb_decode(x:f64)->f64{
    if x<=0.04045{x/12.92}else{((x+0.055)/1.055).powf(2.4)}
}
pub fn srgb_encode(x:f64)->f64{
    let x=x.clamp(0.,1.);
    if x<=0.0031308{12.92*x}else{1.055*x.powf(1./2.4)-0.055}
}
fn encode(x:f64)->u8{(x.clamp(0.,1.)*255.).round() as u8}
/// Generate the full sRGB-encoded premultiplied pyramid from straight-alpha
/// sRGB bytes. RGBA8 sRGB texture stores *encoded linear premultiplied RGB*;
/// alpha remains linear. Sample the resulting texture with an sRGB view,
/// composite with src=One/dst=OneMinusSrcAlpha or equivalent manual math.
/// The input must be rectangular power of two, max 1024 on either axis.
/// Intermediate values stay in f64; each level quantized once for storage.
pub fn linear_premultiplied_mips(width:u32,height:u32,rgba:&[u8])->Option<Vec<ArtMip>>{
    if !width.is_power_of_two()||!height.is_power_of_two()||width>1024||height>1024||
       rgba.len()!=width as usize*height as usize*4{return None;}
    let mut current=rgba.chunks_exact(4).map(|p|{
        let a=p[3] as f64/255.;
        [srgb_decode(p[0] as f64/255.)*a,srgb_decode(p[1] as f64/255.)*a,srgb_decode(p[2] as f64/255.)*a,a]
    }).collect::<Vec<_>>();
    let (mut w,mut h)=(width as usize,height as usize);
    let mut out=Vec::new();
    loop{
        let bytes=current.iter().flat_map(|p|[encode(srgb_encode(p[0])),encode(srgb_encode(p[1])),encode(srgb_encode(p[2])),encode(p[3])]).collect();
        out.push(ArtMip{width:w as u32,height:h as u32,rgba:bytes});
        if w==1&&h==1{break;}
        let (nw,nh)=((w/2).max(1),(h/2).max(1));
        let (sx,sy)=(w/nw,h/nh);
        let mut next=Vec::with_capacity(nw*nh);
        for y in 0..nh{for x in 0..nw{
            let mut p=[0.;4];
            for j in 0..sy{for i in 0..sx{
                let a=current[(sy*y+j)*w+sx*x+i];
                for k in 0..4{p[k]+=a[k];}
            }}
            next.push(p.map(|x|x/(sx*sy)as f64));
        }}
        current=next;w=nw;h=nh;
    }
    Some(out)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn transparent_rgb_does_not_leak(){
        let a=linear_premultiplied_mips(2,2,&[255,0,0,255,0,255,0,0,0,0,255,0,255,255,255,0]).unwrap();
        let mip=&a[1].rgba;
        assert_eq!(mip[3],64);assert_eq!(mip[1],0);assert_eq!(mip[2],0);
        assert!((srgb_decode(mip[0]as f64/255.)-0.25).abs()<0.003);
        assert_eq!(&a[0].rgba[4..8],&[0;4]);
        let b=linear_premultiplied_mips(2,2,&[255,0,0,255,233,45,132,0,17,29,88,0,0,0,0,0]).unwrap();
        assert!(a.iter().zip(b).all(|(x,y)|x.rgba==y.rgba));

    }
    #[test]fn rectangular_exact_source_average(){
        let (w,h)=(64u32,32u32);
        let rgba=(0..w*h*4).map(|i|((i.wrapping_mul(73)+i*i%251)%256)as u8).collect::<Vec<_>>();
        let m=linear_premultiplied_mips(w,h,&rgba).unwrap();
        for mip in m{
            let(sx,sy)=(w/mip.width,h/mip.height);
            for y in 0..mip.height{for x in 0..mip.width{
                let mut exact=[0.;4];
                for j in 0..sy{for i in 0..sx{
                    let off=(((y*sy+j)*w+x*sx+i)*4)as usize;
                    let a=rgba[off+3]as f64/255.;
                    for k in 0..3{exact[k]+=srgb_decode(rgba[off+k]as f64/255.)*a;}
                    exact[3]+=a;
                }}
                let off=((y*mip.width+x)*4)as usize;
                for k in 0..4{
                    let target=exact[k]/(sx*sy)as f64;
                    let actual=if k<3{srgb_decode(mip.rgba[off+k]as f64/255.)}else{mip.rgba[off+k]as f64/255.};
                    assert!((actual-target).abs()<0.0045);
                }
            }}
        }
    }
    #[test]fn opaque_constants_and_invalid(){
        let m=linear_premultiplied_mips(16,32,&[14u8,225,74,255].repeat(512)).unwrap();
        assert_eq!(m.len(),6);assert_eq!(m.last().unwrap().rgba,[14,225,74,255]);
        assert!(linear_premultiplied_mips(3,2,&[0;24]).is_none());
        assert!(linear_premultiplied_mips(0,2,&[]).is_none());
        assert!(linear_premultiplied_mips(2048,1,&[0;8192]).is_none());
        assert!(linear_premultiplied_mips(32,2,&[0;24]).is_none());
    }
}
