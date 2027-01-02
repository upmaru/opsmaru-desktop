//! Links the library that `scripts/ghostty-vt.py` built. Nothing is downloaded
//! or compiled here.
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

const HOW: &str = "Run: python3 scripts/ghostty-vt.py fetch && python3 scripts/ghostty-vt.py build";

fn digest(path: &Path) -> String {
    let data = fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn main() {
    let target = env::var("TARGET").unwrap();
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let script = root.join("scripts/ghostty-vt.py");
    let place = root.join(".engine").join(&target);
    let library = place.join("libghostty-vt.a");
    let record = place.join("record");
    for path in [&script, &library, &record] {
        println!("cargo::rerun-if-changed={}", path.display());
    }
    let Ok(have) = fs::read_to_string(&record) else {
        println!("cargo::error=The terminal engine is not built for {target}. {HOW}");
        return;
    };
    if have.lines().next() != Some(&format!("recipe {}", digest(&script))) {
        println!(
            "cargo::error=The terminal engine was built by another version of the script. {HOW}"
        );
        return;
    }
    if !library.is_file() || have.lines().nth(1) != Some(&format!("library {}", digest(&library))) {
        println!(
            "cargo::error=The library of the terminal engine is not the one that was built. {HOW}"
        );
        return;
    }
    println!("cargo::rustc-link-search=native={}", place.display());
    println!("cargo::rustc-link-lib=static=ghostty-vt");
}
