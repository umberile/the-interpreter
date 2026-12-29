//! Triangles on their way to the press. A vertex has two halves: what never changes (where it sits on the sculpt,
//! how the cuts run, what it is made of) goes to the graphics card once, and only the moving half (place, normal,
//! tone) is sent again, and only for the parts that moved.
use crate::props::*;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::ops::Range;

/// A vertex as the small builders write it.
#[derive(Clone, Copy, Default)]
pub struct Vtx {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub rest: [f32; 3],
    pub st: [f32; 2],
    pub a: [f32; 4],
    pub ids: u32,
}
/// The half that never changes.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Still {
    pub rest: [f32; 3],
    pub st: [f32; 2],
    pub a: [u16; 4],
    pub ids: u32,
}
/// The half that moves. The fourth part of the normal is the tone, or how open the place is.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Live {
    pub pos: [f32; 3],
    pub nrm: [i16; 4],
}
impl Live {
    #[inline]
    pub fn new(p: Vec3, n: Vec3, tone: f32) -> Live {
        let q = |x: f32| (x * 32767.0) as i16;
        Live { pos: p.to_array(), nrm: [q(n.x), q(n.y), q(n.z), q(tone)] }
    }
}
impl Still {
    pub fn new(rest: Vec3, st: [f32; 2], a: [f32; 3], ids: u32) -> Still {
        Still { rest: rest.to_array(), st, a: [half(a[0]), half(a[1]), half(a[2]), 0], ids }
    }
}
/// A number in sixteen bits, good to one part in two thousand.
pub fn half(x: f32) -> u16 {
    let b = x.to_bits();
    let s = ((b >> 16) & 0x8000) as u16;
    let e = ((b >> 23) & 0xff) as i32 - 112;
    let m = b & 0x7f_ffff;
    if e <= 0 {
        if e < -10 {
            return s;
        }
        return s | ((m | 0x80_0000) >> (14 - e)) as u16;
    }
    if e >= 31 {
        return s | 0x7bff;
    }
    s | (((e as u32) << 10) + ((m + 0x1000) >> 13)).min(0x7bff) as u16
}

/// What a part is made of decides which cutting program draws it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Face,
    Cloth,
    Hand,
    Hair,
    Thing,
    Table,
    Glass,
    Mark,
}
pub const KINDS: usize = 8;
pub fn kind_of(mat: u32) -> Kind {
    match mat {
        SKIN_P | SKIN_I => Kind::Face,
        COAT_P | COAT_I => Kind::Cloth,
        HAND_P | HAND_I => Kind::Hand,
        HAIR => Kind::Hair,
        TABLE => Kind::Table,
        GLASS => Kind::Glass,
        RIB => Kind::Mark,
        _ => Kind::Thing,
    }
}

/// A stretch of triangles that is drawn, or left out, as one.
#[derive(Clone, Debug)]
pub struct Part {
    pub kind: Kind,
    pub i: Range<u32>,
    /// The coarser triangles that throw its shadow; empty if it throws none.
    pub s: Range<u32>,
    pub at: Vec3,
    pub r: f32,
}
#[derive(Default, Clone)]
pub struct Mesh {
    pub still: Vec<Still>,
    pub live: Vec<Live>,
    pub idx: Vec<u32>,
    pub parts: Vec<Part>,
}

#[derive(Default, Clone)]
pub struct Geo {
    pub v: Vec<Vtx>,
    pub i: Vec<u32>,
}
impl Geo {
    pub fn add(
        &mut self,
        pos: &[Vec3],
        nrm: &[Vec3],
        idx: &[u32],
        root: &Mat4,
        f: impl Fn(usize) -> ([f32; 3], [f32; 2], [f32; 4], u32),
    ) {
        let b = self.v.len() as u32;
        for k in 0..pos.len() {
            let (rest, st, a, ids) = f(k);
            self.v.push(Vtx {
                pos: root.transform_point3(pos[k]).to_array(),
                nrm: root.transform_vector3(nrm[k]).to_array(),
                rest,
                st,
                a,
                ids,
            });
        }
        self.i.extend(idx.iter().map(|i| i + b));
    }
    /// The smallest box round it, if there is anything in it.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.v.iter().map(|q| Vec3::from(q.pos)).map(|p| (p, p)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }
    /// Would it look the same?
    pub fn same(&self, o: &Geo) -> bool {
        self.i == o.i
            && self.v.len() == o.v.len()
            && self.v.iter().zip(&o.v).all(|(a, b)| a.pos == b.pos && a.ids == b.ids)
    }
}
impl Mesh {
    /// Take in what a builder made, sorted by material.
    pub fn take(&mut self, g: &Geo, casts: bool) {
        if g.i.is_empty() {
            return;
        }
        let base = self.still.len() as u32;
        let (mut lo, mut hi) = (Vec3::splat(1e9), Vec3::splat(-1e9));
        for q in &g.v {
            let p = Vec3::from(q.pos);
            lo = lo.min(p);
            hi = hi.max(p);
            self.still.push(Still::new(q.rest.into(), q.st, [q.a[1], q.a[2], q.a[3]], q.ids));
            self.live.push(Live::new(p, Vec3::from(q.nrm).normalize_or(Vec3::Y), q.a[0]));
        }
        let (at, r) = ((lo + hi) * 0.5, (hi - lo).length() * 0.5);
        let mut by: [Vec<u32>; KINDS] = Default::default();
        for t in g.i.chunks_exact(3) {
            by[kind_of(g.v[t[0] as usize].ids & 255) as usize].extend(t.iter().map(|i| i + base));
        }
        const ALL: [Kind; KINDS] =
            [Kind::Face, Kind::Cloth, Kind::Hand, Kind::Hair, Kind::Thing, Kind::Table, Kind::Glass, Kind::Mark];
        for (k, l) in ALL.into_iter().zip(&by) {
            if l.is_empty() {
                continue;
            }
            let i0 = self.idx.len() as u32;
            self.idx.extend_from_slice(l);
            let i = i0..self.idx.len() as u32;
            let s = if casts && k != Kind::Glass && k != Kind::Mark { i.clone() } else { 0..0 };
            self.parts.push(Part { kind: k, i, s, at, r });
        }
    }
    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.i.len() / 3).sum()
    }
}

/// Fewer triangles over the same points: corners closer together than `h` become one. Good enough for a shadow.
pub fn coarse(pos: &[Vec3], idx: &[u32], h: f32) -> Vec<u32> {
    let mut cell: std::collections::HashMap<(i32, i32, i32), u32> = Default::default();
    let to: Vec<u32> = pos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let q = (*p / h).floor();
            *cell.entry((q.x as i32, q.y as i32, q.z as i32)).or_insert(i as u32)
        })
        .collect();
    let mut seen: std::collections::HashSet<[u32; 3]> = Default::default();
    let mut out = vec![];
    for t in idx.chunks_exact(3) {
        let q = [to[t[0] as usize], to[t[1] as usize], to[t[2] as usize]];
        if q[0] == q[1] || q[1] == q[2] || q[0] == q[2] {
            continue;
        }
        let mut k = q;
        k.sort_unstable();
        if seen.insert(k) {
            out.extend_from_slice(&q);
        }
    }
    out
}

/// Smallest box round some points, as a ball.
pub fn ball(live: &[Live]) -> (Vec3, f32) {
    let (mut lo, mut hi) = (Vec3::splat(1e9), Vec3::splat(-1e9));
    for q in live.iter().step_by(7) {
        let p = Vec3::from(q.pos);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    ((lo + hi) * 0.5, (hi - lo).length() * 0.5 + 0.8)
}
