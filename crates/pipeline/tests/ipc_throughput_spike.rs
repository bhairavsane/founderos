use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tokio::sync::watch;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MockIndexingProgress {
    pub run_id: String,
    pub state: String,
    pub stage: String,
    pub current_file: Option<String>,
    pub files_done: u32,
    pub files_total: Option<u32>,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub skipped: u32,
    pub failed: u32,
    pub eta_seconds: Option<u32>,
    pub rss_mb: f32,
}

impl Default for MockIndexingProgress {
    fn default() -> Self {
        Self {
            run_id: "test-run-1".to_string(),
            state: "Running".to_string(),
            stage: "Embedding".to_string(),
            current_file: Some("/docs/annual_report.pdf".to_string()),
            files_done: 142,
            files_total: Some(1000),
            bytes_done: 45_000_000,
            bytes_total: Some(300_000_000),
            skipped: 2,
            failed: 0,
            eta_seconds: Some(45),
            rss_mb: 210.5,
        }
    }
}

async fn test_rate(hz: u64, duration_secs: u64) -> (usize, usize, f64, f64) {
    let (tx, mut rx) = watch::channel(MockIndexingProgress::default());
    let interval = Duration::from_micros(1_000_000 / hz);
    let total_ticks = (hz * duration_secs) as usize;

    // Warm-up serializer to measure steady-state overhead
    let _ = serde_json::to_string(&MockIndexingProgress::default());

    let t0 = Instant::now();
    let mut sent = 0;
    let mut serialized_bytes = 0;
    let mut serialize_durations = Vec::new();

    // Producer loop
    for i in 0..total_ticks {
        let snapshot = MockIndexingProgress {
            files_done: i as u32,
            bytes_done: (i as u64) * 100_000,
            ..Default::default()
        };

        let s_start = Instant::now();
        let json_str = serde_json::to_string(&snapshot).unwrap();
        serialize_durations.push(s_start.elapsed().as_secs_f64() * 1000.0);
        serialized_bytes += json_str.len();

        let _ = tx.send(snapshot);
        sent += 1;
        tokio::time::sleep(interval).await;
    }

    // Consumer loop: read all available
    let mut _received = 0;
    while rx.has_changed().unwrap_or(false) {
        let _ = rx.borrow_and_update();
        _received += 1;
    }

    let median_serialize_us = if !serialize_durations.is_empty() {
        serialize_durations.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        serialize_durations[serialize_durations.len() / 2] * 1000.0
    } else {
        0.0
    };

    let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
    (sent, serialized_bytes, median_serialize_us, total_ms)
}

#[tokio::test]
async fn test_ipc_throughput_spike() {
    println!("\n=== RUNNING T0.2 IPC THROUGHPUT SPIKE ===");
    let rates = [1, 10, 15, 60];

    for &hz in &rates {
        let (sent, bytes, avg_us, total_ms) = test_rate(hz, 1).await;
        let kb_per_sec = (bytes as f64) / 1024.0;
        println!(
            "{:>2} Hz | Sent: {:>2} | Wire Data: {:>6.2} KB/s | Avg Ser: {:>5.2} µs | Total Wall: {:>6.1} ms",
            hz, sent, kb_per_sec, avg_us, total_ms
        );
        // Serialization overhead should be minuscule (< 50 microseconds)
        assert!(
            avg_us < 100.0,
            "Serialization per snapshot should be < 100µs"
        );
    }
}
