//! Gives every state of the sources a number. People that were sculpted by other sources are not taken off the disk.
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

fn main() {
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo says where"));
    let (src, lock) = (here.join("src"), here.join("../../Cargo.lock"));
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed={}", lock.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&src)
        .expect("the sources are there")
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .collect();
    files.sort();
    files.push(lock);
    let mut h = DefaultHasher::new();
    for f in files {
        std::fs::read(f).unwrap_or_default().hash(&mut h);
    }
    std::env::var("TARGET").unwrap_or_default().hash(&mut h);
    println!("cargo:rustc-env=STAGE_SOURCES={}", h.finish());
}
