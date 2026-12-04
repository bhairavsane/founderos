#![cfg(target_os = "windows")]

use std::collections::HashSet;
use std::path::Path;
use windows::core::Interface;
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eRender, IAudioCaptureClient, IAudioClient,
    IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AudioSessionStateActive, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};

const WAVE_FORMAT_EXT: u16 = 0xFFFE;
const WAVE_FORMAT_PCM_TAG: u16 = 1;

struct ComGuard(bool);
impl ComGuard {
    fn enter() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.0 == 0 || hr.0 == 1)
    }
}
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 { unsafe { CoUninitialize(); } }
    }
}

fn to_wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

fn reg_read_u64(hkey: HKEY, name: &str) -> Option<u64> {
    let mut val = 0u64;
    let mut sz = std::mem::size_of::<u64>() as u32;
    let mut kind = 0u32;
    let rc = unsafe {
        RegQueryValueExW(hkey, to_wide(name).as_ptr(), std::ptr::null(), &mut kind, (&mut val as *mut u64).cast(), &mut sz)
    };
    (rc == ERROR_SUCCESS && sz == 8).then_some(val)
}

fn scan_consent_subkey(subpath: &str, non_packaged: bool, out: &mut HashSet<String>) {
    let mut root: HKEY = std::ptr::null_mut();
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, to_wide(subpath).as_ptr(), 0, KEY_READ, &mut root) };
    if rc != ERROR_SUCCESS || root.is_null() { return; }
    for idx in 0..256u32 {
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let er = unsafe { RegEnumKeyExW(root, idx, buf.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        if er != ERROR_SUCCESS { break; }
        let name = String::from_utf16_lossy(&buf[..len as usize]);
        let mut child: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(root, to_wide(&name).as_ptr(), 0, KEY_READ, &mut child) } == ERROR_SUCCESS && !child.is_null() {
            let start = reg_read_u64(child, "LastUsedTimeStart").unwrap_or(0);
            let stop = reg_read_u64(child, "LastUsedTimeStop").unwrap_or(1);
            unsafe { RegCloseKey(child); }
            if start > 0 && stop == 0 {
                if non_packaged {
                    let norm = name.replace('#', "\\");
                    if let Some(stem) = Path::new(&norm).file_stem().and_then(|s| s.to_str()) {
                        out.insert(stem.to_ascii_lowercase());
                    }
                } else if let Some(pkg) = name.split('_').next() {
                    out.insert(pkg.to_ascii_lowercase());
                }
            }
        }
    }
    unsafe { RegCloseKey(root); }
}

