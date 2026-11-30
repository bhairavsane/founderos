use founderos_domain::MeetingPlatform;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedWindowSignal {
    pub platform: MeetingPlatform,
    pub title: String,
    pub process_name: String,
    pub mic_active: bool,
}

const BROWSER_PROCS: &[&str] = &[
    "chrome", "msedge", "brave", "firefox", "arc", "safari", "opera", "vivaldi", "chromium",
];

/// Validates `Meet - abc-defg-hij` style Google Meet active call titles without regex deps.
pub fn is_google_meet_call_title(title: &str) -> bool {
    let Some(idx) = title.find("Meet - ") else {
        return false;
    };
    let rest = &title[idx + 7..];
    let code: String = rest.chars().take_while(|c| c.is_ascii_lowercase() || *c == '-').collect();
    let parts: Vec<&str> = code.split('-').collect();
    parts.len() == 3 && parts[0].len() == 3 && parts[1].len() == 4 && parts[2].len() == 3
}

pub fn classify_meeting_window(process_name: &str, class_name: &str, title: &str) -> Option<MeetingPlatform> {
    let proc_low = process_name.to_ascii_lowercase();
    let title_low = title.to_ascii_lowercase();

    if proc_low.contains("zoom") {
        let in_call = class_name == "ZPContentViewWndClass"
            || (title_low.contains("zoom meeting") && !title_low.contains("zoom workplace"));
        if in_call {
            return Some(MeetingPlatform::Zoom);
        }
    }
    if proc_low.contains("teams") || proc_low.contains("ms-teams") {
        let idle = title_low == "microsoft teams" || title_low.starts_with("chat |") || title_low.starts_with("calendar |");
        if !title.trim().is_empty() && !idle && (title_low.contains("meeting") || title_low.contains("call") || title.contains('|')) {
            return Some(MeetingPlatform::MsTeams);
        }
    }
    if BROWSER_PROCS.iter().any(|b| proc_low.contains(b)) && is_google_meet_call_title(title) {
        return Some(MeetingPlatform::GoogleMeet);
    }
    if (proc_low.contains("slack") && title_low.contains("huddle"))
        || (proc_low.contains("webex") && title_low.contains("meeting"))
    {
        return Some(MeetingPlatform::Other);
    }
    None
}

pub fn probe_active_meeting_windows() -> Vec<DetectedWindowSignal> {
    #[cfg(target_os = "windows")]
    { windows::scan_windows() }
    #[cfg(target_os = "macos")]
    { macos::scan_apps() }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    { Vec::new() }
}

pub fn apply_screen_share_stealth(window: &tauri::WebviewWindow, stealth: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity;
        const WDA_NONE: u32 = 0x00000000;
        const WDA_EXCLUDEFROMCAPTURE: u32 = 0x00000011;
        if let Ok(hwnd) = window.hwnd() {
            let aff = if stealth { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
            return unsafe { SetWindowDisplayAffinity(hwnd.0, aff) != 0 };
        }
        false
    }
    #[cfg(target_os = "macos")]
    {
        use tauri_nspanel::objc2::{msg_send, runtime::AnyObject};
        if let Ok(ns_win_ptr) = window.ns_window() {
            unsafe {
                let ns_win: *mut AnyObject = ns_win_ptr.cast();
                let sharing: usize = if stealth { 0 } else { 1 };
                let _: () = msg_send![ns_win, setSharingType: sharing];
            }
            return true;
        }
        false
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    { let _ = (window, stealth); false }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut title_buf = [0u16; 256];
        let t_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        if t_len <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&title_buf[..t_len as usize]);
        let mut cls_buf = [0u16; 128];
        let c_len = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        let class_name = if c_len > 0 { String::from_utf16_lossy(&cls_buf[..c_len as usize]) } else { String::new() };
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let proc_name = query_proc_name(pid).unwrap_or_default();
        if let Some(platform) = classify_meeting_window(&proc_name, &class_name, &title) {
            let list = &mut *(lparam as *mut Vec<DetectedWindowSignal>);
            list.push(DetectedWindowSignal { platform, title, process_name: proc_name, mic_active: true });
        }
        1
    }

    unsafe fn query_proc_name(pid: u32) -> Option<String> {
        if pid == 0 { return None; }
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

    pub fn scan_windows() -> Vec<DetectedWindowSignal> {
        let mut out: Vec<DetectedWindowSignal> = Vec::new();
        unsafe { let _ = EnumWindows(Some(enum_cb), (&mut out as *mut Vec<DetectedWindowSignal>) as LPARAM); }
        out
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use objc2_app_kit::NSWorkspace;

    pub fn scan_apps() -> Vec<DetectedWindowSignal> {
        let mut out = Vec::new();
        let apps = NSWorkspace::sharedWorkspace().runningApplications();
        for app in apps.iter() {
            let Some(name) = app.localizedName().map(|n| n.to_string()) else { continue };
            let low = name.to_ascii_lowercase();
            if low.contains("zoom.us") || low.contains("microsoft teams") {
                if let Some(platform) = classify_meeting_window(&low, "", &name) {
                    out.push(DetectedWindowSignal { platform, title: name, process_name: low, mic_active: true });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_zoom_meet_teams_and_ignores_youtube_or_idle_lobby() {
        assert_eq!(classify_meeting_window("chrome", "", "Meet - kyx-pqrn-vwt"), Some(MeetingPlatform::GoogleMeet));
        assert_eq!(classify_meeting_window("chrome", "", "YouTube - Music Mix"), None);
        assert_eq!(classify_meeting_window("Zoom", "ZPContentViewWndClass", "Zoom Meeting"), Some(MeetingPlatform::Zoom));
        assert_eq!(classify_meeting_window("Zoom", "ZPToolBar", "Zoom Workplace"), None);
        assert_eq!(classify_meeting_window("ms-teams", "", "Weekly Sync | Microsoft Teams"), Some(MeetingPlatform::MsTeams));
        assert_eq!(classify_meeting_window("ms-teams", "", "Chat | Microsoft Teams"), None);
    }
}
