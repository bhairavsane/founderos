use crate::error::RuntimeError;
use crate::model_manifest::{ModelArtifact, PinnedModelManifest};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub model_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percentage: f64,
    pub speed_mbps: f64,
    pub status: String,
}

pub struct ModelDownloader {
    models_dir: PathBuf,
    manifest: PinnedModelManifest,
}

impl ModelDownloader {
    pub fn new(models_dir: PathBuf) -> Self {
        std::fs::create_dir_all(&models_dir).unwrap_or_default();
        Self {
            models_dir,
            manifest: PinnedModelManifest::default(),
        }
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    pub fn manifest(&self) -> &PinnedModelManifest {
        &self.manifest
    }

    pub fn is_model_installed(&self, filename: &str) -> bool {
        let path = self.models_dir.join(filename);
        path.exists()
            && std::fs::metadata(&path)
                .map(|m| m.len() > 1024)
                .unwrap_or(false)
    }

    pub fn get_model_path(&self, filename: &str) -> Option<PathBuf> {
        let path = self.models_dir.join(filename);
        if path.exists() {
            Some(path)
        } else {
            None
        }
    }

    pub fn available_disk_bytes(dir: &Path) -> Option<u64> {
        #[cfg(target_os = "windows")]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn GetDiskFreeSpaceExW(
                    lp_directory_name: *const u16,
                    lp_free_bytes_available_to_caller: *mut u64,
                    lp_total_number_of_bytes: *mut u64,
                    lp_total_number_of_free_bytes: *mut u64,
                ) -> i32;
            }
            use std::os::windows::ffi::OsStrExt;
            let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
            let mut free = 0u64;
            let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
            if ok != 0 { return Some(free); }
            None
        }
        #[cfg(not(target_os = "windows"))]
        { let _ = dir; None }
    }

    pub fn ensure_disk_space(dir: &Path, required_bytes: u64) -> Result<(), RuntimeError> {
        if let Some(free) = Self::available_disk_bytes(dir) {
            // Require a small 32 MB safety cushion beyond exact artifact size
            let needed = required_bytes.saturating_add(32 * 1024 * 1024);
            if free < needed {
                let need_mb = (needed as f64 / (1024.0 * 1024.0)).ceil() as u64;
                let free_mb = (free as f64 / (1024.0 * 1024.0)).floor() as u64;
                return Err(RuntimeError::Embedding(format!(
                    "Not enough free disk space: needs {need_mb} MB, only {free_mb} MB available."
                )));
            }
        }
        Ok(())
    }

    pub fn format_io_error(context: &str, err: std::io::Error) -> RuntimeError {
        let disk_full = matches!(err.raw_os_error(), Some(112) | Some(28));
        if disk_full {
            RuntimeError::Embedding("Not enough free disk space to save this model.".to_string())
        } else {
            RuntimeError::Embedding(format!("{context}: {err}"))
        }
    }

    pub fn verify_file_sha256(path: &Path, expected_sha256: &str) -> Result<bool, RuntimeError> {
        let mut file = std::fs::File::open(path).map_err(|e| Self::format_io_error("Failed to open file for checksum", e))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let bytes_read = file.read(&mut buffer).map_err(|e| Self::format_io_error("Read error", e))?;
            if bytes_read == 0 { break; }
            hasher.update(&buffer[..bytes_read]);
        }
        let hex_hash = format!("{:x}", hasher.finalize());
        Ok(hex_hash.eq_ignore_ascii_case(expected_sha256))
    }

    pub fn import_offline_model(&self, source_path: &Path, artifact: &ModelArtifact) -> Result<PathBuf, RuntimeError> {
        if !source_path.exists() {
            return Err(RuntimeError::Embedding(format!("Source path does not exist: {:?}", source_path)));
        }
        if !Self::verify_file_sha256(source_path, &artifact.expected_sha256)? {
            return Err(RuntimeError::Embedding(format!("Checksum mismatch for offline model {}", artifact.name)));
        }
        if !self.models_dir.exists() {
            std::fs::create_dir_all(&self.models_dir).map_err(|e| Self::format_io_error("Failed to create models dir", e))?;
        }
        Self::ensure_disk_space(&self.models_dir, artifact.size_bytes)?;
        let target_path = self.models_dir.join(&artifact.filename);
        std::fs::copy(source_path, &target_path).map_err(|e| Self::format_io_error("Failed to copy model", e))?;
        Ok(target_path)
    }

    pub async fn download_file(
        &self,
        artifact: &ModelArtifact,
        progress_tx: Option<mpsc::UnboundedSender<DownloadProgress>>,
        cancel_rx: tokio::sync::watch::Receiver<bool>,
    ) -> Result<PathBuf, RuntimeError> {
        if !self.models_dir.exists() {
            std::fs::create_dir_all(&self.models_dir).map_err(|e| Self::format_io_error("Failed to create models dir", e))?;
        }
        Self::ensure_disk_space(&self.models_dir, artifact.size_bytes)?;
        let target_path = self.models_dir.join(&artifact.filename);
        crate::parallel_downloader::download_parallel(
            artifact,
            &target_path,
            progress_tx,
            cancel_rx,
        )
        .await
    }

    #[cfg(test)]
    pub async fn simulate_download(
        &self,
        artifact: &ModelArtifact,
        progress_tx: Option<mpsc::UnboundedSender<DownloadProgress>>,
    ) -> Result<PathBuf, RuntimeError> {
        if !self.models_dir.exists() {
            std::fs::create_dir_all(&self.models_dir).map_err(|e| {
                RuntimeError::Embedding(format!("Failed to create models dir: {e}"))
            })?;
        }

        let target_path = self.models_dir.join(&artifact.filename);
        let total = artifact.size_bytes;

        for step in 1..=10 {
            let current = (total / 10) * step;
            let pct = (step as f64) * 10.0;
            if let Some(ref tx) = progress_tx {
                let _ = tx.send(DownloadProgress {
                    model_name: artifact.name.clone(),
                    downloaded_bytes: current,
                    total_bytes: total,
                    percentage: pct,
                    speed_mbps: 45.2,
                    status: if step == 10 {
                        "complete".into()
                    } else {
                        "downloading".into()
                    },
                });
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;
        }

        // Write test weights for unit tests
        std::fs::write(&target_path, vec![0u8; 2048])
            .map_err(|e| RuntimeError::Embedding(format!("Failed to save weights: {e}")))?;

        Ok(target_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_model_downloader_manifest_and_simulation() {
        let temp_dir = std::env::temp_dir().join(format!("nodra_models_{}", std::process::id()));
        let downloader = ModelDownloader::new(temp_dir.clone());
        let artifact = downloader.manifest().embedding_text.clone();
        assert_eq!(artifact.filename, "embeddinggemma-2-q8_0.gguf");
        let (tx, mut rx) = mpsc::unbounded_channel();
        let path = downloader.simulate_download(&artifact, Some(tx)).await.unwrap();
        assert!(path.exists() && downloader.is_model_installed(&artifact.filename));
        let mut count = 0;
        while let Ok(msg) = rx.try_recv() {
            count += 1;
            assert_eq!(msg.model_name, artifact.name);
        }
        assert_eq!(count, 10);
        assert!(ModelDownloader::ensure_disk_space(&temp_dir, u64::MAX / 2).is_err() || cfg!(not(target_os = "windows")));
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
