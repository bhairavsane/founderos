use crate::meeting_native::DetectedWindowSignal;
#[cfg(not(target_os = "windows"))]
use crate::meeting_native::classify_active_mic_process;
#[cfg(target_os = "windows")]
use crate::meeting_native::{classify_meeting_window, correlate_active_mic_signals};
#[cfg(target_os = "macos")]
use crate::meeting_native::is_browser_process;
#[cfg(target_os = "macos")]
use nodra_domain::MeetingPlatform;
#[cfg(target_os = "windows")]
use std::collections::HashSet;

pub fn probe_active_meeting_windows() -> Vec<DetectedWindowSignal> {
    #[cfg(target_os = "windows")]
    { windows::scan_windows() }
    #[cfg(target_os = "macos")]
    { macos::scan_apps() }
    #[cfg(target_os = "linux")]
    { linux::scan_apps() }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    { Vec::new() }
}

#[cfg(target_os = "windows")]
pub fn query_windows_proc_name(pid: u32) -> Option<String> {
    windows::query_proc_name(pid)
}

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct EnumCtx { signals: Vec<DetectedWindowSignal>, visible_procs: HashSet<String> }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        if IsWindowVisible(hwnd) == 0 { return 1; }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let proc_name = query_proc_name(pid).unwrap_or_default();
        let ctx = &mut *(lparam as *mut EnumCtx);
        if !proc_name.is_empty() { ctx.visible_procs.insert(proc_name.to_ascii_lowercase()); }
        let mut title_buf = [0u16; 256];
        let t_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        if t_len <= 0 { return 1; }
        let title = String::from_utf16_lossy(&title_buf[..t_len as usize]);
        let mut cls_buf = [0u16; 128];
        let c_len = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        let class_name = if c_len > 0 { String::from_utf16_lossy(&cls_buf[..c_len as usize]) } else { String::new() };
        if let Some(platform) = classify_meeting_window(&proc_name, &class_name, &title) {
            ctx.signals.push(DetectedWindowSignal { platform, title, process_name: proc_name, mic_active: true });
        }
        1
    }

    pub fn query_proc_name(pid: u32) -> Option<String> {
        if pid == 0 { return None; }
        unsafe {
            let handle = OpenProcess(0x1000, 0, pid);
            if handle.is_null() { return None; }
            let mut buf = [0u16; 260];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(handle);
            if ok == 0 || len == 0 { return None; }
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            std::path::Path::new(&full).file_stem().and_then(|s| s.to_str()).map(str::to_string)
        }
    }

    pub fn scan_windows() -> Vec<DetectedWindowSignal> {
        let mut ctx = EnumCtx { signals: Vec::new(), visible_procs: HashSet::new() };
        unsafe { let _ = EnumWindows(Some(enum_cb), (&mut ctx as *mut EnumCtx) as LPARAM); }
        let mic_procs = crate::meeting_wasapi_win::query_active_mic_processes();
        correlate_active_mic_signals(&ctx.visible_procs, &mic_procs, &mut ctx.signals);
        ctx.signals
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use objc2_app_kit::NSWorkspace;

    #[repr(C)]
    struct AudioObjectPropertyAddress { m_selector: u32, m_scope: u32, m_element: u32 }
    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyDataSize(in_object_id: u32, in_addr: *const AudioObjectPropertyAddress, qual_sz: u32, qual: *const std::ffi::c_void, out_sz: *mut u32) -> i32;
        fn AudioObjectGetPropertyData(in_object_id: u32, in_addr: *const AudioObjectPropertyAddress, qual_sz: u32, qual: *const std::ffi::c_void, io_sz: *mut u32, out_data: *mut std::ffi::c_void) -> i32;
    }

    fn is_device_mic_running(dev_id: u32) -> bool {
        if dev_id == 0 { return false; }
        let addr_run = AudioObjectPropertyAddress { m_selector: u32::from_be_bytes(*b"gone"), m_scope: u32::from_be_bytes(*b"glob"), m_element: 0 };
        let (mut running, mut rsz) = (0u32, std::mem::size_of::<u32>() as u32);
        unsafe { AudioObjectGetPropertyData(dev_id, &addr_run, 0, std::ptr::null(), &mut rsz, (&mut running as *mut u32).cast()) == 0 && running != 0 }
    }

    fn is_any_mic_running() -> bool {
        let addr_devs = AudioObjectPropertyAddress { m_selector: u32::from_be_bytes(*b"dev#"), m_scope: u32::from_be_bytes(*b"glob"), m_element: 0 };
        let mut bytes = 0u32;
        if unsafe { AudioObjectGetPropertyDataSize(1, &addr_devs, 0, std::ptr::null(), &mut bytes) } == 0 && bytes >= 4 {
            let mut devs = vec![0u32; (bytes as usize) / std::mem::size_of::<u32>()];
            if unsafe { AudioObjectGetPropertyData(1, &addr_devs, 0, std::ptr::null(), &mut bytes, devs.as_mut_ptr().cast()) } == 0 {
                let addr_in = AudioObjectPropertyAddress { m_selector: u32::from_be_bytes(*b"stm#"), m_scope: u32::from_be_bytes(*b"inpt"), m_element: 0 };
                for dev_id in devs {
                    let mut st_sz = 0u32;
                    if unsafe { AudioObjectGetPropertyDataSize(dev_id, &addr_in, 0, std::ptr::null(), &mut st_sz) } == 0 && st_sz > 0 && is_device_mic_running(dev_id) {
                        return true;
                    }
                }
            }
        }
        let addr_dev = AudioObjectPropertyAddress { m_selector: u32::from_be_bytes(*b"dIn "), m_scope: u32::from_be_bytes(*b"glob"), m_element: 0 };
        let (mut dev_id, mut sz) = (0u32, std::mem::size_of::<u32>() as u32);
        unsafe { AudioObjectGetPropertyData(1, &addr_dev, 0, std::ptr::null(), &mut sz, (&mut dev_id as *mut u32).cast()) == 0 && is_device_mic_running(dev_id) }
    }

    fn format_signal_title(platform: MeetingPlatform, app_name: &str) -> String {
        match platform {
            MeetingPlatform::GoogleMeet => format!("Google Meet ({app_name})"),
            _ => app_name.to_string(),
        }
    }

    pub fn scan_apps() -> Vec<DetectedWindowSignal> {
        let mut out = Vec::new();
        let mic_running = is_any_mic_running();
        let ws = NSWorkspace::sharedWorkspace();
        let front = ws.frontmostApplication().and_then(|a| a.localizedName()).map(|n| n.to_string().to_ascii_lowercase());
        for app in ws.runningApplications().iter() {
            let Some(name) = app.localizedName().map(|n| n.to_string()) else { continue };
            let low = name.to_ascii_lowercase();
            if low.contains("zoom.us") || low.contains("microsoft teams") {
                let platform = if low.contains("zoom") { MeetingPlatform::Zoom } else { MeetingPlatform::MsTeams };
                out.push(DetectedWindowSignal { platform, title: name, process_name: low, mic_active: true });
            } else if mic_running && (is_browser_process(&low) || low.contains("slack") || low.contains("webex")) && front.as_deref() == Some(low.as_str()) {
                let platform = classify_active_mic_process(&low).unwrap_or(MeetingPlatform::GoogleMeet);
                out.push(DetectedWindowSignal { platform, title: format_signal_title(platform, &name), process_name: low, mic_active: true });
            }
        }
        if out.is_empty() && mic_running {
            for app in ws.runningApplications().iter() {
                let Some(name) = app.localizedName().map(|n| n.to_string()) else { continue };
                let low = name.to_ascii_lowercase();
                if let Some(platform) = classify_active_mic_process(&low) {
                    out.push(DetectedWindowSignal { platform, title: format_signal_title(platform, &name), process_name: low, mic_active: true });
                    break;
                }
            }
        }
        out
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    fn is_alsa_capture_running() -> bool {
        let Ok(cards) = std::fs::read_dir("/proc/asound") else { return false };
        for card in cards.flatten() {
            if !card.file_name().to_string_lossy().starts_with("card") { continue; }
            let Ok(pcms) = std::fs::read_dir(card.path()) else { continue };
            for pcm in pcms.flatten() {
                if !pcm.file_name().to_string_lossy().ends_with('c') { continue; }
                let st = pcm.path().join("sub0").join("status");
                if std::fs::read_to_string(st).is_ok_and(|s| s.contains("state: RUNNING")) { return true; }
            }
        }
        false
    }
    pub fn scan_apps() -> Vec<DetectedWindowSignal> {
        if !is_alsa_capture_running() { return Vec::new(); }
        let Ok(procs) = std::fs::read_dir("/proc") else { return Vec::new() };
        for p in procs.flatten() {
            let Ok(comm) = std::fs::read_to_string(p.path().join("comm")) else { continue };
            let low = comm.trim().to_ascii_lowercase();
            if let Some(platform) = classify_active_mic_process(&low) {
                return vec![DetectedWindowSignal { platform, title: comm.trim().to_string(), process_name: low, mic_active: true }];
            }
        }
        Vec::new()
    }
}
