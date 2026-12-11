//! Compile the popup models once for both hosts. The artwork generator writes closed
//! polygons in hundredths of a unit. Store those exact coordinates instead of shipping
//! the SVG text and parsing it for every layer of every animation frame.
use std::fmt::Write;
use std::{env, fs, path::PathBuf};

fn hundredths(s: &str) -> i16 {
    let (whole, fraction) = s.split_once('.').unwrap();
    assert_eq!(fraction.len(), 2);
    format!("{whole}{fraction}").parse().unwrap()
}

fn main() {
    let assets = PathBuf::from("../assets");
    println!("cargo:rerun-if-changed={}", assets.display());
    let mut files: Vec<_> = fs::read_dir(assets).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    let mut code = String::new();
    let mut originals = String::new();
    for path in files {
        let file = path.file_name().unwrap().to_str().unwrap();
        let Some(name) = file.strip_prefix("header-").and_then(|s| s.strip_suffix(".svg")) else { continue };
        let id = name.replace('-', "_").to_uppercase();
        let svg = fs::read_to_string(&path).unwrap();
        writeln!(code, "const {id}: Picture = &[").unwrap();
        // The fixed format emitted by tools/header_art.py, including holes in each path.
        for path in svg.split("<path ").skip(1) {
            let (name, data) = path.strip_prefix("data-tone=\"").unwrap().split_once("\" d=\"").unwrap();
            let (data, _) = data.split_once("\"/>").unwrap();
            write!(code, "({name:?}, &[").unwrap();
            for polygon in data.split_terminator('Z') {
                code.push_str("&[");
                for point in polygon.strip_prefix('M').unwrap().split('L') {
                    let (x, y) = point.split_once(' ').unwrap();
                    write!(code, "({},{}),", hundredths(x), hundredths(y)).unwrap();
                }
                code.push_str("],");
            }
            code.push_str("]),\n");
        }
        code.push_str("];\n");
        writeln!(originals, "({id}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../assets/{file}\"))),").unwrap();
    }
    writeln!(code, "#[cfg(test)] const ORIGINALS: &[(Picture, &str)] = &[{originals}];").unwrap();
    fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("pictures.rs"), code).unwrap();
}
