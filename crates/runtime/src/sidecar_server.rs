use crate::error::RuntimeError;
use crate::model_manifest::PinnedModelManifest;
use std::collections::HashSet;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidecarPresetSummary {
    pub embed_model: Option<String>,
    pub has_mmproj: bool,
    pub chat_models: Vec<String>,
}

impl SidecarPresetSummary {
    pub fn has_any_model(&self) -> bool {
        self.embed_model.is_some() || !self.chat_models.is_empty()
    }
}

enum LaunchMode {
    Single {
        model_path: PathBuf,
        projector_path: Option<PathBuf>,
    },
    Router {
        preset_path: PathBuf,
        models_max: usize,
    },
}

pub struct SidecarServer {
    binary_path: PathBuf,
    mode: LaunchMode,
    port: u16,
    api_key: String,
    process: Option<Child>,
}

impl SidecarServer {
    pub fn new(
        binary_path: PathBuf,
        model_path: PathBuf,
        projector_path: Option<PathBuf>,
    ) -> Result<Self, RuntimeError> {
        let port = pick_ephemeral_port()?;
        let api_key = Uuid::new_v4().to_string();

        Ok(Self {
            binary_path,
            mode: LaunchMode::Single {
                model_path,
                projector_path,
            },
            port,
            api_key,
            process: None,
        })
    }

    pub fn new_router(
        binary_path: PathBuf,
        preset_path: PathBuf,
        models_max: usize,
    ) -> Result<Self, RuntimeError> {
        let port = pick_ephemeral_port()?;
        let api_key = Uuid::new_v4().to_string();

        Ok(Self {
            binary_path,
            mode: LaunchMode::Router {
                preset_path,
                models_max: models_max.max(1),
            },
            port,
            api_key,
            process: None,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn api_key(&self) -> &str {
        &self.api_key
    }

    pub fn auth_header(&self) -> String {
        format!("Bearer {}", self.api_key)
    }

    pub fn is_running(&self) -> bool {
        self.process.is_some()
    }

    pub fn start(&mut self) -> Result<(), RuntimeError> {
        if self.is_running() {
            return Ok(());
        }

        let mut cmd = Command::new(&self.binary_path);
        cmd.args([
            "--port",
            &self.port.to_string(),
            "--host",
            "127.0.0.1",
            "--api-key",
            &self.api_key,
            "--no-webui",
            "--sleep-idle-seconds",
            "1800",
        ]);

        match &self.mode {
            LaunchMode::Single {
                model_path,
                projector_path,
            } => {
                cmd.args([
                    "-m",
                    model_path.to_str().unwrap_or_default(),
                    "--embeddings",
                ]);
                if let Some(ref proj) = projector_path {
                    cmd.args(["--mmproj", proj.to_str().unwrap_or_default()]);
                }
            }
            LaunchMode::Router {
                preset_path,
                models_max,
            } => {
                cmd.args([
                    "--models-preset",
                    preset_path.to_str().unwrap_or_default(),
                    "--models-max",
                    &models_max.to_string(),
                ]);
            }
        }

        // Ensure shared libraries adjacent to llama-server resolve on all platforms
        if let Some(bin_dir) = self.binary_path.parent() {
            let mut extra = vec![bin_dir.to_path_buf()];
            if let Some(cur) = std::env::var_os("PATH") {
                extra.extend(std::env::split_paths(&cur));
            }
            if let Ok(joined) = std::env::join_paths(&extra) {
                cmd.env("PATH", joined);
            }
            #[cfg(target_os = "macos")]
            cmd.env("DYLD_LIBRARY_PATH", bin_dir);
            #[cfg(target_os = "linux")]
            cmd.env("LD_LIBRARY_PATH", bin_dir);
        }

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        // Stdin piped for EOF watchdog
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let child = cmd
            .spawn()
            .map_err(|e| RuntimeError::Embedding(format!("Failed to spawn llama-server: {e}")))?;

        self.process = Some(child);
        Ok(())
    }

    pub async fn wait_until_healthy(&mut self, max_wait: Duration) -> bool {
        let url = format!("{}/health", self.base_url());
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_millis(300))
            .timeout(Duration::from_millis(500))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let start = std::time::Instant::now();
        while start.elapsed() < max_wait {
            if let Some(ref mut child) = self.process {
                if let Ok(Some(_)) = child.try_wait() {
                    return false;
                }
            }
            if let Ok(res) = client.get(&url).send().await {
                if res.status().is_success() {
                    return true;
                }
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
        false
    }

    pub async fn reload_models(&self) -> bool {
        let url = format!("{}/models?reload=1", self.base_url());
        let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_secs(3))
            .build()
        else {
            return false;
        };
        client
            .get(&url)
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for SidecarServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn ini_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn is_usable_gguf(path: &Path) -> bool {
    path.is_file()
        && std::fs::metadata(path)
            .map(|m| m.len() > 1024)
            .unwrap_or(false)
}

/// Scans `models_dir` and writes a `llama-server --models-preset` INI file covering
/// installed embedding (+ optional multimodal projector) and chat GGUFs.
pub fn write_models_preset_ini(
    models_dir: &Path,
    preset_path: &Path,
) -> Result<SidecarPresetSummary, RuntimeError> {
    let manifest = PinnedModelManifest::default();
    let mut summary = SidecarPresetSummary::default();
    let mut known_files: HashSet<String> = HashSet::new();

    let mut ini = String::from("version = 1\n\n[*]\nno-webui = true\n");

    let embed_path = models_dir.join(&manifest.embedding_text.filename);
    let mmproj_path = models_dir.join(&manifest.embedding_projector.filename);
    if is_usable_gguf(&embed_path) {
        known_files.insert(manifest.embedding_text.filename.to_ascii_lowercase());
        summary.embed_model = Some(manifest.embedding_text.name.clone());
        ini.push_str(&format!(
            "\n[{}]\nmodel = {}\nembeddings = true\nctx-size = 2048\nbatch-size = 512\nubatch-size = 512\n",
            manifest.embedding_text.name,
            ini_path(&embed_path)
        ));
        if is_usable_gguf(&mmproj_path) {
            known_files.insert(manifest.embedding_projector.filename.to_ascii_lowercase());
            summary.has_mmproj = true;
            ini.push_str(&format!("mmproj = {}\n", ini_path(&mmproj_path)));
        }
    }

    for art in [&manifest.chat_standard, &manifest.chat_lite] {
        let p = models_dir.join(&art.filename);
        if is_usable_gguf(&p) {
            known_files.insert(art.filename.to_ascii_lowercase());
            summary.chat_models.push(art.name.clone());
            ini.push_str(&format!(
                "\n[{}]\nmodel = {}\nctx-size = 4096\njinja = true\n",
                art.name,
                ini_path(&p)
            ));
        }
    }

    if let Ok(entries) = std::fs::read_dir(models_dir) {
        let mut custom_ggufs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("gguf"))
                    .unwrap_or(false)
            })
            .collect();
        custom_ggufs.sort();

        for p in custom_ggufs {
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = fname.to_ascii_lowercase();
            if known_files.contains(&lower) || lower.starts_with("mmproj") || lower.contains("embed") {
                continue;
            }
            if !is_usable_gguf(&p) {
                continue;
            }
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("custom-chat")
                .to_string();
            summary.chat_models.push(stem.clone());
            ini.push_str(&format!(
                "\n[{stem}]\nmodel = {}\nctx-size = 4096\njinja = true\n",
                ini_path(&p)
            ));
        }
    }

    if let Some(parent) = preset_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| RuntimeError::Inference(format!("Failed creating preset dir: {e}")))?;
    }
    std::fs::write(preset_path, ini)
        .map_err(|e| RuntimeError::Inference(format!("Failed writing models preset: {e}")))?;

