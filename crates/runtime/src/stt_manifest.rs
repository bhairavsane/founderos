use crate::model_manifest::ModelArtifact;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const PARAKEET_MODEL_DIR: &str = "parakeet-tdt-0.6b-v3-int8";
pub const MOONSHINE_TINY_DIR: &str = "moonshine-tiny-en-int8";
pub const MOONSHINE_BASE_DIR: &str = "moonshine-base-en-int8";

const PARAKEET_COMMIT: &str = "ed5d745623472f97cfc2e6c2916ee248798fc5a8";
const MOONSHINE_TINY_COMMIT: &str = "bf2b762c076d8ea61e2af0b3851c9564fb77552e";
const MOONSHINE_BASE_COMMIT: &str = "052b0798ad1bf046a140fdd4efcd9426530fa3f5";
const WHISPER_COMMIT: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";
const TOKENS_SHA256: &str = "1165c2aeb9f72f457a83be2d459a09054f27490acd9b41bd43794dfd25e296ea";
const SHERPA_RELEASE: &str = "v2.0.3";

fn art(name: &str, commit: &str, filename: String, url: String, size_bytes: u64, sha: &str, engine: &str) -> ModelArtifact {
    ModelArtifact {
        name: name.to_string(), repo_commit: commit.to_string(), filename, url,
        size_bytes, expected_sha256: sha.to_string(), engine_version: engine.to_string(),
    }
}

