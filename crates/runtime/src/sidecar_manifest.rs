use crate::error::RuntimeError;
use crate::model_downloader::{DownloadProgress, ModelDownloader};
use crate::model_manifest::ModelArtifact;
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio::sync::mpsc;

pub const LLAMA_CPP_RELEASE: &str = "b12973";

/// Returns the pinned official `llama.cpp` runtime binary archive for the current OS and CPU architecture.
pub fn llama_cpp_runtime_artifact() -> Option<ModelArtifact> {
    let base = format!("https://github.com/ggml-org/llama.cpp/releases/download/{LLAMA_CPP_RELEASE}");
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    let spec = Some((
        "llama-cpp-win-x64.zip",
        "llama-b12973-bin-win-cpu-x64.zip",
        25_598_826u64,
        "617e10f8d9ad0029660fa2507c330e2141f98fb29c8712af6f4e4af7a2b3785f",
    ));
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    let spec = Some((
        "llama-cpp-win-arm64.zip",
        "llama-b12973-bin-win-cpu-arm64.zip",
        13_534_229u64,
        "2320f956b28cd5cca150f891c1b1ad28c1d24637c45170a4ac4ebe984e7140b5",
    ));
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let spec = Some((
        "llama-cpp-macos-arm64.tar.gz",
        "llama-b12973-bin-macos-arm64.tar.gz",
        17_065_928u64,
        "532a020383a8f6a6431a5ea84bf8c65e5cfa8e6be6a89d1f6ef40d5a283b366e",
    ));
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    let spec = Some((
        "llama-cpp-macos-x64.tar.gz",
        "llama-b12973-bin-macos-x64.tar.gz",
        12_778_121u64,
        "2a80b40f2e5aab0fea20d3bd06e9ab3cae88188d15dcc2d5957609b08b2365b3",
    ));
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let spec = Some((
        "llama-cpp-linux-x64.tar.gz",
        "llama-b12973-bin-ubuntu-x64.tar.gz",
        23_770_836u64,
        "ab43171d0d7abe93d89c5eb87f4e0979ed1f576a151e60ffda3562d6fd347b04",
    ));
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    let spec = Some((
        "llama-cpp-linux-arm64.tar.gz",
        "llama-b12973-bin-ubuntu-arm64.tar.gz",
        19_311_484u64,
        "465f5a667489d0f5505cafe40157e19b85d41cc1850cf3cac4d8e5189933d265",
    ));
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
    )))]
    let spec: Option<(&str, &str, u64, &str)> = None;

    spec.map(|(fname, remote_name, sz, sha)| ModelArtifact {
        name: "llama-cpp-runtime".into(),
        repo_commit: LLAMA_CPP_RELEASE.into(),
        filename: fname.into(),
        url: format!("{base}/{remote_name}"),
        size_bytes: sz,
        expected_sha256: sha.into(),
        engine_version: format!("llama.cpp-{LLAMA_CPP_RELEASE}"),
    })
}

fn sidecar_exe_name() -> &'static str {
    if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    }
}