    Ok(summary)
}

fn pick_ephemeral_port() -> Result<u16, RuntimeError> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| RuntimeError::Embedding(format!("Failed to bind ephemeral port: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| RuntimeError::Embedding(format!("Failed to get local addr: {e}")))?
        .port();
    Ok(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ephemeral_port_and_security() {
        let server = SidecarServer::new(
            Path::new("dummy-server").to_path_buf(),
            Path::new("model.gguf").to_path_buf(),
            Some(Path::new("mmproj.gguf").to_path_buf()),
        )
        .unwrap();

        assert!(server.port() > 1024);
        assert!(server.base_url().starts_with("http://127.0.0.1:"));
        assert!(server.auth_header().starts_with("Bearer "));
        assert!(!server.is_running());
    }

    #[test]
    fn write_models_preset_ini_detects_embed_mmproj_and_chat_models() {
        let dir = std::env::temp_dir().join(format!("nodra_preset_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = PinnedModelManifest::default();
        std::fs::write(dir.join(&manifest.embedding_text.filename), vec![1u8; 2048]).unwrap();
        std::fs::write(dir.join(&manifest.embedding_projector.filename), vec![1u8; 2048]).unwrap();
        std::fs::write(dir.join(&manifest.chat_lite.filename), vec![1u8; 2048]).unwrap();

        let preset_path = dir.join("nodra-models.ini");
        let summary = write_models_preset_ini(&dir, &preset_path).unwrap();
        assert_eq!(summary.embed_model.as_deref(), Some("embeddinggemma-2-740m-q8_0"));
        assert!(summary.has_mmproj);
        assert_eq!(summary.chat_models, vec!["smollm2-1.7b-instruct-q4_k_m".to_string()]);

        let ini = std::fs::read_to_string(&preset_path).unwrap();
        assert!(ini.contains("embeddings = true"));
        assert!(ini.contains("mmproj = "));
        assert!(ini.contains("[smollm2-1.7b-instruct-q4_k_m]"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