pub fn query_active_mic_processes() -> HashSet<String> {
    let mut out = HashSet::new();
    let base = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    scan_consent_subkey(base, false, &mut out);
    scan_consent_subkey(&format!(r"{base}\NonPackaged"), true, &mut out);

    let _com = ComGuard::enter();
    unsafe {
        if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
            for role in [eCommunications, eConsole] {
                let Ok(dev) = en.GetDefaultAudioEndpoint(eCapture, role) else { continue };
                let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                let Ok(list) = mgr.GetSessionEnumerator() else { continue };
                let count = list.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(ctl) = list.GetSession(i) else { continue };
                    let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                    if ctl2.GetState().ok() == Some(AudioSessionStateActive) {
                        if let Ok(pid) = ctl2.GetProcessId() {
                            if let Some(name) = crate::meeting_probe_os::query_windows_proc_name(pid) {
                                out.insert(name.to_ascii_lowercase());
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy)]
pub enum CaptureSource { Microphone, SystemLoopback }

pub struct WasapiCaptureStream {
    _com: ComGuard,
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    sample_rate: u32,
    is_float: bool,
    bits_per_sample: u16,
}

impl WasapiCaptureStream {
    pub fn open(source: CaptureSource) -> Result<Self, String> {
        let com = ComGuard::enter();
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("MMDeviceEnumerator: {e}"))?;
            let device = match source {
                CaptureSource::Microphone => enumerator
                    .GetDefaultAudioEndpoint(eCapture, eCommunications)
                    .or_else(|_| enumerator.GetDefaultAudioEndpoint(eCapture, eConsole))
                    .map_err(|e| format!("Mic endpoint: {e}"))?,
                CaptureSource::SystemLoopback => enumerator
                    .GetDefaultAudioEndpoint(eRender, eConsole)
                    .map_err(|e| format!("Loopback endpoint: {e}"))?,
            };
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|e| format!("IAudioClient: {e}"))?;
            let fmt_ptr = client.GetMixFormat().map_err(|e| format!("GetMixFormat: {e}"))?;
            let fmt: WAVEFORMATEX = *fmt_ptr;
            let channels = fmt.nChannels.max(1) as usize;
            let sample_rate = fmt.nSamplesPerSec.max(8_000);
            let bits_per_sample = fmt.wBitsPerSample;
            let is_float = if fmt.wFormatTag == WAVE_FORMAT_IEEE_FLOAT as u16 {
                true
            } else if fmt.wFormatTag == WAVE_FORMAT_EXT {
                let ext = &*(fmt_ptr as *const WAVEFORMATEXTENSIBLE);
                let sub = std::ptr::addr_of!(ext.SubFormat).read_unaligned();
                sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
            } else {
                false
            };
            let flags = match source {
                CaptureSource::Microphone => 0,
                CaptureSource::SystemLoopback => AUDCLNT_STREAMFLAGS_LOOPBACK,
            };
            let init_res = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, fmt_ptr, None);
            CoTaskMemFree(Some(fmt_ptr.cast()));
            init_res.map_err(|e| format!("IAudioClient::Initialize: {e}"))?;
            let capture: IAudioCaptureClient = client.GetService().map_err(|e| format!("IAudioCaptureClient: {e}"))?;
            client.Start().map_err(|e| format!("IAudioClient::Start: {e}"))?;
            Ok(Self { _com: com, client, capture, channels, sample_rate, is_float, bits_per_sample })
        }
    }

    pub fn read_resampled_16k_mono(&self) -> Vec<i16> {
        let mut mono = Vec::<f32>::new();
        unsafe {
            while let Ok(pkt_frames) = self.capture.GetNextPacketSize() {
                if pkt_frames == 0 { break; }
                let (mut data_ptr, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                if self.capture.GetBuffer(&mut data_ptr, &mut frames, &mut flags, None, None).is_err() {
                    break;
                }
                let fcount = frames as usize;
                if (flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data_ptr.is_null() {
                    mono.resize(mono.len() + fcount, 0.0);
                } else {
                    self.decode_frames_to_mono(data_ptr, fcount, &mut mono);
                }
                let _ = self.capture.ReleaseBuffer(frames);
            }
        }
        resample_mono_to_16k(&mono, self.sample_rate)
    }

    unsafe fn decode_frames_to_mono(&self, data: *const u8, frames: usize, out: &mut Vec<f32>) {
        let total = frames * self.channels;
        if self.is_float && self.bits_per_sample == 32 {
            let mut buf = vec![0.0f32; total];
            std::ptr::copy_nonoverlapping(data.cast::<f32>(), buf.as_mut_ptr(), total);
            for f in 0..frames {
                let sum: f32 = buf[f * self.channels..(f + 1) * self.channels].iter().sum();
                out.push((sum / self.channels as f32).clamp(-1.0, 1.0));
            }
        } else if !self.is_float && self.bits_per_sample == 16 && WAVE_FORMAT_PCM_TAG == 1 {
            let mut buf = vec![0i16; total];
            std::ptr::copy_nonoverlapping(data.cast::<i16>(), buf.as_mut_ptr(), total);
            for f in 0..frames {
                let sum: f32 = buf[f * self.channels..(f + 1) * self.channels].iter().map(|&s| f32::from(s) / 32768.0).sum();
                out.push((sum / self.channels as f32).clamp(-1.0, 1.0));
            }
        }
    }
}

impl Drop for WasapiCaptureStream {
    fn drop(&mut self) {
        unsafe { let _ = self.client.Stop(); }
    }
}

fn resample_mono_to_16k(mono: &[f32], src_rate: u32) -> Vec<i16> {
    if mono.is_empty() { return Vec::new(); }
    if src_rate == 16_000 {
        return mono.iter().map(|&x| (x.clamp(-1.0, 1.0) * 32767.0) as i16).collect();
    }
    let ratio = src_rate as f64 / 16_000.0;
    let out_len = ((mono.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = mono[idx.min(mono.len() - 1)];
        let b = mono[(idx + 1).min(mono.len() - 1)];
        let v = a + (b - a) * frac;
        out.push((v.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    out
}