fn find_binary_bounded(dir: &Path, filename: &str, depth: usize) -> Option<PathBuf> {
    let direct = dir.join(filename);
    if direct.is_file() {
        return Some(direct);
    }
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_binary_bounded(&p, filename, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

/// Discovers `llama-server` under `~/.nodra/bin/llama-cpp`, app resource dirs, or `PATH`.
pub fn discover_sidecar_binary() -> Option<PathBuf> {
    let exe_name = sidecar_exe_name();
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let base = PathBuf::from(home).join(".nodra").join("bin");
        for root in [base.join("llama-cpp"), base] {
            if let Some(found) = find_binary_bounded(&root, exe_name, 3) {
                return Some(found);
            }
        }
    }

    if let Ok(cur_exe) = std::env::current_exe() {
        if let Some(exe_dir) = cur_exe.parent() {
            for candidate_dir in [
                exe_dir.to_path_buf(),
                exe_dir.join("resources"),
                exe_dir.join("..").join("Resources"),
            ] {
                if let Some(found) = find_binary_bounded(&candidate_dir, exe_name, 2) {
                    return Some(found);
                }
            }
        }
    }

    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let p = dir.join(exe_name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn extract_runtime_archive(archive_path: &Path, extract_dir: &Path) -> Result<(), RuntimeError> {
    let is_zip = archive_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("zip"))
        .unwrap_or(false);

    let mut cmd = Command::new("tar");
    if is_zip {
        cmd.args([
            "-xf",
            &archive_path.to_string_lossy(),
            "-C",
            &extract_dir.to_string_lossy(),
        ]);
    } else {
        cmd.args([
            "-xzf",
            &archive_path.to_string_lossy(),
            "-C",
            &extract_dir.to_string_lossy(),
        ]);
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }

    let tar_ok = cmd.status().map(|s| s.success()).unwrap_or(false);
    if tar_ok {
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    if is_zip {
        use std::os::windows::process::CommandExt;
        let arc_esc = archive_path.to_string_lossy().replace('\'', "''");
        let dst_esc = extract_dir.to_string_lossy().replace('\'', "''");
        let mut ps = Command::new("powershell");
        ps.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("Expand-Archive -LiteralPath '{arc_esc}' -DestinationPath '{dst_esc}' -Force"),
        ]);
        ps.creation_flags(0x08000000);
        let status = ps
            .status()
            .map_err(|e| RuntimeError::Inference(format!("Failed extracting runtime archive: {e}")))?;
        if status.success() {
            return Ok(());
        }
    }

    Err(RuntimeError::Inference(
        "Failed extracting local AI runtime archive.".into(),
    ))
}

#[cfg(unix)]
fn ensure_executable_bit(bin: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = std::fs::metadata(bin) {
        let mut perms = meta.permissions();
        let mode = perms.mode() | 0o755;
        perms.set_mode(mode);
        let _ = std::fs::set_permissions(bin, perms);
    }
}

/// Ensures `llama-server` is installed under `nodra_root/bin/llama-cpp`, downloading and
/// SHA-256 verifying the official release archive if needed.
pub async fn ensure_sidecar_runtime_installed(
    nodra_root: &Path,
    progress_tx: Option<mpsc::UnboundedSender<DownloadProgress>>,
) -> Result<PathBuf, RuntimeError> {
    if let Some(existing) = discover_sidecar_binary() {
        return Ok(existing);
    }
    let artifact = llama_cpp_runtime_artifact().ok_or_else(|| {
        RuntimeError::Inference("Automatic local AI runtime is unavailable on this OS.".into())
    })?;
    let bin_root = nodra_root.join("bin");
    let extract_dir = bin_root.join("llama-cpp");
    std::fs::create_dir_all(&extract_dir)
        .map_err(|e| RuntimeError::Inference(format!("Failed creating runtime dir: {e}")))?;
    ModelDownloader::ensure_disk_space(&bin_root, artifact.size_bytes.saturating_mul(3))?;

    let downloader = ModelDownloader::new(bin_root);
    let (_keep, cancel_rx) = tokio::sync::watch::channel(false);
    let archive_path = downloader
        .download_file(&artifact, progress_tx, cancel_rx)
        .await?;

    let valid = ModelDownloader::verify_file_sha256(&archive_path, &artifact.expected_sha256)?;
    if !valid {
        let _ = std::fs::remove_file(&archive_path);
        return Err(RuntimeError::Inference(
            "SHA-256 verification failed for local AI runtime archive.".into(),
        ));
    }

    let arc_c = archive_path.clone();
    let dst_c = extract_dir.clone();
    let extract_res = tokio::task::spawn_blocking(move || extract_runtime_archive(&arc_c, &dst_c))
        .await
        .map_err(|e| RuntimeError::Inference(e.to_string()))?;
    let _ = std::fs::remove_file(&archive_path);
    extract_res?;

    let found = find_binary_bounded(&extract_dir, sidecar_exe_name(), 3)
        .or_else(discover_sidecar_binary)
        .ok_or_else(|| {
            RuntimeError::Inference(
                "Local AI runtime extracted, but llama-server binary was not found.".into(),
            )
        })?;

    #[cfg(unix)]
    ensure_executable_bit(&found);

    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn llama_cpp_runtime_artifact_matches_current_platform_and_is_https() {
        if let Some(art) = llama_cpp_runtime_artifact() {
            assert!(art.url.starts_with("https://"));
            assert_eq!(art.expected_sha256.len(), 64);
            assert!(art.expected_sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(art.size_bytes > 5_000_000);
        }
    }

    #[test]
    fn find_binary_bounded_finds_nested_sidecar() {
        let root = std::env::temp_dir().join(format!("nodra_sidecar_find_{}", uuid::Uuid::new_v4()));
        let nested = root.join("llama-b12973").join("bin");
        std::fs::create_dir_all(&nested).unwrap();
        let bin_path = nested.join(sidecar_exe_name());
        std::fs::write(&bin_path, b"bin").unwrap();
        let found = find_binary_bounded(&root, sidecar_exe_name(), 3);
        assert_eq!(found, Some(bin_path));
        let _ = std::fs::remove_dir_all(&root);
    }
}