fn moonshine_bundle_for(prefix: &str, dir: &str, repo: &str, commit: &str, sizes: [u64; 5], shas: [&str; 5]) -> [ModelArtifact; 5] {
    let base = format!("https://huggingface.co/{repo}/resolve/{commit}");
    let files = ["preprocess.onnx", "encode.int8.onnx", "cached_decode.int8.onnx", "uncached_decode.int8.onnx", "tokens.txt"];
    let tags = ["preprocess", "encode", "cached", "uncached", "tokens"];
    std::array::from_fn(|i| art(
        &format!("{prefix}-{}", tags[i]), commit, format!("{dir}/{}", files[i]),
        format!("{base}/{}", files[i]), sizes[i], shas[i], "sherpa-onnx-2.0",
    ))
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

    spec.map(|(fname, remote_name, sz, sha)| art("sherpa-onnx-runtime", SHERPA_RELEASE, fname.into(), format!("{base}/{remote_name}"), sz, sha, SHERPA_RELEASE))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedSttManifest {
    pub parakeet_encoder: ModelArtifact,
    pub parakeet_decoder: ModelArtifact,
    pub parakeet_joiner: ModelArtifact,
    pub parakeet_tokens: ModelArtifact,
    pub moonshine_tiny: [ModelArtifact; 5],
    pub moonshine_base: [ModelArtifact; 5],
    pub whisper_medium: ModelArtifact,
    pub whisper_turbo: ModelArtifact,
}

impl Default for PinnedSttManifest {
    fn default() -> Self {
        let pk_base = format!("https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/{PARAKEET_COMMIT}");
        let wh_base = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/{WHISPER_COMMIT}");
        Self {
            parakeet_encoder: art("parakeet-tdt-0.6b-v3-encoder", PARAKEET_COMMIT, format!("{PARAKEET_MODEL_DIR}/encoder.int8.onnx"), format!("{pk_base}/encoder.int8.onnx"), 652_282_294, "1afbe69c1ffdabee94755f42e4daf1d93549131a3da11356bda84fcef0f2c479", "sherpa-onnx-2.0"),
            parakeet_decoder: art("parakeet-tdt-0.6b-v3-decoder", PARAKEET_COMMIT, format!("{PARAKEET_MODEL_DIR}/decoder.int8.onnx"), format!("{pk_base}/decoder.int8.onnx"), 11_845_274, "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5", "sherpa-onnx-2.0"),
            parakeet_joiner: art("parakeet-tdt-0.6b-v3-joiner", PARAKEET_COMMIT, format!("{PARAKEET_MODEL_DIR}/joiner.int8.onnx"), format!("{pk_base}/joiner.int8.onnx"), 6_355_277, "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98", "sherpa-onnx-2.0"),
            parakeet_tokens: art("parakeet-tdt-0.6b-v3-tokens", PARAKEET_COMMIT, format!("{PARAKEET_MODEL_DIR}/tokens.txt"), format!("{pk_base}/tokens.txt"), 93_939, "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d", "sherpa-onnx-2.0"),
            moonshine_tiny: moonshine_bundle_for(
                "moonshine-tiny-en", MOONSHINE_TINY_DIR, "csukuangfj/sherpa-onnx-moonshine-tiny-en-int8", MOONSHINE_TINY_COMMIT,
                [6_800_738, 18_249_187, 45_264_830, 53_216_096, 436_688],
                ["f33addce61a143460fe753b5ee5b7db255e5140b5b779c065b94f6c83ff0bf4e", "8774dfba578de027ec6595c2c654a0836434489bc963a0db124a7f181f571acb", "2aff28bba6a03d8dcf5c9feac45462629bae37317442299f28115ad09da773f6", "216737000dd5881a17aa043f6bbd286add33e4c3b0ae257153e2ec15438bdc41", TOKENS_SHA256],
            ),
            moonshine_base: moonshine_bundle_for(
                "moonshine-base-en", MOONSHINE_BASE_DIR, "csukuangfj/sherpa-onnx-moonshine-base-en-int8", MOONSHINE_BASE_COMMIT,
                [14_077_290, 50_311_494, 99_983_837, 122_120_451, 436_688],
                ["ffa630d395c5ccf76f5d4954be5b882df76aaf6491519ec01fd82ea7a3819fb2", "7e38770f776f2e5583a53b052936005df2ba5c833d7e09c2a5fd796b94bf73e2", "2db74e51cedf64a8b1be3c8192e0bb5e4923af0e90bd9e87f8e8771873f8ea03", "c01f4b35093bcac20d352d23a75a539e772964579f9d024a90e5e6f09cae9987", TOKENS_SHA256],
            ),
            whisper_medium: art("whisper-medium-q5_0", WHISPER_COMMIT, "ggml-medium-q5_0.bin".into(), format!("{wh_base}/ggml-medium-q5_0.bin"), 539_212_467, "19fea4b380c3a618ec4723c3eef2eb785ffba0d0538cf43f8f235e7b3b34220f", "whisper.cpp-1.7"),
            whisper_turbo: art("whisper-large-v3-turbo-q5_0", WHISPER_COMMIT, "ggml-large-v3-turbo-q5_0.bin".into(), format!("{wh_base}/ggml-large-v3-turbo-q5_0.bin"), 574_041_195, "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2", "whisper.cpp-1.7"),
        }
    }
}

fn all_installed(models_dir: &Path, items: &[&ModelArtifact]) -> bool {
    items.iter().all(|a| {
        let p = models_dir.join(&a.filename);
        p.is_file() && std::fs::metadata(&p).map(|m| m.len() >= a.size_bytes / 2).unwrap_or(false)
    })
}

impl PinnedSttManifest {
    pub fn parakeet_bundle(&self) -> [&ModelArtifact; 4] {
        [&self.parakeet_encoder, &self.parakeet_decoder, &self.parakeet_joiner, &self.parakeet_tokens]
    }
    pub fn parakeet_total_bytes(&self) -> u64 { self.parakeet_bundle().iter().map(|a| a.size_bytes).sum() }
    pub fn moonshine_tiny_total_bytes(&self) -> u64 { self.moonshine_tiny.iter().map(|a| a.size_bytes).sum() }
    pub fn moonshine_base_total_bytes(&self) -> u64 { self.moonshine_base.iter().map(|a| a.size_bytes).sum() }
    pub fn is_parakeet_installed(&self, models_dir: &Path) -> bool { all_installed(models_dir, &self.parakeet_bundle()) }
    pub fn is_moonshine_tiny_installed(&self, models_dir: &Path) -> bool {
        let refs: Vec<&ModelArtifact> = self.moonshine_tiny.iter().collect();
        all_installed(models_dir, &refs)
    }
    pub fn is_moonshine_base_installed(&self, models_dir: &Path) -> bool {
        let refs: Vec<&ModelArtifact> = self.moonshine_base.iter().collect();
        all_installed(models_dir, &refs)
    }
    pub fn is_whisper_medium_installed(&self, models_dir: &Path) -> bool { all_installed(models_dir, &[&self.whisper_medium]) }
    pub fn is_whisper_installed(&self, models_dir: &Path) -> bool {
        all_installed(models_dir, &[&self.whisper_turbo]) || self.is_whisper_medium_installed(models_dir)
    }

    pub fn bundle_for(&self, name: &str) -> Option<Vec<&ModelArtifact>> {
        let low = name.to_ascii_lowercase();
        if low == "parakeet-tdt-0.6b-v3" { return Some(self.parakeet_bundle().into()); }
        if low == "moonshine-tiny-en" { return Some(self.moonshine_tiny.iter().collect()); }
        if low == "moonshine-base-en" { return Some(self.moonshine_base.iter().collect()); }
        if low == "whisper-medium-q5_0" { return Some(vec![&self.whisper_medium]); }
        if low == "whisper-large-v3-turbo-q5_0" || low == "whisper-turbo" { return Some(vec![&self.whisper_turbo]); }
        self.find_artifact(name).map(|a| vec![a])
    }

    pub fn find_artifact(&self, name: &str) -> Option<&ModelArtifact> {
        let low = name.to_ascii_lowercase();
        self.parakeet_bundle().into_iter()
            .chain(self.moonshine_tiny.iter())
            .chain(self.moonshine_base.iter())
            .chain([&self.whisper_medium, &self.whisper_turbo])
            .find(|a| a.name.eq_ignore_ascii_case(&low) || a.filename.eq_ignore_ascii_case(&low))
    }
}
