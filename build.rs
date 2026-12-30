use std::{env, fs, path::PathBuf, process::Command};

fn hook() {
    println!("cargo:rerun-if-changed=hook/src");
    println!("cargo:rerun-if-changed=hook/Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=.cargo/config.toml");
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let target = root.join("target").join("hook");
    let status = Command::new(env::var("CARGO").unwrap())
        .args(["build", "-p", "rdi-hook", "--release", "--target-dir"])
        .arg(&target)
        .current_dir(&root)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTFLAGS")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .status()
        .expect("cannot build rdi-hook");
    assert!(status.success(), "rdi-hook build failed");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("rdi_hook.dll");
    fs::copy(target.join("release").join("rdi_hook.dll"), out).expect("rdi_hook.dll missing");
}

const LATE: [&str; 4] = ["crypt32", "d3d11", "dcomp", "mfplat"];

fn late() {
    for dll in LATE {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}.dll");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
}

const KINDS: [&str; 7] = ["icons", "folder", "note", "photos", "slideshow", "live", "settings"];

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        hook();
        late();
        let mut r = winresource::WindowsResource::new();
        r.set_icon_with_id("assets/icon.ico", "1");
        for (i, kind) in KINDS.iter().enumerate() {
            let file = format!("assets/kinds/{kind}.ico");
            println!("cargo:rerun-if-changed={file}");
            r.set_icon_with_id(&file, &(101 + i).to_string());
        }
        r.set("ProductName", "Rust Desktop Icons");
        r.set_manifest_file("assets/app.manifest");
        r.compile().expect("resource compilation failed");
    }
}
