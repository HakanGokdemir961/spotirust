use std::{env, fs, path::PathBuf, process::Command};

fn resource_compiler() -> PathBuf {
    if let Some(rc) = env::var_os("RC") {
        return rc.into();
    }
    let sdk = env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
                .join("Windows Kits/10")
        });
    fs::read_dir(sdk.join("bin"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into())
}

fn main() {
    println!("cargo:rerun-if-changed=assets/spotirust.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-env-changed=WindowsSdkDir");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    let script = out.join("spotirust.rc");
    let res = out.join("spotirust.res");
    fs::write(
        &script,
        format!(
            r#"
101 ICON "assets/spotirust.ico"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Spotirust"
      VALUE "FileVersion", "{version}"
      VALUE "OriginalFilename", "spotirust.exe"
      VALUE "ProductName", "Spotirust"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
        ),
    )
    .unwrap();
    let status = Command::new(resource_compiler())
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(script)
        .status()
        .expect("Windows SDK resource compiler (rc.exe) required");
    assert!(status.success(), "Windows resource compilation failed");
    println!("cargo:rustc-link-arg={}", res.display());
}
