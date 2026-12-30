use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    for file in ["icons.rc", "window.ico", "tray.ico"] {
        println!("cargo:rerun-if-changed=assets/{file}");
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("icons.res");
    let sdk = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let compiler = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|file| file.is_file())
        .max()
        .unwrap_or_else(|| PathBuf::from("rc.exe"));
    let status = Command::new(compiler)
        .current_dir("assets")
        .arg("/fo")
        .arg(&output)
        .arg("icons.rc")
        .status()
        .expect("Windows SDK resource compiler required");
    assert!(status.success(), "Failed to compile icons");
    println!("cargo:rustc-link-arg={}", output.display());
}
