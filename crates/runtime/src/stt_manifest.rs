use crate::model_manifest::ModelArtifact;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const PARAKEET_MODEL_DIR: &str = "parakeet-tdt-0.6b-v3-int8";
pub const MOONSHINE_MODEL_DIR: &str = "moonshine-base-en-int8";
const PARAKEET_COMMIT: &str = "ed5d745623472f97cfc2e6c2916ee248798fc5a8";
const WHISPER_COMMIT: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";
const SHERPA_RELEASE: &str = "v2.0.3";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedSttManifest {
    pub parakeet_encoder: ModelArtifact,
    pub parakeet_decoder: ModelArtifact,
    pub parakeet_joiner: ModelArtifact,
    pub parakeet_tokens: ModelArtifact,
    pub whisper_turbo: ModelArtifact,
}

impl Default for PinnedSttManifest {
    fn default() -> Self {
        let base = format!("https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/{PARAKEET_COMMIT}");
        Self {
            parakeet_encoder: ModelArtifact {
                name: "parakeet-tdt-0.6b-v3-encoder".to_string(),
                repo_commit: PARAKEET_COMMIT.to_string(),
                filename: format!("{PARAKEET_MODEL_DIR}/encoder.int8.onnx"),
                url: format!("{base}/encoder.int8.onnx"),
                size_bytes: 652_282_294,
                expected_sha256: "1afbe69c1ffdabee94755f42e4daf1d93549131a3da11356bda84fcef0f2c479".to_string(),
                engine_version: "sherpa-onnx-2.0".to_string(),
            },
            parakeet_decoder: ModelArtifact {
                name: "parakeet-tdt-0.6b-v3-decoder".to_string(),
                repo_commit: PARAKEET_COMMIT.to_string(),
                filename: format!("{PARAKEET_MODEL_DIR}/decoder.int8.onnx"),
                url: format!("{base}/decoder.int8.onnx"),
                size_bytes: 11_845_274,
                expected_sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5".to_string(),
                engine_version: "sherpa-onnx-2.0".to_string(),
            },
            parakeet_joiner: ModelArtifact {
                name: "parakeet-tdt-0.6b-v3-joiner".to_string(),
                repo_commit: PARAKEET_COMMIT.to_string(),
                filename: format!("{PARAKEET_MODEL_DIR}/joiner.int8.onnx"),
                url: format!("{base}/joiner.int8.onnx"),
                size_bytes: 6_355_277,
                expected_sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98".to_string(),
                engine_version: "sherpa-onnx-2.0".to_string(),
            },
            parakeet_tokens: ModelArtifact {
                name: "parakeet-tdt-0.6b-v3-tokens".to_string(),
                repo_commit: PARAKEET_COMMIT.to_string(),
                filename: format!("{PARAKEET_MODEL_DIR}/tokens.txt"),
                url: format!("{base}/tokens.txt"),
                size_bytes: 93_939,
                expected_sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d".to_string(),
                engine_version: "sherpa-onnx-2.0".to_string(),
            },
            whisper_turbo: ModelArtifact {
                name: "whisper-large-v3-turbo-q5_0".to_string(),
                repo_commit: WHISPER_COMMIT.to_string(),
                filename: "ggml-large-v3-turbo-q5_0.bin".to_string(),
                url: format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/{WHISPER_COMMIT}/ggml-large-v3-turbo-q5_0.bin"),
                size_bytes: 574_041_195,
                expected_sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2".to_string(),
                engine_version: "whisper.cpp-1.7".to_string(),
            },
        }
    }
}

pub fn sherpa_onnx_runtime_artifact() -> Option<ModelArtifact> {
    let base = format!("https://github.com/k2-fsa/sherpa-onnx/releases/download/{SHERPA_RELEASE}");
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    let spec = Some(("sherpa-onnx-win-x64.tar.bz2", "sherpa-onnx-v2.0.3-win-x64-shared-MD-Release-no-tts.tar.bz2", 26_028_350u64, "88adaac47d3b3fe5b341634fd17f8287340d1b99e23ba1b5a57ffc0a2a38d0bc"));
    #[cfg(target_os = "macos")]
    let spec = Some(("sherpa-onnx-osx.tar.bz2", "sherpa-onnx-v2.0.3-osx-universal2-shared-no-tts.tar.bz2", 43_399_439u64, "9fa9f41b28b961a32ff538ae640dd54f7e92c3c2942d1a41728f36153e747ce5"));
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let spec = Some(("sherpa-onnx-linux-x64.tar.bz2", "sherpa-onnx-v2.0.3-linux-x64-shared-no-tts.tar.bz2", 27_264_882u64, "c16987540bc90cd10bab271023b2dcfb0864892b5af74cb1c9a9c7f1c4efe3af"));
    #[cfg(not(any(all(target_os = "windows", target_arch = "x86_64"), target_os = "macos", all(target_os = "linux", target_arch = "x86_64"))))]
    let spec: Option<(&str, &str, u64, &str)> = None;

    spec.map(|(fname, remote_name, size_bytes, sha)| ModelArtifact {
        name: "sherpa-onnx-runtime".to_string(),
        repo_commit: SHERPA_RELEASE.to_string(),
        filename: fname.to_string(),
        url: format!("{base}/{remote_name}"),
        size_bytes,
        expected_sha256: sha.to_string(),
        engine_version: SHERPA_RELEASE.to_string(),
    })
}

impl PinnedSttManifest {
    pub fn parakeet_bundle(&self) -> [&ModelArtifact; 4] {
        [
            &self.parakeet_encoder,
            &self.parakeet_decoder,
            &self.parakeet_joiner,
            &self.parakeet_tokens,
        ]
    }

    pub fn parakeet_total_bytes(&self) -> u64 {
        self.parakeet_bundle().iter().map(|a| a.size_bytes).sum()
    }

    pub fn is_parakeet_installed(&self, models_dir: &Path) -> bool {
        self.parakeet_bundle().iter().all(|a| {
            let p = models_dir.join(&a.filename);
            p.is_file() && std::fs::metadata(&p).map(|m| m.len() >= a.size_bytes / 2).unwrap_or(false)
        })
    }

    pub fn is_moonshine_installed(&self, models_dir: &Path) -> bool {
        let dir = models_dir.join(MOONSHINE_MODEL_DIR);
        ["preprocess.onnx", "encode.int8.onnx", "uncached_decode.int8.onnx", "cached_decode.int8.onnx", "tokens.txt"]
            .iter()
            .all(|f| dir.join(f).is_file())
    }

    pub fn is_whisper_installed(&self, models_dir: &Path) -> bool {
        let p = models_dir.join(&self.whisper_turbo.filename);
        p.is_file() && std::fs::metadata(&p).map(|m| m.len() > 1_000_000).unwrap_or(false)
    }

    pub fn find_artifact(&self, name: &str) -> Option<&ModelArtifact> {
        let low = name.to_ascii_lowercase();
        let all = [
            &self.parakeet_encoder,
            &self.parakeet_decoder,
            &self.parakeet_joiner,
            &self.parakeet_tokens,
            &self.whisper_turbo,
        ];
        all.into_iter().find(|a| {
            a.name.eq_ignore_ascii_case(&low)
                || a.filename.eq_ignore_ascii_case(&low)
                || low == "whisper-turbo" && a.name.contains("whisper")
        })
    }
}
