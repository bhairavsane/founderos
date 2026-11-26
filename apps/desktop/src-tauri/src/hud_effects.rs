use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Manager;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HudPlatformCapabilities {
    pub platform: String,
    pub vibrancy_active: bool,
    pub continuous_corners: bool,
    pub reduce_transparency: bool,
}

#[derive(Default)]
pub struct HudEffectsState(pub AtomicBool);

pub fn is_win11_build(major: u32, build: u32) -> bool {
    major > 10 || (major == 10 && build >= 22000)
}

#[cfg(target_os = "windows")]
fn detect_win11() -> bool {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct OsVersionInfoW {
        dwOSVersionInfoSize: u32,
        dwMajorVersion: u32,
        dwMinorVersion: u32,
        dwBuildNumber: u32,
        dwPlatformId: u32,
        szCSDVersion: [u16; 128],
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(lpVersionInformation: *mut OsVersionInfoW) -> i32;
    }

    let mut info = OsVersionInfoW {
        dwOSVersionInfoSize: std::mem::size_of::<OsVersionInfoW>() as u32,
        dwMajorVersion: 0,
        dwMinorVersion: 0,
        dwBuildNumber: 0,
        dwPlatformId: 0,
        szCSDVersion: [0; 128],
    };
    let status = unsafe { RtlGetVersion(&mut info) };
    status == 0 && is_win11_build(info.dwMajorVersion, info.dwBuildNumber)
}

pub fn apply_hud_backdrop(window: &tauri::WebviewWindow, reduce_transparency: bool) -> HudPlatformCapabilities {
    #[cfg(target_os = "macos")]
    {
        let active = crate::hud_macos::apply_hud_vibrancy(window, reduce_transparency).unwrap_or(false);
        HudPlatformCapabilities {
            platform: "macos".to_string(),
            vibrancy_active: active,
            continuous_corners: true,
            reduce_transparency,
        }
    }

    #[cfg(target_os = "windows")]
    {
        let win11 = detect_win11();
        let active = if win11 && !reduce_transparency {
            windows::apply_win11_backdrop(window, false)
        } else {
            let _ = windows::apply_win11_backdrop(window, true);
            false
        };
        HudPlatformCapabilities {
            platform: if win11 { "win11" } else { "win10" }.to_string(),
            vibrancy_active: active,
            continuous_corners: win11,
            reduce_transparency,
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = window;
        HudPlatformCapabilities {
            platform: "linux".to_string(),
            vibrancy_active: false,
            continuous_corners: false,
            reduce_transparency,
        }
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMWCP_ROUND: u32 = 2;
    const DWMSBT_NONE: u32 = 1;
    const DWMSBT_TRANSIENTWINDOW: u32 = 3;

    pub fn apply_win11_backdrop(window: &tauri::WebviewWindow, disable: bool) -> bool {
        let Ok(hwnd) = window.hwnd() else { return false };
        let raw_hwnd = hwnd.0;
        let corner: u32 = DWMWCP_ROUND;
        let backdrop: u32 = if disable { DWMSBT_NONE } else { DWMSBT_TRANSIENTWINDOW };
        unsafe {
            let _ = DwmSetWindowAttribute(
                raw_hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            let hr = DwmSetWindowAttribute(
                raw_hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&backdrop as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
            hr == 0 && !disable
        }
    }
}

#[tauri::command]
pub fn get_hud_platform_capabilities(
    app: tauri::AppHandle,
    state: tauri::State<'_, HudEffectsState>,
) -> HudPlatformCapabilities {
    let reduce = state.0.load(Ordering::Relaxed);
    if let Some(hud) = app.get_webview_window("hud") {
        apply_hud_backdrop(&hud, reduce)
    } else {
        HudPlatformCapabilities {
            platform: std::env::consts::OS.to_string(),
            vibrancy_active: false,
            continuous_corners: cfg!(target_os = "macos"),
            reduce_transparency: reduce,
        }
    }
}

#[tauri::command]
pub fn set_hud_reduce_transparency(
    app: tauri::AppHandle,
    state: tauri::State<'_, HudEffectsState>,
    enabled: bool,
) -> HudPlatformCapabilities {
    state.0.store(enabled, Ordering::Relaxed);
    if let Some(hud) = app.get_webview_window("hud") {
        apply_hud_backdrop(&hud, enabled)
    } else {
        HudPlatformCapabilities {
            platform: std::env::consts::OS.to_string(),
            vibrancy_active: false,
            continuous_corners: cfg!(target_os = "macos"),
            reduce_transparency: enabled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_win11_build;

    #[test]
    fn distinguishes_win11_and_win10_builds_correctly() {
        assert!(!is_win11_build(10, 19045));
        assert!(!is_win11_build(10, 21999));
        assert!(is_win11_build(10, 22000));
        assert!(is_win11_build(10, 26100));
    }
}
