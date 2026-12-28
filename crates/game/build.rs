//! Lists the content files, so that a new one is picked up without being named anywhere.

use std::fs;
use std::path::{Path, PathBuf};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    println!("cargo::rerun-if-changed={}", dir.display());
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|x| x == "txt") {
            out.push(p);
        }
    }
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let mut files = vec![];
    collect(&root.join("content"), &mut files);
    if files.is_empty() {
        files.push(root.join("crates/sim/tests/fixtures/practice.txt"));
    }
    files.sort();
    let mut code = String::from("&[\n");
    for f in &files {
        let name = f.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/");
        // The path is only used while building. The name is what the game sees.
        code += &format!("({name:?}, include_str!({:?})),\n", f.display().to_string().replace(r"\\?\", ""));
    }
    code += "]\n";
    fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("content.rs"), code).unwrap();
}
