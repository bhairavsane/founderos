use nodra_domain::MeetingPlatform;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedWindowSignal {
    pub platform: MeetingPlatform,
    pub title: String,
    pub process_name: String,
    pub mic_active: bool,
}

const BROWSER_PROCS: &[&str] = &[
    "chrome", "msedge", "brave", "firefox", "arc", "safari",
    "opera", "vivaldi", "chromium", "chrome_proxy", "msedge_proxy",
];

pub fn is_browser_process(proc_low: &str) -> bool {
    BROWSER_PROCS.iter().any(|b| proc_low.contains(b))
}

/// Validates active Google Meet tab, calendar-named Meet, or Meet PWA window titles.
pub fn is_google_meet_call_title(title: &str) -> bool {
    let trimmed = title.trim();
    let low = trimmed.to_ascii_lowercase();
    if low.contains("meet help") || low.contains("google meet support") {
        return false;
    }
    if trimmed == "Meet" || trimmed == "Google Meet" {
        return true;
    }
    trimmed.starts_with("Meet - ")
        || trimmed.contains("Meet - ")
        || trimmed.contains("Meet \u{2013} ")
        || low.contains("google meet - ")
        || low.starts_with("google meet")
        || low.contains("meet.google.com")
}

pub fn classify_meeting_window(process_name: &str, class_name: &str, title: &str) -> Option<MeetingPlatform> {
    let proc_low = process_name.to_ascii_lowercase();
    let title_low = title.to_ascii_lowercase();

    if proc_low.contains("zoom") {
        let in_call = class_name == "ZPContentViewWndClass"
            || (title_low.contains("zoom meeting") && !title_low.contains("zoom workplace"));
        if in_call { return Some(MeetingPlatform::Zoom); }
    }
    if proc_low.contains("teams") || proc_low.contains("ms-teams") || proc_low.contains("msteams") {
        let idle = title_low == "microsoft teams" || title_low.starts_with("chat |") || title_low.starts_with("calendar |");
        if !title.trim().is_empty() && !idle && (title_low.contains("meeting") || title_low.contains("call") || title.contains('|')) {
            return Some(MeetingPlatform::MsTeams);
        }
    }
    if is_browser_process(&proc_low) && is_google_meet_call_title(title) {
        return Some(MeetingPlatform::GoogleMeet);
    }
    if (proc_low.contains("slack") && title_low.contains("huddle"))
        || (proc_low.contains("webex") && title_low.contains("meeting"))
    {
        return Some(MeetingPlatform::Other);
    }
    None
}

pub fn classify_active_mic_process(proc_low: &str) -> Option<MeetingPlatform> {
    if proc_low.contains("zoom") { Some(MeetingPlatform::Zoom) }
    else if proc_low.contains("teams") || proc_low.contains("ms-teams") || proc_low.contains("msteams") { Some(MeetingPlatform::MsTeams) }
    else if proc_low.contains("slack") || proc_low.contains("webex") { Some(MeetingPlatform::Other) }
    else if is_browser_process(proc_low) { Some(MeetingPlatform::GoogleMeet) }
    else { None }
}

pub fn correlate_active_mic_signals(visible_procs: &HashSet<String>, mic_procs: &HashSet<String>, out: &mut Vec<DetectedWindowSignal>) {
    for proc_low in mic_procs {
        if out.iter().any(|s| s.process_name.eq_ignore_ascii_case(proc_low)) { continue; }
        let Some(platform) = classify_active_mic_process(proc_low) else { continue };
        if !visible_procs.is_empty() && !visible_procs.iter().any(|v| v == proc_low || v.contains(proc_low)) {
            continue;
        }
        let label = match platform {
            MeetingPlatform::GoogleMeet => format!("Google Meet ({proc_low})"),
            MeetingPlatform::Zoom => "Zoom Meeting".to_string(),
            MeetingPlatform::MsTeams => "Microsoft Teams Call".to_string(),
            MeetingPlatform::Other => format!("Active Call ({proc_low})"),
        };
        out.push(DetectedWindowSignal { platform, title: label, process_name: proc_low.clone(), mic_active: true });
    }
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
        use tauri::Manager;
        let win = window.clone();
        let app = window.app_handle().clone();
        if let Err(e) = app.run_on_main_thread(move || {
            use tauri_nspanel::objc2::{msg_send, runtime::AnyObject};
            match win.ns_window() {
                Ok(ns_win_ptr) => unsafe {
                    let ns_win: *mut AnyObject = ns_win_ptr.cast();
                    let sharing: usize = if stealth { 0 } else { 1 };
                    let _: () = msg_send![ns_win, setSharingType: sharing];
                },
                Err(e) => crate::app_logger::log_event(
                    "WARN",
                    "meetings",
                    &format!("Failed to access ns_window for stealth: {e}"),
                ),
            }
        }) {
            crate::app_logger::log_event(
                "WARN",
                "meetings",
                &format!("Failed to dispatch stealth to main thread: {e}"),
            );
            return false;
        }
        true
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    { let _ = (window, stealth); false }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_zoom_meet_teams_and_active_mic_fallback() {
        assert_eq!(classify_meeting_window("chrome", "", "Meet - kyx-pqrn-vwt"), Some(MeetingPlatform::GoogleMeet));
        assert_eq!(classify_meeting_window("brave", "", "Meet - Weekly Sync - Brave"), Some(MeetingPlatform::GoogleMeet));
        assert_eq!(classify_meeting_window("chrome", "", "YouTube - Music Mix"), None);
        assert_eq!(classify_meeting_window("Zoom", "ZPContentViewWndClass", "Zoom Meeting"), Some(MeetingPlatform::Zoom));
        assert_eq!(classify_meeting_window("Zoom", "ZPToolBar", "Zoom Workplace"), None);
        assert_eq!(classify_meeting_window("ms-teams", "", "Weekly Sync | Microsoft Teams"), Some(MeetingPlatform::MsTeams));
        assert_eq!(classify_meeting_window("ms-teams", "", "Chat | Microsoft Teams"), None);

        let vis = HashSet::from(["chrome".to_string()]);
        let mic = HashSet::from(["chrome".to_string(), "valorant-win64-shipping".to_string()]);
        let mut out = Vec::new();
        correlate_active_mic_signals(&vis, &mic, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].platform, MeetingPlatform::GoogleMeet);
        assert!(out[0].mic_active);
    }
}
