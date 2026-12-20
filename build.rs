use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let Some(rc_path) = find_rc_exe() else {
        println!("cargo:warning=rc.exe not found; skipping embedded Windows icon resource.");
        return;
    };

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_path = out_dir.join("app.res");

    let status = Command::new(&rc_path)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg("assets/app.rc")
        .status();

    match status {
        Ok(s) if s.success() && res_path.exists() => {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        }
        Ok(s) => {
            println!("cargo:warning=rc.exe exited with {s}; skipping embedded icon.");
        }
        Err(e) => {
            println!("cargo:warning=Failed to invoke rc.exe: {e}");
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where").arg("rc.exe").output() {
        if out.status.success() {
            if let Some(first) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    let kits_bin = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits_bin) {
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.exists())
            .collect();
        candidates.sort();
        return candidates.pop();
    }
    None
}
