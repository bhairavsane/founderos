use std::path::{Path, PathBuf};

pub fn get_founderos_root() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".founderos")
}

pub fn get_models_dir() -> PathBuf {
    get_founderos_root().join("models")
}

pub fn get_data_dir() -> PathBuf {
    let dir = get_founderos_root().join("data");
    std::fs::create_dir_all(&dir).unwrap_or_default();
    dir
}

pub fn get_logs_dir() -> PathBuf {
    let dir = get_founderos_root().join("logs");
    std::fs::create_dir_all(&dir).unwrap_or_default();
    dir
}

pub fn get_directory_size(path: &Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += get_directory_size(&p);
            } else if let Ok(m) = entry.metadata() {
                total += m.len();
            }
        }
    }
    total
}

pub async fn check_ollama_online() -> bool {
    tokio::time::timeout(
        std::time::Duration::from_millis(300),
        tokio::net::TcpStream::connect("127.0.0.1:11434"),
    )
    .await
    .map(|res| res.is_ok())
    .unwrap_or(false)
}
