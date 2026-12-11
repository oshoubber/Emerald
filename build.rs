use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let icon = root.join("assets/emerald.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed={}", root.join("build.rs").display());
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = out.join("emerald.rc");
    let res = out.join("emerald.res");
    let version = env!("CARGO_PKG_VERSION");
    let numeric = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH"),
    );
    fs::write(
        &source,
        format!(
            r#"1 ICON "{}"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "Emerald"
            VALUE "FileVersion", "{version}"
            VALUE "OriginalFilename", "Emerald.exe"
            VALUE "ProductName", "Emerald"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#,
            icon.to_string_lossy().replace('\\', "/")
        ),
    )
    .unwrap();
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let mut candidates: Vec<_> = fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    candidates.sort();
    let rc = candidates.pop().unwrap_or_else(|| "rc.exe".into());
    assert!(
        Command::new(rc)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res)
            .arg(source)
            .status()
            .expect("Windows SDK resource compiler is required to embed Emerald's icon")
            .success()
    );
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
