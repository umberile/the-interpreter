use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// Pigment, and in the high bits the part of the body it belongs to (0 = a
    /// drawn mark or a thing; parts go through the tone filter).
    pub mat: u32,
    pub nrm: [f32; 3],
    /// Added to the light before it is cut into flat tones.
    pub tone: f32,
    /// Position the brush texture sticks to.
    pub rest: [f32; 3],
    /// 0 = crisp drawing, 1 = loose dry-brush edges.
    pub loose: f32,
    /// Material-specific values, see `paint.wgsl`.
    pub aux: [f32; 4],
    /// Paint layer: higher layers sit on top of the form they are painted on.
    pub layer: f32,
    /// Painted light: floor and ceiling of the tone, how much cast shadow it
    /// takes (0..1), and how far the brush drags its light edge.
    pub ext: [f32; 4],
}

#[derive(Default, Clone)]
pub struct Mesh {
    pub v: Vec<Vertex>,
    pub i: Vec<u32>,
}

pub fn vert(p: Vec3, n: Vec3, mat: u32) -> Vertex {
    Vertex { pos: p.into(), mat, nrm: n.into(), tone: 0.0, rest: p.into(), loose: 1.0, aux: [0.0; 4], layer: 0.0, ext: [-9.0, 9.0, 1.0, 1.0] }
}
impl Vertex {
    pub fn tone(mut self, t: f32) -> Self { self.tone = t; self }
    pub fn loose(mut self, t: f32) -> Self { self.loose = t; self }
    pub fn layer(mut self, t: f32) -> Self { self.layer = t; self }
    pub fn aux(mut self, a: Vec4) -> Self { self.aux = a.into(); self }
    pub fn ext(mut self, floor: f32, cap: f32, shadow: f32, fray: f32) -> Self { self.ext = [floor, cap, shadow, fray]; self }
    pub fn part(mut self, p: u32) -> Self { self.mat = (self.mat & 255) | p << 8; self }
    pub fn rest(mut self, r: Vec3) -> Self { self.rest = r.into(); self }
}

impl Mesh {
    pub fn append(&mut self, o: &Mesh) {
        let base = self.v.len() as u32;
        self.v.extend_from_slice(&o.v);
        self.i.extend(o.i.iter().map(|i| i + base));
    }
    /// A `nu` x `nv` grid; `f` gets u and v in 0..1. Winding does not matter:
    /// the renderer shades both faces.
    pub fn grid(&mut self, nu: usize, nv: usize, mut f: impl FnMut(f32, f32) -> Vertex) {
        let base = self.v.len() as u32;
        for j in 0..=nv {
            for i in 0..=nu {
                self.v.push(f(i as f32 / nu as f32, j as f32 / nv as f32));
            }
        }
        let w = nu as u32 + 1;
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let a = base + j * w + i;
                self.i.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
    }
    /// Recompute normals of the vertices from `from` on by accumulating faces.
    pub fn renormal(&mut self, from: usize, from_idx: usize, smooth: usize) {
        let pos: Vec<Vec3> = self.v[from..].iter().map(|v| v.pos.into()).collect();
        let idx: Vec<u32> = self.i[from_idx..].iter().map(|i| i - from as u32).collect();
        let n = crate::sdf::normals(&pos, &idx, smooth);
        for (v, n) in self.v[from..].iter_mut().zip(n) { v.nrm = n.into(); }
    }
    /// Add `by` to every part number, so two people never share one.
    pub fn shift_parts(&mut self, by: u32) {
        for v in &mut self.v { if v.mat >> 8 > 0 { v.mat += by << 8; } }
    }
    pub fn transform(&mut self, m: glam::Affine3A) {
        for v in &mut self.v {
            v.pos = m.transform_point3(v.pos.into()).into();
            v.nrm = m.transform_vector3(v.nrm.into()).normalize_or_zero().into();
        }
    }
}
