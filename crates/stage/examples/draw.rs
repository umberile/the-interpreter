use interp_stage::*;
use std::time::Instant;
fn main() {
    let out = std::env::args().nth(1).unwrap_or("out/room.png".into());
    let (gpu, _) = interp_gfx::Gpu::new(|_| None, false).unwrap();
    println!("{}", gpu.name());
    let t = Instant::now();
    let mut st = Stage::new(&gpu);
    println!("sculpted in {:?}", t.elapsed());
    let (w, h) = (1920, 1080);
    let q = std::env::var("Q").ok().and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
    st.quality(&gpu, Choice::Fixed(Quality::ALL[q]));
    st.resize(&gpu, w, h);
    let v = cast::hero(&st.cast);
    st.print(&gpu, &v);
    println!("posed in {:.1} ms", st.last_ms);
    println!("{:?}", st.time(&gpu, 3));
    println!("{:?}", st.account());
    let px = st.picture(&gpu);
    interp_gfx::write_png(std::path::Path::new(&out), w, h, &px).unwrap();
}
