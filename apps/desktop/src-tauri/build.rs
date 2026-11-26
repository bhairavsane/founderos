const COMCTL_PKT: &str = "6595b64144ccf1df";

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        tauri_build::build();
        return;
    }

    // Omit manifest from tauri-build (which only links bins) so binaries, --lib tests,
    // and integration tests all share one Common-Controls v6 manifest without duplicates.
    let attrs = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
    tauri_build::try_build(attrs).expect("tauri_build failed");

    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR missing"));
    let manifest_path = write_common_controls_manifest(&out_dir);

    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => {
            println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
            println!(
                "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
                manifest_path.display()
            );
        }
        Ok("gnu") => link_gnu_manifest(&out_dir, &manifest_path),
        _ => {}
    }
}

fn write_common_controls_manifest(out_dir: &std::path::Path) -> std::path::PathBuf {
    let manifest_path = out_dir.join("common-controls-v6.manifest");
    let manifest = format!(
        r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="{COMCTL_PKT}" language="*" />
    </dependentAssembly>
  </dependency>
</assembly>
"#
    );
    std::fs::write(&manifest_path, manifest).expect("write manifest");
    manifest_path
}

fn link_gnu_manifest(out_dir: &std::path::Path, manifest_path: &std::path::Path) {
    let rc_path = out_dir.join("common-controls-v6.rc");
    let obj_path = out_dir.join("common-controls-v6.o");
    let manifest_escaped = manifest_path.to_string_lossy().replace('\\', "/");
    std::fs::write(&rc_path, format!("1 24 \"{manifest_escaped}\"\n")).expect("write rc");

    let mut windres_ok = false;
    for tool in ["windres", "x86_64-w64-mingw32-windres", "llvm-windres"] {
        if let Ok(status) = std::process::Command::new(tool)
            .args([
                "--input",
                &rc_path.to_string_lossy(),
                "--output",
                &obj_path.to_string_lossy(),
                "--output-format=coff",
            ])
            .status()
        {
            if status.success() {
                windres_ok = true;
                break;
            }
        }
    }
    assert!(windres_ok, "windres failed to compile Windows manifest");
    println!("cargo:rustc-link-arg={}", obj_path.display());
}
