//! Draws the stage to a picture: `cargo run --release -p interp_stage --example draw -- out/room.png`
use interp_stage::*;

fn main() {
    let out = std::env::args().nth(1).unwrap_or("out/room.png".into());
    let (gpu, _) = interp_gfx::Gpu::new(|_| None, false).unwrap();
    println!("{}", gpu.name());
    let t = std::time::Instant::now();
    let stage = Stage::new(&gpu);
    println!("sculpted in {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let px = stage.room(&gpu, &cast::prisoner_hero(), &cast::inspector_hero(), 1920, 1080);
    println!("drawn in {:?}", t.elapsed());
    interp_gfx::write_png(std::path::Path::new(&out), 1920, 1080, &px).unwrap();
}
