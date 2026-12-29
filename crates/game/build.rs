//! Lists the content files, so that a new one is picked up without being named anywhere.

#[path = "src/icon.rs"]
mod icon;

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
    // Asked for now and not when this was compiled: a target folder may be shared with another checkout.
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = here.join("../..").canonicalize().unwrap();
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
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    fs::write(out.join("content.rs"), code).unwrap();

    // The icon and the description Windows shows for the program file.
    println!("cargo::rerun-if-changed=src/icon.rs");
    println!("cargo::rerun-if-changed=build.rs");
    let target = std::env::var("TARGET").unwrap();
    if target == "x86_64-pc-windows-gnu" {
        fs::write(out.join("icon.ico"), ico(&[16, 24, 32, 48, 64, 256])).unwrap();
        let v = env!("CARGO_PKG_VERSION");
        let commas = v.replace('.', ",");
        let rc = format!(
            r#"1 ICON "icon.ico"
1 VERSIONINFO
FILEVERSION {commas},0
PRODUCTVERSION {commas},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "The Interpreter"
      VALUE "ProductName", "The Interpreter"
      VALUE "FileVersion", "{v}"
      VALUE "ProductVersion", "{v}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
        );
        fs::write(out.join("game.rc"), rc).unwrap();
        let done = std::process::Command::new("x86_64-w64-mingw32-windres")
            .current_dir(&out)
            .args(["game.rc", "-O", "coff", "-o", "game.o"])
            .status();
        if done.is_ok_and(|s| s.success()) {
            println!("cargo::rustc-link-arg-bins={}", out.join("game.o").display());
        } else {
            println!("cargo::warning=no windres: the program will have no icon");
        }
    }
}

/// An icon file holding one picture for each size.
fn ico(sizes: &[usize]) -> Vec<u8> {
    let pictures: Vec<Vec<u8>> = sizes
        .iter()
        .map(|n| {
            let rgba = icon::draw(*n);
            if *n >= 256 {
                let mut png = vec![];
                let mut e = png::Encoder::new(&mut png, *n as u32, *n as u32);
                e.set_color(png::ColorType::Rgba);
                e.set_depth(png::BitDepth::Eight);
                e.write_header().unwrap().write_image_data(&rgba).unwrap();
                return png;
            }
            // Small ones the old way: a bitmap from the bottom up, and an empty mask.
            let mut b = vec![];
            for x in [40u32, *n as u32, *n as u32 * 2] {
                b.extend(x.to_le_bytes());
            }
            b.extend([1, 0, 32, 0]);
            b.extend([0; 24]);
            for row in rgba.chunks(n * 4).rev() {
                b.extend(row.chunks(4).flat_map(|c| [c[2], c[1], c[0], c[3]]));
            }
            b.extend(vec![0; n.div_ceil(32) * 4 * n]);
            b
        })
        .collect();
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len();
    for (n, p) in sizes.iter().zip(&pictures) {
        let small = if *n >= 256 { 0 } else { *n as u8 };
        out.extend([small, small, 0, 0, 1, 0, 32, 0]);
        out.extend((p.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += p.len();
    }
    out.extend(pictures.concat());
    out
}
