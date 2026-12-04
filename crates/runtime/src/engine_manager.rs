use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;

pub const DEFAULT_OLLAMA_PORT: u16 = 11434;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineStatus {
    AlreadyRunning,
    SpawnedManaged { pid: u32 },
    Unavailable { reason: String },
}

pub struct InferenceEngineManager {
    child: Option<Child>,
    status: EngineStatus,
    is_shutting_down: Arc<AtomicBool>,
}

impl InferenceEngineManager {
    pub async fn init_or_attach() -> Self {
        let is_shutting_down = Arc::new(AtomicBool::new(false));

        // 1. Check if already running
        if Self::check_port_active(DEFAULT_OLLAMA_PORT).await {
            Self::register_downloaded_ggufs(DEFAULT_OLLAMA_PORT).await;
            return Self {
                child: None,
                status: EngineStatus::AlreadyRunning,
                is_shutting_down,
            };
        }

        // 2. Discover binary
        let binary_path = Self::discover_engine_binary();
        let Some(bin) = binary_path else {
            return Self {
                child: None,
                status: EngineStatus::Unavailable {
                    reason: "Local inference engine binary not found".to_string(),
                },
                is_shutting_down,
            };
        };

        // 3. Spawn background daemon silently
        match Self::spawn_daemon(&bin) {
            Ok(child) => {
                let pid = child.id();
                // 4. Poll for readiness
                let ready =
                    Self::wait_for_ready(DEFAULT_OLLAMA_PORT, Duration::from_millis(3000)).await;
                if ready {
                    Self::register_downloaded_ggufs(DEFAULT_OLLAMA_PORT).await;
                    Self {
                        child: Some(child),
                        status: EngineStatus::SpawnedManaged { pid },
                        is_shutting_down,
                    }
                } else {
                    Self {
                        child: Some(child),
                        status: EngineStatus::Unavailable {
                            reason: "Engine process started but failed health check".to_string(),
                        },
                        is_shutting_down,
                    }
                }
            }
            Err(e) => Self {
                child: None,
                status: EngineStatus::Unavailable {
                    reason: format!("Failed to spawn engine: {e}"),
                },
                is_shutting_down,
            },
        }
    }

    pub fn status(&self) -> &EngineStatus {
        &self.status
    }

    pub fn is_ready(&self) -> bool {
        matches!(
            self.status,
            EngineStatus::AlreadyRunning | EngineStatus::SpawnedManaged { .. }
        )
    }

    pub async fn check_port_active(port: u16) -> bool {
        let addr = format!("127.0.0.1:{port}");
        timeout(Duration::from_millis(250), TcpStream::connect(addr))
            .await
            .map(|r| r.is_ok())
            .unwrap_or(false)
    }

    pub fn discover_engine_binary() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        {
            let candidates = [
                "C:\\Program Files\\Ollama\\ollama.exe",
                "D:\\Ollama\\ollama.exe",
                "C:\\Ollama\\ollama.exe",
            ];
            for c in &candidates {
                let p = Path::new(c);
                if p.exists() {
                    return Some(p.to_path_buf());
                }
            }
            if let Ok(userprofile) = std::env::var("USERPROFILE") {
                let local_app_data = PathBuf::from(userprofile)
                    .join("AppData")
                    .join("Local")
                    .join("Programs")
                    .join("Ollama")
                    .join("ollama.exe");
                if local_app_data.exists() {
                    return Some(local_app_data);
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            let candidates = [
                "/opt/homebrew/bin/ollama",
                "/usr/local/bin/ollama",
                "/Applications/Ollama.app/Contents/Resources/ollama",
            ];
            for c in &candidates {
                let p = Path::new(c);
                if p.exists() {
                    return Some(p.to_path_buf());
                }
            }
        }

        #[cfg(target_os = "linux")]
        {
            let candidates = ["/usr/local/bin/ollama", "/usr/bin/ollama"];
            for c in &candidates {
                let p = Path::new(c);
                if p.exists() {
                    return Some(p.to_path_buf());
                }
            }
        }

        if let Some(path_var) = std::env::var_os("PATH") {
            let exe = if cfg!(windows) { "ollama.exe" } else { "ollama" };
            for dir in std::env::split_paths(&path_var) {
                let p = dir.join(exe);
                if p.is_file() {
                    return Some(p);
                }
            }
        }

        None
    }

    fn spawn_daemon(binary: &Path) -> std::io::Result<Child> {
        let mut cmd = Command::new(binary);
        cmd.arg("serve")
            .env("OLLAMA_MAX_LOADED_MODELS", "2")
            .env("OLLAMA_KEEP_ALIVE", "30m")
            .env("OLLAMA_FLASH_ATTENTION", "1");
        cmd.stdout(Stdio::null());
        cmd.stderr(Stdio::null());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        cmd.spawn()
    }

    async fn wait_for_ready(port: u16, max_wait: Duration) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed() < max_wait {
            if Self::check_port_active(port).await {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        false
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    async fn list_registered_models(port: u16) -> Vec<String> {
        let url = format!("http://127.0.0.1:{port}/api/tags");
        let Ok(res) = reqwest::Client::new().get(url).timeout(Duration::from_millis(500)).send().await else {
            return Vec::new();
        };
        res.json::<crate::types::OllamaTagsResponse>()
            .await
            .map(|t| t.models.into_iter().map(|m| m.name).collect())
            .unwrap_or_default()
    }

    pub async fn register_downloaded_ggufs(port: u16) {
        let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
        let models_dir = PathBuf::from(home).join(".nodra").join("models");
        let existing = Self::list_registered_models(port).await;
        let bin = Self::discover_engine_binary();
        let pairs = [
            ("nodra-chat", models_dir.join("smollm2-1.7b-instruct-q4_k_m.gguf")),
            ("nodra-embed", models_dir.join("embeddinggemma-2-q8_0.gguf")),
        ];

        for (name, gguf_path) in pairs {
            if existing.iter().any(|m| m == name || m.starts_with(&format!("{name}:"))) || !gguf_path.exists() {
                continue;
            }
            if let Some(ref binary) = bin {
                Self::register_via_cli(binary, name, &gguf_path);
            } else {
                let p_str = gguf_path.to_string_lossy().replace('\\', "/");
                let payload = serde_json::json!({"name": name, "modelfile": format!("FROM \"{p_str}\""), "stream": false});
                let _ = reqwest::Client::new().post(format!("http://127.0.0.1:{port}/api/create")).json(&payload).send().await;
            }
        }
    }

    fn register_via_cli(bin: &Path, name: &str, gguf_path: &Path) {
        let p_str = gguf_path.to_string_lossy().replace('\\', "/");
        let temp_file = std::env::temp_dir().join(format!("Modelfile.{name}"));
        if std::fs::write(&temp_file, format!("FROM \"{p_str}\"")).is_ok() {
            let _ = Command::new(bin)
                .args(["create", name, "-f", &temp_file.to_string_lossy()])
                .output();
            let _ = std::fs::remove_file(&temp_file);
        }
    }
}

impl Drop for InferenceEngineManager {
    fn drop(&mut self) {
        self.is_shutting_down.store(true, Ordering::SeqCst);
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_check_port_inactive() {
        // Port 19999 should not be active
        let active = InferenceEngineManager::check_port_active(19999).await;
        assert!(!active);
    }

    #[test]
    fn test_discover_engine_binary_smoke() {
        let bin = InferenceEngineManager::discover_engine_binary();
        // Should find D:\Ollama\ollama.exe on this host
        if Path::new("D:\\Ollama\\ollama.exe").exists() {
            assert!(bin.is_some());
        }
    }
}
