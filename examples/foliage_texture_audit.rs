//! Export the actual generated native texture layer for offline comparisons.
use std::{env,fs,time::Instant};
use wiel_engine::{textures::layer_pixels,types::MAT_FOLIAGE};
fn main() {
    let path=env::args().nth(1).expect("output raw byte path");
    let start=Instant::now();
    let data=layer_pixels(MAT_FOLIAGE).expect("foliage texture");
    let elapsed=start.elapsed().as_secs_f64();
    fs::write(path,&data).unwrap();
    println!("{} bytes, construction {:.6} s",data.len(),elapsed);
}
