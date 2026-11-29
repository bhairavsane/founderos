use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

static OCRIA_BINARY: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Discovers optional local `liteparse` / `ocria-nano` CLI once (zero cloud calls).
pub fn detect_ocria_binary() -> Option<&'static PathBuf> {
    OCRIA_BINARY.get_or_init(|| {
        let candidates = ["liteparse", "ocria-nano", "ocria"];
        let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).ok();
        if let Some(h) = home {
            let bin_dir = PathBuf::from(h).join(".founderos").join("bin");
            for name in candidates {
                let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
                let p = bin_dir.join(exe);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        let path_var = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path_var) {
            for name in candidates {
                let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
                let p = dir.join(exe);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        None
    }).as_ref()
}

/// Runs local OCRia-nano / LiteParse when available for scanned PDFs and screenshots.
pub fn try_extract_with_ocria(path: &Path) -> Option<String> {
    let bin = detect_ocria_binary()?;
    let mut cmd = Command::new(bin);
    cmd.args(["parse", "--format", "markdown"]).arg(path);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}
