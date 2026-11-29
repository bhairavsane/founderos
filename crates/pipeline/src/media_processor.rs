use crate::error::PipelineError;
use std::path::Path;
use std::process::Command;

pub struct MediaProcessor {
    ffmpeg_binary: String,
}

impl Default for MediaProcessor {
    fn default() -> Self {
        Self {
            ffmpeg_binary: "ffmpeg".to_string(),
        }
    }
}

impl MediaProcessor {
    pub fn new(ffmpeg_binary: String) -> Self {
        Self { ffmpeg_binary }
    }

    pub fn extract_audio_16k(
        &self,
        input_path: &Path,
        output_wav: &Path,
    ) -> Result<(), PipelineError> {
        let output = Command::new(&self.ffmpeg_binary)
            .args([
                "-y",
                "-i",
                input_path.to_str().unwrap_or_default(),
                "-ar",
                "16000",
                "-ac",
                "1",
                "-c:a",
                "pcm_s16le",
                output_wav.to_str().unwrap_or_default(),
            ])
            .output()
            .map_err(|e| PipelineError::Media(format!("Failed to run ffmpeg: {e}")))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(PipelineError::Media(format!(
                "FFmpeg audio extraction failed: {err}"
            )));
        }
        Ok(())
    }

    pub fn extract_scene_keyframes(
        &self,
        input_path: &Path,
        output_pattern: &Path,
        scene_threshold: f64,
    ) -> Result<Vec<f64>, PipelineError> {
        let filter = format!("select='gt(scene,{scene_threshold})',showinfo");
        let output = Command::new(&self.ffmpeg_binary)
            .args([
                "-y",
                "-i",
                input_path.to_str().unwrap_or_default(),
                "-vf",
                &filter,
                "-vsync",
                "vfr",
                output_pattern.to_str().unwrap_or_default(),
            ])
            .output()
            .map_err(|e| PipelineError::Media(format!("Failed to run ffmpeg: {e}")))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(PipelineError::Media(format!(
                "FFmpeg scene extraction failed: {err}"
            )));
        }

        let stderr = String::from_utf8_lossy(&output.stderr);
        let mut timestamps = Vec::new();
        for line in stderr.lines() {
            if line.contains("pts_time:") {
                if let Some(pos) = line.find("pts_time:") {
                    let sub = &line[pos + 9..];
                    if let Some(end) = sub.find(' ') {
                        if let Ok(ts) = sub[..end].parse::<f64>() {
                            timestamps.push(ts);
                        }
                    }
                }
            }
        }
        Ok(timestamps)
    }

    pub fn probe_audio_duration_secs(&self, bytes: &[u8]) -> f64 {
        if bytes.len() >= 44 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
            let byte_rate = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]) as f64;
            if byte_rate > 0.0 {
                return ((bytes.len() - 44) as f64 / byte_rate).clamp(1.0, 3600.0);
            }
        }
        30.0
    }

    pub fn extract_video_keyframes_bytes(&self, input_path: &Path) -> Vec<(f64, Vec<u8>)> {
        let tmp_dir = std::env::temp_dir().join(format!("founderos_kf_{}", uuid::Uuid::new_v4()));
        if std::fs::create_dir_all(&tmp_dir).is_err() {
            return Vec::new();
        }
        let pattern = tmp_dir.join("frame_%03d.jpg");
        let out = self.extract_scene_keyframes(input_path, &pattern, 0.3).ok();
        let mut frames = Vec::new();
        if let Some(timestamps) = out {
            for (idx, ts) in timestamps.into_iter().take(12).enumerate() {
                let p = tmp_dir.join(format!("frame_{:03}.jpg", idx + 1));
                if let Ok(bytes) = std::fs::read(&p) {
                    if !bytes.is_empty() {
                        frames.push((ts, bytes));
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
        frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_processor_creation() {
        let proc = MediaProcessor::default();
        assert_eq!(proc.ffmpeg_binary, "ffmpeg");
    }
}
