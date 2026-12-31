use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(kits_bin)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    candidates.sort();
    candidates.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../packaging/windows/cat-cursor.ico");
    println!("cargo:rerun-if-changed=../../target/release/cat-cursor.exe");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("../../packaging/windows/cat-cursor.ico");
    let ico_abs = match std::fs::canonicalize(&ico_path) {
        Ok(p) => p,
        Err(_) => return,
    };
    let ico_str = ico_abs
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "\\\\");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_file = out_dir.join("cat_setup_icon.rc");
    let res_file = out_dir.join("cat_setup_icon.res");

    if std::fs::write(&rc_file, format!("1 ICON \"{ico_str}\"\n")).is_err() {
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        return;
    };

    if let Ok(s) = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
    {
        if s.success() {
            println!(
                "cargo:rustc-link-arg-bin=cat-cursor-setup={}",
                res_file.display()
            );
        }
    }
}
