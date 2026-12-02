use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const RETENTION_DAYS: u64 = 7;

static LOGGER: Mutex<Option<LogSink>> = Mutex::new(None);

struct LogSink {
    dir: PathBuf,
}

pub fn init_and_prune(logs_dir: PathBuf) {
    let _ = fs::create_dir_all(&logs_dir);
    prune_old_logs(&logs_dir, RETENTION_DAYS);
    if let Ok(mut g) = LOGGER.lock() {
        *g = Some(LogSink {
            dir: logs_dir.clone(),
        });
    }
    log_event("INFO", "logger", &format!("Initialized logging at {} (retention={RETENTION_DAYS}d)", logs_dir.display()));
}

pub fn log_event(level: &str, component: &str, message: &str) {
    let Ok(guard) = LOGGER.lock() else {
        return;
    };
    let Some(ref sink) = *guard else {
        return;
    };
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, hh, mm, ss) = utc_components(secs);
    let file_path = sink.dir.join(format!("founderos-{y:04}-{m:02}-{d:02}.log"));
    let clean_msg = message.replace(['\r', '\n'], " ");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&file_path) {
        let _ = writeln!(file, "{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z [{level}] [{component}] {clean_msg}");
    }
}

pub fn read_recent_log_lines(logs_dir: &Path, max_lines: usize) -> Vec<String> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, ..) = utc_components(secs);
    let today_file = logs_dir.join(format!("founderos-{y:04}-{m:02}-{d:02}.log"));
    let Ok(content) = fs::read_to_string(&today_file) else {
        return Vec::new();
    };
    let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].to_vec()
}

pub fn install_panic_hook(crash_log_path: PathBuf) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("PANIC: {info}");
        log_event("ERROR", "panic", &msg);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&crash_log_path) {
            let _ = writeln!(f, "{msg}");
        }
        prev(info);
    }));
}

fn prune_old_logs(dir: &Path, max_age_days: u64) {
    let cutoff = SystemTime::now().checked_sub(Duration::from_secs(max_age_days * 86_400));
    let Some(cutoff_time) = cutoff else {
        return;
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("log") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                if modified < cutoff_time {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }
}

fn utc_components(unix_secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let hh = (rem / 3600) as u32;
    let mm = ((rem % 3600) / 60) as u32;
    let ss = (rem % 60) as u32;
    // Civil calendar date from Unix days (Howard Hinnant algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m, d, hh, mm, ss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_old_logs_removes_stale_log_files_and_keeps_recent() {
        let base = std::env::temp_dir().join(format!("founderos_log_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let recent_log = base.join("founderos-recent.log");
        let stale_log = base.join("founderos-stale.log");
        let non_log = base.join("notes.txt");
        fs::write(&recent_log, "ok").unwrap();
        fs::write(&stale_log, "old").unwrap();
        fs::write(&non_log, "keep").unwrap();

        // Set stale_log modified timestamp to 10 days ago using filetime via File::set_times.
        let ten_days_ago = SystemTime::now() - Duration::from_secs(10 * 86_400);
        let stale_file = OpenOptions::new().write(true).open(&stale_log).unwrap();
        stale_file.set_modified(ten_days_ago).unwrap();
        let non_log_file = OpenOptions::new().write(true).open(&non_log).unwrap();
        non_log_file.set_modified(ten_days_ago).unwrap();

        prune_old_logs(&base, 7);

        assert!(recent_log.exists(), "recent .log must be preserved");
        assert!(!stale_log.exists(), "stale .log older than 7 days must be pruned");
        assert!(non_log.exists(), "non-.log files must never be pruned");

        let _ = fs::remove_dir_all(&base);
    }
}
