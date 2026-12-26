use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/cardlift.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR must be set"));
    let res_path = out_dir.join("app_icon.res");

    let status = Command::new("windres")
        .args(["assets/app.rc", "-O", "coff", "-o"])
        .arg(&res_path)
        .status()
        .expect("failed to run windres to embed Windows .exe icon");

    assert!(status.success(), "windres exited with {status}");
    println!(
        "cargo:rustc-link-arg-bin=CardLift={}",
        res_path.display()
    );
}
