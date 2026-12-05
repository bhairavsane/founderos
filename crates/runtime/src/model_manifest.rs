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
                expected_sha256: "2188ac1deca4b77dffefd603c2776a9d76d9d74ec01841392982ebb840b09135".to_string(),
                engine_version: "llama.cpp-b12973".to_string(),
            },
            embedding_projector: ModelArtifact {
                name: "mmproj-embeddinggemma-2-740m-f16".to_string(),
                repo_commit: "6ea3e3a309d12a4779cfda98b8c19800d2d5da71".to_string(),
                filename: "mmproj-embeddinggemma-2-q8_0.gguf".to_string(),
                url: "https://huggingface.co/ggml-org/embeddinggemma-2-GGUF/resolve/main/mmproj-embeddinggemma-2-Q8_0.gguf".to_string(),
                size_bytes: 554_821_056,
                expected_sha256: "0531309472a6bc6f4b146c3736eee7795ec9db1903c25490d3c937490cef6dd8".to_string(),
                engine_version: "llama.cpp-b12973".to_string(),
            },
            chat_standard: ModelArtifact {
                name: "llama-3.2-3b-instruct-q4_k_m".to_string(),
                repo_commit: "5ab33fa94d1d04e903623ae72c95d1696f09f9e8".to_string(),
                filename: "llama-3.2-3b-instruct-q4_k_m.gguf".to_string(),
                url: "https://huggingface.co/bartowski/Llama-3.2-3B-Instruct-GGUF/resolve/main/Llama-3.2-3B-Instruct-Q4_K_M.gguf".to_string(),
                size_bytes: 2_019_377_696,
                expected_sha256: "6c1a2b41161032677be168d354123594c0e6e67d2b9227c84f296ad037c728ff".to_string(),
                engine_version: "llama.cpp-b12973".to_string(),
            },
            chat_lite: ModelArtifact {
                name: "smollm2-1.7b-instruct-q4_k_m".to_string(),
                repo_commit: "2d4a76a30b4af41ecd395c35725ac11688d4cfe4".to_string(),
                filename: "smollm2-1.7b-instruct-q4_k_m.gguf".to_string(),
                url: "https://huggingface.co/HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF/resolve/main/smollm2-1.7b-instruct-q4_k_m.gguf".to_string(),
                size_bytes: 1_055_609_536,
                expected_sha256: "decd2598bc2c8ed08c19adc3c8fdd461ee19ed5708679d1c54ef54a5a30d4f33".to_string(),
                engine_version: "llama.cpp-b12973".to_string(),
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
