use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

/// A distribution is an optional set of prebuilt archives. The empty set is
/// also a fully functional host and requires no guest toolchain or assets.
fn distribution() -> String {
    println!("cargo:rerun-if-env-changed=WGSS_PURE_CLIENT");
    if env::var("WGSS_PURE_CLIENT").as_deref() == Ok("1") {
        return "&[]".into();
    }

    let root = Path::new("../official plugins");
    let manifest = root.join("distribution.json");
    println!("cargo:rerun-if-changed={}", manifest.display());
    if !manifest.is_file() {
        return "&[]".into();
    }

    let data = fs::read(&manifest).expect("read distribution.json");
    let spec: serde_json::Value = serde_json::from_slice(&data).expect("parse distribution.json");
    let packages = spec["packages"]
        .as_array()
        .expect("expected a packages array");
    let root = root.canonicalize().expect("distribution directory");
    let mut table = String::from("&[");
    for entry in packages {
        let name = entry.as_str().expect("expected a package path");
        let path = Path::new(name);
        assert!(
            path.components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
                && name.ends_with(".wgss-plugin")
                && !name.chars().any(char::is_control),
            "invalid distribution package path: {name:?}"
        );
        let path = root.join(path);
        println!("cargo:rerun-if-changed={}", path.display());
        if !path.is_file() {
            println!("cargo:warning=Skipping missing distribution package {name}");
            continue;
        }
        let file = path.canonicalize().expect("resolve distribution package");
        assert!(
            file.starts_with(&root),
            "package outside distribution: {name}"
        );
        let bytes = fs::read(&file).expect("read distribution package");
        let hash = format!("{:x}", Sha256::digest(bytes));
        table.push_str(&format!(
            "Bundled {{ name: {name:?}, key: {hash:?}, bytes: include_bytes!({file:?}) }},\n"
        ));
    }
    table.push(']');
    table
}

fn main() {
    let out = env::var_os("OUT_DIR").unwrap();
    fs::write(Path::new(&out).join("distribution.rs"), distribution()).unwrap();

    // The mobile entry point needs a cdylib. On Windows an empty export
    // list otherwise makes MinGW export all Rust symbols, overflowing PE ordinals.
    if env::var("TARGET").unwrap().ends_with("-windows-gnu") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,--exclude-all-symbols");
    }
    tauri_build::build()
}
