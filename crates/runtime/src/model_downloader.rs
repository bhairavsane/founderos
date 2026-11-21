use crate::error::RuntimeError;
use crate::model_manifest::{ModelArtifact, PinnedModelManifest};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize)]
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
        path.exists() && std::fs::metadata(&path).map(|m| m.len() > 1024).unwrap_or(false)
    }

    pub fn get_model_path(&self, filename: &str) -> Option<PathBuf> {
        let path = self.models_dir.join(filename);
        if path.exists() {
            Some(path)
        } else {
            None
        }
    }

    pub fn verify_file_sha256(path: &Path, expected_sha256: &str) -> Result<bool, RuntimeError> {
        let mut file = std::fs::File::open(path)
            .map_err(|e| RuntimeError::Embedding(format!("Failed to open file for checksum: {e}")))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];

        loop {
            let bytes_read = file
                .read(&mut buffer)
                .map_err(|e| RuntimeError::Embedding(format!("Read error: {e}")))?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        let result = hasher.finalize();
        let hex_hash = format!("{:x}", result);
        Ok(hex_hash.eq_ignore_ascii_case(expected_sha256))
    }

    pub fn import_offline_model(
        &self,
        source_path: &Path,
        artifact: &ModelArtifact,
    ) -> Result<PathBuf, RuntimeError> {
        if !source_path.exists() {
            return Err(RuntimeError::Embedding(format!("Source path does not exist: {:?}", source_path)));
        }

        let is_valid = Self::verify_file_sha256(source_path, &artifact.expected_sha256)?;
        if !is_valid {
            return Err(RuntimeError::Embedding(format!(
                "Checksum mismatch for offline model {}",
                artifact.name
            )));
        }

        if !self.models_dir.exists() {
            std::fs::create_dir_all(&self.models_dir)
                .map_err(|e| RuntimeError::Embedding(format!("Failed to create models dir: {e}")))?;
        }

        let target_path = self.models_dir.join(&artifact.filename);
        std::fs::copy(source_path, &target_path)
            .map_err(|e| RuntimeError::Embedding(format!("Failed to copy model: {e}")))?;

        Ok(target_path)
    }

    pub async fn download_file(
        &self,
        artifact: &ModelArtifact,
        progress_tx: Option<mpsc::UnboundedSender<DownloadProgress>>,
    ) -> Result<PathBuf, RuntimeError> {
        if !self.models_dir.exists() {
            std::fs::create_dir_all(&self.models_dir)
                .map_err(|e| RuntimeError::Embedding(format!("Failed to create models dir: {e}")))?;
        }

        let target_path = self.models_dir.join(&artifact.filename);
        if target_path.exists() && std::fs::metadata(&target_path).map(|m| m.len() >= artifact.size_bytes).unwrap_or(false) {
            return Ok(target_path);
        }

        let part_path = self.models_dir.join(format!("{}.part", artifact.filename));
        let client = reqwest::Client::builder()
            .user_agent("FounderOS/0.1.0")
            .build()
            .map_err(|e| RuntimeError::Embedding(format!("HTTP client error: {e}")))?;

        let mut res = client
            .get(&artifact.url)
            .send()
            .await
            .map_err(|e| RuntimeError::Embedding(format!("HTTP request failed: {e}")))?;

        let status = res.status();
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            return Err(RuntimeError::Embedding(format!(
                "Hugging Face gated access required for {} (HTTP {}). Please import pre-downloaded .gguf weights via the 'Import' button.",
                artifact.name, status
            )));
        }
        if !status.is_success() {
            return Err(RuntimeError::Embedding(format!("Server returned HTTP: {status}")));
        }

        let total = res.content_length().unwrap_or(artifact.size_bytes);
        let mut file = std::fs::File::create(&part_path)
            .map_err(|e| RuntimeError::Embedding(format!("Failed to create download file: {e}")))?;

        let mut downloaded: u64 = 0;
        let mut last_reported = 0;
        use std::io::Write;

        while let Some(chunk) = res.chunk().await.map_err(|e| RuntimeError::Embedding(format!("Stream error: {e}")))? {
            file.write_all(&chunk)
                .map_err(|e| RuntimeError::Embedding(format!("Write error: {e}")))?;
            downloaded += chunk.len() as u64;

            if downloaded - last_reported >= 1024 * 1024 || downloaded == total {
                last_reported = downloaded;
                let pct = if total > 0 { (downloaded as f64 / total as f64) * 100.0 } else { 0.0 };
                if let Some(ref tx) = progress_tx {
                    let _ = tx.send(DownloadProgress {
                        model_name: artifact.name.clone(),
                        downloaded_bytes: downloaded,
                        total_bytes: total,
                        percentage: pct.min(100.0),
                        speed_mbps: 0.0,
                        status: if downloaded >= total { "complete".into() } else { "downloading".into() },
                    });
                }
            }
        }

        file.flush().map_err(|e| RuntimeError::Embedding(format!("Flush error: {e}")))?;
        drop(file);

        std::fs::rename(&part_path, &target_path)
            .map_err(|e| RuntimeError::Embedding(format!("Failed to finalize model file: {e}")))?;

        Ok(target_path)
    }

    pub async fn simulate_download(
        &self,
        artifact: &ModelArtifact,
        progress_tx: Option<mpsc::UnboundedSender<DownloadProgress>>,
    ) -> Result<PathBuf, RuntimeError> {
        if !self.models_dir.exists() {
            std::fs::create_dir_all(&self.models_dir)
                .map_err(|e| RuntimeError::Embedding(format!("Failed to create models dir: {e}")))?;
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
                    status: if step == 10 { "complete".into() } else { "downloading".into() },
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
        let temp_dir = std::env::temp_dir().join(format!("founderos_models_{}", std::process::id()));
        let downloader = ModelDownloader::new(temp_dir.clone());

        let artifact = downloader.manifest().embedding_text.clone();
        assert_eq!(artifact.filename, "embeddinggemma-2-q8_0.gguf");

        let (tx, mut rx) = mpsc::unbounded_channel();
        let path = downloader.simulate_download(&artifact, Some(tx)).await.unwrap();

        assert!(path.exists());
        assert!(downloader.is_model_installed(&artifact.filename));

        let mut count = 0;
        while let Ok(msg) = rx.try_recv() {
            count += 1;
            assert_eq!(msg.model_name, artifact.name);
        }
        assert_eq!(count, 10);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
