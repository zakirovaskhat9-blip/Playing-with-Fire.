fn main() {
    println!("cargo:rerun-if-changed=PlayingWithFire.ico");
    println!("cargo:rerun-if-changed=fire.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let res = dir.join("fire.res");
    let mut rc = std::path::PathBuf::from("rc.exe");
    if let Ok(entries) = std::fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin") {
        if let Some(exe) = entries
            .flatten()
            .map(|d| d.path().join(r"x64\rc.exe"))
            .filter(|p| p.exists())
            .max()
        {
            rc = exe
        }
    }
    let status = std::process::Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("fire.rc")
        .status()
        .expect("Windows SDK rc.exe required");
    assert!(status.success());
    println!("cargo:rustc-link-arg={}", res.display());
}
