//! Sculpting takes seconds, so finished meshes are kept on disk, keyed by a hash of the sources.
use crate::mesh::*;
use glam::Vec3;
use std::io::{Read, Write};

const SRC: &[(&str, &str)] = &[("sdf", include_str!("sdf.rs")), ("mesh", include_str!("mesh.rs")), ("head", include_str!("head.rs")), ("face", include_str!("face.rs")), ("hand", include_str!("hand.rs")), ("body", include_str!("body.rs")), ("rig", include_str!("rig.rs")), ("props", include_str!("props.rs"))];

pub fn cached(name: &str, deps: &[&str], extra: &str, make: impl FnOnce() -> Mesh) -> Mesh {
    let mut h = 0xcbf29ce484222325u64;
    let mut eat = |s: &str| {
        for b in s.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
    };
    for (n, s) in SRC {
        if deps.contains(n) {
            eat(s);
        }
    }
    eat(extra);
    eat(&carve_amount().to_string());
    let dir = std::env::var("CARVED_CACHE").unwrap_or_else(|_| std::env::temp_dir().join("carved-cache").to_string_lossy().into());
    let _ = std::fs::create_dir_all(&dir);
    let path = format!("{dir}/{name}-{h:016x}.bin");
    if let Some(m) = load(&path) {
        return m;
    }
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if f.file_name().to_string_lossy().starts_with(&format!("{name}-")) {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let t = std::time::Instant::now();
    let m = make();
    eprintln!("sculpted {name}: {} verts, {} tris in {:.1}s", m.v.len(), m.idx.len() / 3, t.elapsed().as_secs_f32());
    save(&path, &m);
    m
}

fn save(path: &str, m: &Mesh) {
    let mut b: Vec<u8> = vec![];
    let u = |b: &mut Vec<u8>, x: u32| b.extend(x.to_le_bytes());
    let f = |b: &mut Vec<u8>, x: f32| b.extend(x.to_le_bytes());
    u(&mut b, m.v.len() as u32);
    u(&mut b, m.idx.len() as u32);
    u(&mut b, m.morphs.len() as u32);
    for v in &m.v {
        for x in v.pos.to_array().into_iter().chain(v.nrm.to_array()).chain(v.col.to_array()).chain([v.ao, v.wear, v.rough]).chain(v.wgt) {
            f(&mut b, x);
        }
        u(&mut b, u32::from_le_bytes(v.bone));
        u(&mut b, v.mat as u32 | ((v.stub.clamp(0.0, 1.0) * 255.0) as u32) << 8);
    }
    m.idx.iter().for_each(|i| u(&mut b, *i));
    for s in &m.morphs {
        for (d, n) in s {
            d.to_array().into_iter().chain(n.to_array()).for_each(|x| f(&mut b, x));
        }
    }
    if let Ok(mut o) = std::fs::File::create(path) {
        let _ = o.write_all(&b);
    }
}

fn load(path: &str) -> Option<Mesh> {
    let mut b = vec![];
    std::fs::File::open(path).ok()?.read_to_end(&mut b).ok()?;
    let mut at = 0usize;
    let mut u = || {
        let x = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        at += 4;
        x
    };
    let (nv, ni, nm) = (u() as usize, u() as usize, u() as usize);
    let mut m = Mesh::default();
    let vec = |a: [f32; 3]| Vec3::from_array(a);
    for _ in 0..nv {
        let mut a = [0f32; 16];
        a.iter_mut().for_each(|x| *x = f32::from_bits(u()));
        let bone = u().to_le_bytes();
        let k = u();
        let (mat, stub) = (k as u8, (k >> 8) as f32 / 255.0);
        m.v.push(Vert { pos: vec([a[0], a[1], a[2]]), nrm: vec([a[3], a[4], a[5]]), col: vec([a[6], a[7], a[8]]), ao: a[9], wear: a[10], rough: a[11], wgt: [a[12], a[13], a[14], a[15]], bone, mat, stub });
    }
    m.idx = (0..ni).map(|_| u()).collect();
    for _ in 0..nm {
        m.morphs.push(
            (0..nv)
                .map(|_| {
                    let mut a = [0f32; 6];
                    a.iter_mut().for_each(|x| *x = f32::from_bits(u()));
                    (vec([a[0], a[1], a[2]]), vec([a[3], a[4], a[5]]))
                })
                .collect(),
        );
    }
    Some(m)
}
