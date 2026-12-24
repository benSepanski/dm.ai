//! Build script shared by the rulesets: copies the rules data into the build
//! with the whitespace between JSON tokens removed. The files stay readable
//! in the repo and small in the browser bundle.
#![allow(clippy::disallowed_methods)] // Cargo passes a build script its paths only this way.

use std::{env, fs, path::Path};

fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    let out = env::var("OUT_DIR").expect("cargo sets it");
    let package = env::var("CARGO_PKG_NAME").expect("cargo sets it");
    let system = package.trim_start_matches("ruleset-");
    let dir = Path::new(&root).join("../../rules-data").join(system);
    println!("cargo:rerun-if-changed=../embed_rules.rs");
    println!("cargo:rerun-if-changed={}", dir.display());
    for entry in fs::read_dir(&dir).expect("rules data").flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            let text = fs::read_to_string(&path).expect("readable rules data");
            let to = Path::new(&out).join(entry.file_name());
            fs::write(to, compact(&text)).expect("writable build directory");
        }
    }
}

/// The same JSON without the whitespace outside its strings.
fn compact(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut quoted, mut escaped) = (false, false);
    for c in json.chars() {
        if quoted || !c.is_ascii_whitespace() {
            out.push(c);
        }
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ => {}
        }
    }
    out
}
