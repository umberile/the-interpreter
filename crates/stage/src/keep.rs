//! The sculpted people in a file, so that only the first start has to sculpt them. The file belongs to one state of
//! the sources: anything else in it, or a single wrong bit, and they are sculpted again.
use crate::chr::Asset;
use crate::sdf::Raw;
use glam::Vec3;
use std::path::Path;

const MARK: [u8; 8] = *b"LINOCUT1";
/// Mark, sources, how many bytes, their sum.
const HEAD: usize = 32;

/// Something that can be written down byte by byte and read again.
pub(crate) trait Kept: Sized {
    fn put(&self, to: &mut Vec<u8>);
    fn get(from: &mut &[u8]) -> Option<Self>;
}
macro_rules! number {
    ($($t:ty),*) => {$(
        impl Kept for $t {
            fn put(&self, to: &mut Vec<u8>) {
                to.extend_from_slice(&self.to_le_bytes());
            }
            fn get(from: &mut &[u8]) -> Option<Self> {
                let (a, rest) = from.split_first_chunk()?;
                *from = rest;
                Some(<$t>::from_le_bytes(*a))
            }
        }
    )*};
}
number!(u8, u32, u64, f32);

/// Every field, one after the other.
macro_rules! kept {
    ($t:ty { $($f:ident),* }) => {
        impl crate::keep::Kept for $t {
            fn put(&self, to: &mut Vec<u8>) {
                $(crate::keep::Kept::put(&self.$f, to);)*
            }
            fn get(from: &mut &[u8]) -> Option<Self> {
                Some(Self { $($f: crate::keep::Kept::get(from)?),* })
            }
        }
    };
}
pub(crate) use kept;

impl Kept for usize {
    fn put(&self, to: &mut Vec<u8>) {
        (*self as u64).put(to);
    }
    fn get(from: &mut &[u8]) -> Option<Self> {
        u64::get(from)?.try_into().ok()
    }
}
impl Kept for Vec3 {
    fn put(&self, to: &mut Vec<u8>) {
        self.to_array().put(to);
    }
    fn get(from: &mut &[u8]) -> Option<Self> {
        <[f32; 3]>::get(from).map(Vec3::from)
    }
}
impl<A: Kept, B: Kept> Kept for (A, B) {
    fn put(&self, to: &mut Vec<u8>) {
        self.0.put(to);
        self.1.put(to);
    }
    fn get(from: &mut &[u8]) -> Option<Self> {
        Some((A::get(from)?, B::get(from)?))
    }
}
impl<T: Kept, const N: usize> Kept for [T; N] {
    fn put(&self, to: &mut Vec<u8>) {
        self.iter().for_each(|t| t.put(to));
    }
    fn get(from: &mut &[u8]) -> Option<Self> {
        let all = [(); N].map(|_| T::get(from));
        all.iter().all(Option::is_some).then(|| all.map(Option::unwrap))
    }
}
impl<T: Kept> Kept for Option<T> {
    fn put(&self, to: &mut Vec<u8>) {
        (self.is_some() as u8).put(to);
        self.iter().for_each(|t| t.put(to));
    }
    fn get(from: &mut &[u8]) -> Option<Self> {
        if u8::get(from)? == 0 { Some(None) } else { T::get(from).map(Some) }
    }
}
impl<T: Kept> Kept for Vec<T> {
    fn put(&self, to: &mut Vec<u8>) {
        self.len().put(to);
        self.iter().for_each(|t| t.put(to));
    }
    fn get(from: &mut &[u8]) -> Option<Self> {
        let n = usize::get(from)?;
        // nothing takes less than a byte
        if n > from.len() {
            return None;
        }
        let mut all = Vec::with_capacity(n.min(from.len() / size_of::<T>().max(1) + 1));
        for _ in 0..n {
            all.push(T::get(from)?);
        }
        Some(all)
    }
}

fn sum(bytes: &[u8]) -> u64 {
    let mix = |h: u64, w: u64| (h ^ w).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    let mut words = bytes.chunks_exact(8);
    let h = words.by_ref().fold(bytes.len() as u64, |h, w| mix(h, u64::from_le_bytes(w.try_into().unwrap())));
    words.remainder().iter().fold(h, |h, b| mix(h, *b as u64))
}
fn head(bytes: &[u8]) -> [u8; HEAD] {
    let mut h = [0; HEAD];
    h[..8].copy_from_slice(&MARK);
    h[8..16].copy_from_slice(&env!("STAGE_SOURCES").parse::<u64>().unwrap_or(0).to_le_bytes());
    h[16..24].copy_from_slice(&(bytes.len() as u64).to_le_bytes());
    h[24..].copy_from_slice(&sum(bytes).to_le_bytes());
    h
}
/// Is there a file of these sources? The rest of it is looked at when it is read.
pub(crate) fn there(file: &Path) -> bool {
    use std::io::Read;
    let mut h = [0; HEAD];
    std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut h)).is_ok() && h[..16] == head(&[])[..16]
}

/// Every corner of every triangle is there.
fn whole(r: &Raw) -> bool {
    r.nrm.len() == r.pos.len() && r.idx.iter().all(|i| (*i as usize) < r.pos.len())
}
pub(crate) fn write(people: &[Asset; 2]) -> Vec<u8> {
    let mut all = vec![0; HEAD];
    people.iter().for_each(|a| a.put(&mut all));
    let h = head(&all[HEAD..]);
    all[..HEAD].copy_from_slice(&h);
    all
}
/// The two of them, if every bit is right.
pub(crate) fn read(all: &[u8]) -> Option<[Asset; 2]> {
    let (h, mut rest) = all.split_at_checked(HEAD)?;
    if h != head(rest) {
        return None;
    }
    let a = Asset::get(crate::cast::prisoner(), &mut rest)?;
    let b = Asset::get(crate::cast::inspector(), &mut rest)?;
    let fits = |a: &Asset| a.raws().into_iter().all(whole);
    (rest.is_empty() && fits(&a) && fits(&b)).then_some([a, b])
}
/// Beside the old file first, so that there is never half a one. It can be made again, so nobody waits for the disk.
pub(crate) fn store(file: &Path, all: &[u8]) -> std::io::Result<()> {
    let new = file.with_extension("new");
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(&new, all)?;
    std::fs::rename(&new, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work::Model;

    #[test]
    fn people_come_off_the_disk_as_they_were() {
        let m = Model::rough();
        let all = write(&m.cast);
        let back = read(&all).expect("it can be read");
        assert_eq!(write(&back), all, "nothing is lost and nothing added");
        // whatever happened to it, it is never taken for good
        for k in [0, 9, 17, 25, HEAD, all.len() / 2, all.len() - 1] {
            let mut bad = all.clone();
            bad[k] ^= 4;
            assert!(read(&bad).is_none(), "byte {k}");
        }
        for n in [0, 5, HEAD, all.len() / 3, all.len() - 1] {
            assert!(read(&all[..n]).is_none(), "cut off after {n}");
        }
        // even if the sum is right
        for n in [HEAD + 3, all.len() / 3, all.len() - 1] {
            let mut cut = all[..n].to_vec();
            let h = head(&cut[HEAD..]);
            cut[..HEAD].copy_from_slice(&h);
            assert!(read(&cut).is_none(), "cut off after {n} with a sum");
        }
    }
}
