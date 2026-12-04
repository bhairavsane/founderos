use crate::error::RuntimeError;
use crate::stt_manifest::{PinnedSttManifest, MOONSHINE_BASE_DIR, MOONSHINE_TINY_DIR};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

const PARAKEET_EU_LANGS: &[&str] = &[
    "auto", "en", "es", "fr", "de", "it", "pt", "nl", "pl", "ru", "uk", "cs", "sk",
    "bg", "hr", "da", "et", "fi", "el", "hu", "lv", "lt", "mt", "ro", "sl", "sv",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SttEngineKind {
    ParakeetTdt06bV3,
    MoonshineBaseEn,
    WhisperLargeV3Turbo,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SttStatusPayload {
    pub active_engine: SttEngineKind,
    pub parakeet_weights_installed: bool,
    pub moonshine_weights_installed: bool,
    pub whisper_weights_installed: bool,
    pub parakeet_binary_found: bool,
    pub whisper_binary_found: bool,
    pub reason: Option<String>,
}

#[async_trait]
pub trait SttProvider: Send + Sync {
    async fn transcribe_pcm_i16(&self, samples: &[i16], sample_rate_hz: u32, language_hint: Option<&str>) -> Result<String, RuntimeError>;
}

pub fn is_parakeet_supported_lang(lang: Option<&str>) -> bool {
    let code = lang.unwrap_or("auto").trim().to_ascii_lowercase();
    code.is_empty() || PARAKEET_EU_LANGS.contains(&code.as_str())
}

pub fn select_stt_engine(parakeet_ready: bool, whisper_ready: bool, language_hint: Option<&str>) -> SttEngineKind {
    select_stt_engine_full(parakeet_ready, false, whisper_ready, language_hint)
}

pub fn select_stt_engine_full(parakeet_ready: bool, moonshine_ready: bool, whisper_ready: bool, language_hint: Option<&str>) -> SttEngineKind {
    let is_en = is_parakeet_supported_lang(language_hint);
    if parakeet_ready && is_en { SttEngineKind::ParakeetTdt06bV3 }
    else if moonshine_ready && is_en { SttEngineKind::MoonshineBaseEn }
    else if whisper_ready { SttEngineKind::WhisperLargeV3Turbo }
    else if parakeet_ready { SttEngineKind::ParakeetTdt06bV3 }
    else if moonshine_ready { SttEngineKind::MoonshineBaseEn }
    else { SttEngineKind::Unavailable }
}

pub fn encode_pcm16_wav(samples: &[i16], sample_rate_hz: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF"); out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt "); out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate_hz.to_le_bytes()); out.extend_from_slice(&(sample_rate_hz * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data"); out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples { out.extend_from_slice(&s.to_le_bytes()); }
    out
}

pub fn discover_stt_binary(candidates: &[&str]) -> Option<PathBuf> {
    if let Ok(h) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let base = PathBuf::from(h).join(".nodra").join("bin");
        for dir in [base.clone(), base.join("sherpa-onnx").join("bin")] {
            for name in candidates {
                let exe = if cfg!(windows) { format!("{name}.exe") } else { (*name).to_string() };
                let p = dir.join(exe);
                if p.is_file() { return Some(p); }
            }
        }
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in candidates {
            let exe = if cfg!(windows) { format!("{name}.exe") } else { (*name).to_string() };
            let p = dir.join(exe);
            if p.is_file() { return Some(p); }
        }
    }
    None
}

pub struct LocalSttAdapter { models_dir: PathBuf, manifest: PinnedSttManifest }

impl LocalSttAdapter {
    pub fn new(models_dir: PathBuf) -> Self { Self { models_dir, manifest: PinnedSttManifest::default() } }

    pub fn status(&self, language_hint: Option<&str>) -> SttStatusPayload {
        let pk_w = self.manifest.is_parakeet_installed(&self.models_dir);
        let ms_w = self.manifest.is_moonshine_base_installed(&self.models_dir) || self.manifest.is_moonshine_tiny_installed(&self.models_dir);
        let wh_w = self.manifest.is_whisper_installed(&self.models_dir);
        let pk_b = discover_stt_binary(&["sherpa-onnx-offline", "sherpa-onnx"]).is_some();
        let wh_b = discover_stt_binary(&["whisper-cli", "whisper-cpp", "main"]).is_some();
        let active = select_stt_engine_full(pk_w && pk_b, ms_w && pk_b, wh_w && wh_b, language_hint);
        let reason = match active {
            SttEngineKind::Unavailable if (pk_w || ms_w) && !pk_b => Some("Weights installed — click Setup Speech Engine (~26 MB) to enable live transcription.".to_string()),
            SttEngineKind::Unavailable if wh_w && !wh_b => Some("Whisper weights found — install whisper-cli in ~/.nodra/bin or setup Parakeet/Moonshine.".to_string()),
            SttEngineKind::Unavailable => Some("Download a speech model below (or in Settings) to enable offline call transcription.".to_string()),
            _ => None,
        };
        SttStatusPayload {
            active_engine: active, parakeet_weights_installed: pk_w, moonshine_weights_installed: ms_w,
            whisper_weights_installed: wh_w, parakeet_binary_found: pk_b, whisper_binary_found: wh_b, reason,
        }
    }

    fn run_cli_no_window(bin: &Path, args: &[String]) -> Result<String, RuntimeError> {
        let mut cmd = Command::new(bin);
        cmd.args(args);
        if let Some(bin_dir) = bin.parent() {
            let lib_dir = bin_dir.parent().map(|p| p.join("lib")).unwrap_or_else(|| bin_dir.to_path_buf());
            let mut extra = vec![bin_dir.to_path_buf(), lib_dir];
            if let Some(cur) = std::env::var_os("PATH") { extra.extend(std::env::split_paths(&cur)); }
            if let Ok(joined) = std::env::join_paths(&extra) { cmd.env("PATH", joined); }
            #[cfg(target_os = "macos")] if let Some(p) = bin_dir.parent() { cmd.env("DYLD_LIBRARY_PATH", p.join("lib")); }
            #[cfg(target_os = "linux")] if let Some(p) = bin_dir.parent() { cmd.env("LD_LIBRARY_PATH", p.join("lib")); }
        }
        #[cfg(target_os = "windows")]
        { use std::os::windows::process::CommandExt; cmd.creation_flags(0x08000000); }
        let out = cmd.output().map_err(|e| RuntimeError::Embedding(format!("STT process failed: {e}")))?;
        if !out.status.success() { return Err(RuntimeError::Embedding(format!("STT exit {}", out.status))); }
        let text = String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('{')).collect::<Vec<_>>().join(" ");
        Ok(text.trim().to_string())
    }
}

