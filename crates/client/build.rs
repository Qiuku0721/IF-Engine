use std::{env, fs, path::PathBuf, process::Command};

// Embed only published packs. A standalone installation never needs the source tree.
fn catalog() {
    let mut items = std::collections::BTreeMap::new();
    for round in 28..=35 {
        let mut root = PathBuf::from(format!("../../art/round{round}"));
        if round == 28 {
            root.push("packs");
        }
        println!("cargo:rerun-if-changed={}", root.display());
        for pack in fs::read_dir(root).unwrap() {
            let dir = pack.unwrap().path();
            if !dir.join("resources.json").is_file() {
                continue;
            }
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_some_and(|x| x == "png") {
                    let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
                    assert!(
                        items.insert(name, path.canonicalize().unwrap()).is_none(),
                        "duplicate art key"
                    );
                }
            }
        }
    }
    let mut code = String::from("match key {");
    for (name, path) in items {
        code.push_str(&format!(
            "{name:?} => Some(include_bytes!({path:?}) as &[u8]),"
        ));
    }
    code.push_str("_ => None }");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("catalog.rs"),
        code,
    )
    .unwrap();
}

fn main() {
    catalog();
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("TARGET").unwrap() != "x86_64-pc-windows-gnu" {
        return;
    }
    // Rust's bundled GCC driver looks for ld.exe. Use LLD for this binary
    // only, without changing how host proc-macro DLLs are linked.
    let output = Command::new(env::var_os("RUSTC").unwrap())
        .args(["--print", "sysroot"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let root = String::from_utf8(output.stdout).unwrap();
    let linker =
        PathBuf::from(root.trim()).join("lib/rustlib/x86_64-pc-windows-gnu/bin/rust-lld.exe");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for dll in ["libgcc_s_seh-1.dll", "libwinpthread-1.dll"] {
        fs::copy(linker.with_file_name(dll), dir.join(dll)).expect("stage bundled LLD runtime");
    }
    fs::copy(linker, dir.join("ld.exe")).expect("stage bundled LLD");
    println!("cargo:rustc-link-arg=-B{}/", dir.display());
}
