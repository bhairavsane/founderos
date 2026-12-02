use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelArtifact {
    pub name: String,
    pub repo_commit: String,
    pub filename: String,
    pub url: String,
    pub size_bytes: u64,
    pub expected_sha256: String,
    pub engine_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedModelManifest {
    pub embedding_text: ModelArtifact,
    pub embedding_projector: ModelArtifact,
    pub chat_standard: ModelArtifact,
    pub chat_lite: ModelArtifact,
}

impl Default for PinnedModelManifest {
    fn default() -> Self {
        Self {
            embedding_text: ModelArtifact {
                name: "embeddinggemma-2-740m-q8_0".to_string(),
                repo_commit: "6ea3e3a309d12a4779cfda98b8c19800d2d5da71".to_string(),
                filename: "embeddinggemma-2-q8_0.gguf".to_string(),
                url: "https://huggingface.co/ggml-org/embeddinggemma-2-GGUF/resolve/main/embeddinggemma-2-Q8_0.gguf".to_string(),
                size_bytes: 309_855_456,
                expected_sha256: "0ac803e56aa216306210fbb7fe88c19adf40ccd4ebd5ffdcb63be9526501abef".to_string(),
                engine_version: "llama.cpp-b3800".to_string(),
            },
            embedding_projector: ModelArtifact {
                name: "mmproj-embeddinggemma-2-740m-f16".to_string(),
                repo_commit: "6ea3e3a309d12a4779cfda98b8c19800d2d5da71".to_string(),
                filename: "mmproj-embeddinggemma-2-q8_0.gguf".to_string(),
                url: "https://huggingface.co/ggml-org/embeddinggemma-2-GGUF/resolve/main/mmproj-embeddinggemma-2-Q8_0.gguf".to_string(),
                size_bytes: 554_821_056,
                expected_sha256: "0a4fdf5e45176d9de79965fcec34a3d4e0d8b84ae983bccdd6b4735a6b960a1e".to_string(),
                engine_version: "llama.cpp-b3800".to_string(),
            },
            chat_standard: ModelArtifact {
                name: "llama-3.2-3b-instruct-q4_k_m".to_string(),
                repo_commit: "5ab33fa94d1d04e903623ae72c95d1696f09f9e8".to_string(),
                filename: "llama-3.2-3b-instruct-q4_k_m.gguf".to_string(),
                url: "https://huggingface.co/bartowski/Llama-3.2-3B-Instruct-GGUF/resolve/main/Llama-3.2-3B-Instruct-Q4_K_M.gguf".to_string(),
                size_bytes: 2_019_377_696,
                expected_sha256: "4cb1444f81355e47d236ada8190f0325ce46412a83f3ab62a1d63bb314592ebc".to_string(),
                engine_version: "llama.cpp-b3800".to_string(),
            },
            chat_lite: ModelArtifact {
                name: "smollm2-1.7b-instruct-q4_k_m".to_string(),
                repo_commit: "2d4a76a30b4af41ecd395c35725ac11688d4cfe4".to_string(),
                filename: "smollm2-1.7b-instruct-q4_k_m.gguf".to_string(),
                url: "https://huggingface.co/HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF/resolve/main/smollm2-1.7b-instruct-q4_k_m.gguf".to_string(),
                size_bytes: 1_055_609_536,
                expected_sha256: "697ef022637a26165cd8fdf936f4b7df15cff6c0a29430d8a9b16bfc0ee067e6".to_string(),
                engine_version: "llama.cpp-b3800".to_string(),
            },
        }
    }
}

impl PinnedModelManifest {
    pub fn find_artifact(&self, name: &str) -> Option<&ModelArtifact> {
        let targets = [
            &self.embedding_text,
            &self.embedding_projector,
            &self.chat_standard,
            &self.chat_lite,
        ];
        let lower = name.to_ascii_lowercase();
        targets.into_iter().find(|a| {
            a.name.eq_ignore_ascii_case(&lower)
                || a.filename.eq_ignore_ascii_case(&lower)
                || lower.starts_with(&a.name.to_ascii_lowercase())
                || a.name.to_ascii_lowercase().starts_with(&lower)
        })
    }
}