#[async_trait]
impl SttProvider for LocalSttAdapter {
    async fn transcribe_pcm_i16(&self, samples: &[i16], sample_rate_hz: u32, language_hint: Option<&str>) -> Result<String, RuntimeError> {
        if samples.is_empty() { return Ok(String::new()); }
        let st = self.status(language_hint);
        let wav_path = std::env::temp_dir().join(format!("nodra_stt_{}.wav", uuid::Uuid::new_v4()));
        std::fs::write(&wav_path, encode_pcm16_wav(samples, sample_rate_hz)).map_err(|e| RuntimeError::Embedding(format!("WAV write failed: {e}")))?;
        let wav_str = wav_path.to_string_lossy().to_string();
        let res = match st.active_engine {
            SttEngineKind::ParakeetTdt06bV3 => {
                let bin = discover_stt_binary(&["sherpa-onnx-offline", "sherpa-onnx"]).ok_or_else(|| RuntimeError::Embedding("sherpa-onnx-offline missing".into()))?;
                let args = vec![
                    format!("--tokens={}", self.models_dir.join(&self.manifest.parakeet_tokens.filename).display()),
                    format!("--encoder={}", self.models_dir.join(&self.manifest.parakeet_encoder.filename).display()),
                    format!("--decoder={}", self.models_dir.join(&self.manifest.parakeet_decoder.filename).display()),
                    format!("--joiner={}", self.models_dir.join(&self.manifest.parakeet_joiner.filename).display()),
                    "--model-type=nemo_transducer".to_string(), wav_str,
                ];
                tokio::task::spawn_blocking(move || Self::run_cli_no_window(&bin, &args)).await.map_err(|e| RuntimeError::Embedding(e.to_string()))?
            }
            SttEngineKind::MoonshineBaseEn => {
                let bin = discover_stt_binary(&["sherpa-onnx-offline", "sherpa-onnx"]).ok_or_else(|| RuntimeError::Embedding("sherpa-onnx-offline missing".into()))?;
                let dir_name = if self.manifest.is_moonshine_base_installed(&self.models_dir) { MOONSHINE_BASE_DIR } else { MOONSHINE_TINY_DIR };
                let d = self.models_dir.join(dir_name);
                let args = vec![
                    format!("--tokens={}", d.join("tokens.txt").display()),
                    format!("--moonshine-preprocessor={}", d.join("preprocess.onnx").display()),
                    format!("--moonshine-encoder={}", d.join("encode.int8.onnx").display()),
                    format!("--moonshine-uncached-decoder={}", d.join("uncached_decode.int8.onnx").display()),
                    format!("--moonshine-cached-decoder={}", d.join("cached_decode.int8.onnx").display()),
                    wav_str,
                ];
                tokio::task::spawn_blocking(move || Self::run_cli_no_window(&bin, &args)).await.map_err(|e| RuntimeError::Embedding(e.to_string()))?
            }
            SttEngineKind::WhisperLargeV3Turbo => {
                let bin = discover_stt_binary(&["whisper-cli", "whisper-cpp", "main"]).ok_or_else(|| RuntimeError::Embedding("whisper-cli missing".into()))?;
                let turbo_p = self.models_dir.join(&self.manifest.whisper_turbo.filename);
                let model_path = if turbo_p.is_file() { turbo_p } else { self.models_dir.join(&self.manifest.whisper_medium.filename) };
                let lang = language_hint.unwrap_or("auto").to_string();
                let args = vec!["-m".into(), model_path.to_string_lossy().to_string(), "-f".into(), wav_str, "-nt".into(), "-l".into(), lang];
                tokio::task::spawn_blocking(move || Self::run_cli_no_window(&bin, &args)).await.map_err(|e| RuntimeError::Embedding(e.to_string()))?
            }
            SttEngineKind::Unavailable => Err(RuntimeError::Embedding("No local STT engine ready".into())),
        };
        let _ = std::fs::remove_file(&wav_path);
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_parakeet_for_eu_and_falls_back_to_whisper_for_non_eu() {
        assert_eq!(select_stt_engine(true, true, Some("en")), SttEngineKind::ParakeetTdt06bV3);
        assert_eq!(select_stt_engine(true, true, Some("de")), SttEngineKind::ParakeetTdt06bV3);
        assert_eq!(select_stt_engine(true, true, Some("ja")), SttEngineKind::WhisperLargeV3Turbo);
        assert_eq!(select_stt_engine(false, true, Some("en")), SttEngineKind::WhisperLargeV3Turbo);
        assert_eq!(select_stt_engine(false, false, Some("en")), SttEngineKind::Unavailable);
        assert_eq!(select_stt_engine_full(false, true, false, Some("en")), SttEngineKind::MoonshineBaseEn);
    }
    #[test]
    fn encodes_valid_16k_mono_pcm_wav_header() {
        let wav = encode_pcm16_wav(&[100, -100, 0], 16_000);
        assert_eq!(&wav[0..4], b"RIFF"); assert_eq!(&wav[8..12], b"WAVE"); assert_eq!(wav.len(), 44 + 6);
    }
}
