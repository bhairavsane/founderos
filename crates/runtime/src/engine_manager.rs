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
                let ready = Self::wait_for_ready(DEFAULT_OLLAMA_PORT, Duration::from_millis(3000)).await;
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
        let candidates = [
            "D:\\Ollama\\ollama.exe",
            "C:\\Program Files\\Ollama\\ollama.exe",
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

        None
    }

    fn spawn_daemon(binary: &Path) -> std::io::Result<Child> {
        let mut cmd = Command::new(binary);
        cmd.arg("serve");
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

    pub async fn register_downloaded_ggufs(port: u16) {
        let client = reqwest::Client::new();
        let base_url = format!("http://127.0.0.1:{port}");
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_default();
        let models_dir = PathBuf::from(home).join(".founderos").join("models");

        let chat_gguf = models_dir.join("smollm2-1.7b-instruct-q4_k_m.gguf");
        if chat_gguf.exists() {
            let p_str = chat_gguf.to_string_lossy().replace('\\', "/");
            let payload = serde_json::json!({
                "name": "founderos-chat",
                "modelfile": format!("FROM \"{p_str}\""),
                "stream": false
            });
            let _ = client.post(format!("{base_url}/api/create")).json(&payload).send().await;
        }

        let embed_gguf = models_dir.join("embeddinggemma-2-q8_0.gguf");
        if embed_gguf.exists() {
            let p_str = embed_gguf.to_string_lossy().replace('\\', "/");
            let payload = serde_json::json!({
                "name": "founderos-embed",
                "modelfile": format!("FROM \"{p_str}\""),
                "stream": false
            });
            let _ = client.post(format!("{base_url}/api/create")).json(&payload).send().await;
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
