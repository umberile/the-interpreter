//! The game's icon, drawn at any size: two people talking, and you where they meet.
//! Used by the window, and by `build.rs` for the program file.

pub fn draw(size: usize) -> Vec<u8> {
    let bubble = |x: f32, y: f32, cx: f32, cy: f32, tail: f32| {
        let round = ((x - cx) / 0.27).hypot((y - cy) / 0.235) < 1.0;
        // A corner of the tail, below and outward.
        let (tx, ty) = ((x - cx) * tail, y - cy);
        round || (ty > 0.0 && ty < 0.36 && tx > 0.05 && tx < 0.19 - (ty - 0.2).max(0.0) * 0.3 && ty < 0.18 + tx * 1.0)
    };
    let mut out = Vec::with_capacity(size * size * 4);
    const N: usize = 6;
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0.0f32; 4];
            for s in 0..N * N {
                let x = (px as f32 + ((s % N) as f32 + 0.5) / N as f32) / size as f32;
                let y = (py as f32 + ((s / N) as f32 + 0.5) / N as f32) / size as f32;
                let q = ((x - 0.5).abs() - 0.32, (y - 0.5).abs() - 0.32);
                if q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) > 0.16 {
                    continue;
                }
                let (a, b) = (bubble(x, y, 0.38, 0.44, -1.0), bubble(x, y, 0.62, 0.44, 1.0));
                let c: [f32; 3] = match (a, b) {
                    (true, true) => [246.0, 238.0, 220.0],
                    (true, false) => [92.0, 184.0, 170.0],
                    (false, true) => [226.0, 160.0, 62.0],
                    _ => [24.0, 22.0, 18.0],
                };
                for k in 0..3 {
                    sum[k] += c[k];
                }
                sum[3] += 1.0;
            }
            let n = sum[3].max(1.0);
            out.extend([sum[0] / n, sum[1] / n, sum[2] / n, sum[3] * 255.0 / (N * N) as f32].map(|v| (v + 0.5) as u8));
        }
    }
    out
}
