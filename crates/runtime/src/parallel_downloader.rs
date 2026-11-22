use crate::error::RuntimeError;
use crate::model_downloader::DownloadProgress;
use crate::model_manifest::ModelArtifact;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

pub async fn download_parallel(
    artifact: &ModelArtifact,
    target_path: &Path,
    progress_tx: Option<mpsc::UnboundedSender<DownloadProgress>>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<PathBuf, RuntimeError> {
    if target_path.exists()
        && std::fs::metadata(target_path)
            .map(|m| m.len() >= artifact.size_bytes)
            .unwrap_or(false)
    {
        return Ok(target_path.to_path_buf());
    }

    let client = reqwest::Client::builder()
        .user_agent("FounderOS/0.1.0")
        .build()
        .map_err(|e| RuntimeError::Embedding(format!("HTTP client error: {e}")))?;

    let probe = client
        .get(&artifact.url)
        .header("Range", "bytes=0-0")
        .send()
        .await
        .map_err(|e| RuntimeError::Embedding(format!("Request failed: {e}")))?;

    let status = probe.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(RuntimeError::Embedding(format!(
            "Access required for {} (HTTP {status}). Import via .gguf button.",
            artifact.name
        )));
    }

    let total = artifact.size_bytes;
    let num_parts: usize = 4;
    let part_size = total / num_parts as u64;
    let downloaded_total = Arc::new(AtomicU64::new(0));

    let mut set = JoinSet::new();
    let mut part_paths = Vec::new();

    for i in 0..num_parts {
        let start = i as u64 * part_size;
        let end = if i == num_parts - 1 {
            total - 1
        } else {
            (i as u64 + 1) * part_size - 1
        };
        let part_file = target_path.with_extension(format!("part{i}"));
        part_paths.push(part_file.clone());

        let client = client.clone();
        let url = artifact.url.clone();
        let downloaded = downloaded_total.clone();
        let rx = cancel_rx.clone();

        set.spawn(async move {
            if *rx.borrow() {
                return Err(RuntimeError::DownloadCancelled);
            }
            let res = client
                .get(&url)
                .header("Range", format!("bytes={start}-{end}"))
                .send()
                .await
                .map_err(|e| RuntimeError::Embedding(format!("Part {i} failed: {e}")))?;

            let mut file = std::fs::File::create(&part_file)
                .map_err(|e| RuntimeError::Embedding(format!("Create part error: {e}")))?;

            let mut stream = res;
            while let Some(chunk) = stream
                .chunk()
                .await
                .map_err(|e| RuntimeError::Embedding(e.to_string()))?
            {
                if *rx.borrow() {
                    let _ = std::fs::remove_file(&part_file);
                    return Err(RuntimeError::DownloadCancelled);
                }
                file.write_all(&chunk)
                    .map_err(|e| RuntimeError::Embedding(e.to_string()))?;
                downloaded.fetch_add(chunk.len() as u64, Ordering::Relaxed);
            }
            file.flush()
                .map_err(|e| RuntimeError::Embedding(e.to_string()))?;
            Ok(part_file)
        });
    }

    let mon_downloaded = downloaded_total.clone();
    let mon_artifact = artifact.clone();
    let mon_tx = progress_tx.clone();
    let mon_rx = cancel_rx.clone();

    let monitor = tokio::spawn(async move {
        let mut last_bytes = 0u64;
        let mut last_time = std::time::Instant::now();
        loop {
            tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
            if *mon_rx.borrow() {
                break;
            }
            let current = mon_downloaded.load(Ordering::Relaxed);
            let now = std::time::Instant::now();
            let elapsed = (now - last_time).as_secs_f64();
            let speed = if elapsed > 0.05 {
                let diff = current.saturating_sub(last_bytes);
                (diff as f64 / (1024.0 * 1024.0)) / elapsed
            } else {
                0.0
            };
            last_bytes = current;
            last_time = now;
            let pct = if total > 0 {
                (current as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            if let Some(ref tx) = mon_tx {
                let _ = tx.send(DownloadProgress {
                    model_name: mon_artifact.name.clone(),
                    downloaded_bytes: current,
                    total_bytes: total,
                    percentage: pct.min(100.0),
                    speed_mbps: speed,
                    status: if current >= total {
                        "complete".into()
                    } else {
                        "downloading".into()
                    },
                });
            }
            if current >= total {
                break;
            }
        }
    });

    while let Some(join_res) = set.join_next().await {
        match join_res {
            Ok(Ok(_)) => {}
            Ok(Err(e)) => {
                for p in &part_paths {
                    let _ = std::fs::remove_file(p);
                }
                return Err(e);
            }
            Err(_) => {
                for p in &part_paths {
                    let _ = std::fs::remove_file(p);
                }
                return Err(RuntimeError::Embedding("Download worker aborted".into()));
            }
        }
    }
    let _ = monitor.await;

    if *cancel_rx.borrow() {
        for p in &part_paths {
            let _ = std::fs::remove_file(p);
        }
        return Err(RuntimeError::DownloadCancelled);
    }

    let mut final_file = std::fs::File::create(target_path)
        .map_err(|e| RuntimeError::Embedding(format!("Final file create error: {e}")))?;

    for p in &part_paths {
        let mut part = std::fs::File::open(p)
            .map_err(|e| RuntimeError::Embedding(format!("Read part error: {e}")))?;
        let mut buf = vec![0u8; 1024 * 1024];
        loop {
            let n = part
                .read(&mut buf)
                .map_err(|e| RuntimeError::Embedding(e.to_string()))?;
            if n == 0 {
                break;
            }
            final_file
                .write_all(&buf[..n])
                .map_err(|e| RuntimeError::Embedding(e.to_string()))?;
        }
        drop(part);
        let _ = std::fs::remove_file(p);
    }
    final_file
        .flush()
        .map_err(|e| RuntimeError::Embedding(e.to_string()))?;

    if let Some(ref tx) = progress_tx {
        let _ = tx.send(DownloadProgress {
            model_name: artifact.name.clone(),
            downloaded_bytes: total,
            total_bytes: total,
            percentage: 100.0,
            speed_mbps: 0.0,
            status: "complete".into(),
        });
    }

    Ok(target_path.to_path_buf())
}
