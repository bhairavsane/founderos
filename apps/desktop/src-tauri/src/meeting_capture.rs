use crate::meeting_session::MeetingServiceState;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::sync::mpsc;

pub fn ensure_preroll_worker(state: &Arc<MeetingServiceState>) {
    #[cfg(target_os = "windows")]
    {
        if state.audio.is_preroll_capturing.swap(true, Ordering::SeqCst) { return; }
        let st = state.clone();
        std::thread::spawn(move || {
            let Ok(mic) = crate::meeting_wasapi_win::WasapiCaptureStream::open(crate::meeting_wasapi_win::CaptureSource::Microphone) else {
                st.audio.is_preroll_capturing.store(false, Ordering::SeqCst);
                return;
            };
            let loop_dev = crate::meeting_wasapi_win::WasapiCaptureStream::open(crate::meeting_wasapi_win::CaptureSource::SystemLoopback).ok();
            while st.audio.is_preroll_capturing.load(Ordering::Relaxed) && !st.audio.is_capturing.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(120));
                let ch0 = mic.read_resampled_16k_mono();
                let ch1 = loop_dev.as_ref().map(|d| d.read_resampled_16k_mono()).unwrap_or_default();
                if !ch0.is_empty() || !ch1.is_empty() { st.audio.record_probe_chunk(&ch0, &ch1, None); }
            }
            st.audio.is_preroll_capturing.store(false, Ordering::SeqCst);
        });
    }
    #[cfg(not(target_os = "windows"))]
    let _ = state;
}

pub fn spawn_capture_stream(state: Arc<MeetingServiceState>) -> mpsc::Receiver<(Vec<i16>, Vec<i16>)> {
    let (tx, rx) = mpsc::channel::<(Vec<i16>, Vec<i16>)>(64);
    #[cfg(target_os = "windows")]
    std::thread::spawn(move || {
        let Ok(mic) = crate::meeting_wasapi_win::WasapiCaptureStream::open(crate::meeting_wasapi_win::CaptureSource::Microphone) else {
            crate::app_logger::log_event("WARN", "meetings", "Windows WASAPI microphone capture unavailable");
            return;
        };
        let loop_dev = crate::meeting_wasapi_win::WasapiCaptureStream::open(crate::meeting_wasapi_win::CaptureSource::SystemLoopback).ok();
        while state.audio.is_capturing.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(120));
            let ch0 = mic.read_resampled_16k_mono();
            let ch1 = loop_dev.as_ref().map(|d| d.read_resampled_16k_mono()).unwrap_or_default();
            if (!ch0.is_empty() || !ch1.is_empty()) && tx.blocking_send((ch0, ch1)).is_err() { break; }
        }
    });
    #[cfg(not(target_os = "windows"))]
    std::thread::spawn(move || {
        use crate::meeting_audio::SAMPLE_RATE_HZ;
        use std::io::Read;
        use std::process::{Command, Stdio};
        let mut cmd = Command::new("ffmpeg");
        #[cfg(target_os = "macos")] cmd.args(["-f", "avfoundation", "-i", ":0"]);
        #[cfg(target_os = "linux")] cmd.args(["-f", "pulse", "-i", "default"]);
        cmd.args(["-ac", "1", "-ar", "16000", "-f", "s16le", "-loglevel", "error", "pipe:1"]).stdout(Stdio::piped()).stderr(Stdio::null());
        let Ok(mut child) = cmd.spawn() else { return; };
        let Some(mut stdout) = child.stdout.take() else { let _ = child.kill(); return; };
        let mut raw = vec![0u8; SAMPLE_RATE_HZ];
        while state.audio.is_capturing.load(Ordering::Relaxed) {
            let Ok(n) = stdout.read(&mut raw) else { break };
            if n < 2 { break; }
            let ch0: Vec<i16> = raw[..n - (n % 2)].as_chunks::<2>().0.iter().copied().map(i16::from_le_bytes).collect();
            if tx.blocking_send((ch0, Vec::new())).is_err() { break; }
        }
        let _ = child.kill();
    });
    rx
}
