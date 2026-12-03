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

pub const fn rgb_to_colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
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
    let _ = window.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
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
        let active = windows::apply_win_backdrop(window, reduce_transparency, win11);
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
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_TEXT_COLOR: u32 = 36;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMWCP_ROUND: u32 = 2;
    const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;
    const DWMSBT_NONE: i32 = 1;

    #[repr(C)]
    struct Margins {
        cx_left_width: i32,
        cx_right_width: i32,
        cy_top_height: i32,
        cy_bottom_height: i32,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmExtendFrameIntoClientArea(hwnd: HWND, p_mar_inset: *const Margins) -> i32;
    }

    unsafe fn dwm_set_attr<T>(hwnd: HWND, attr: u32, val: &T) -> i32 {
        DwmSetWindowAttribute(
            hwnd,
            attr,
            (val as *const T).cast::<c_void>(),
            std::mem::size_of::<T>() as u32,
        )
    }

    pub fn apply_win_backdrop(window: &tauri::WebviewWindow, _disable: bool, win11: bool) -> bool {
        if win11 {
            if let Ok(hwnd) = window.hwnd() {
                let (dark_mode, corner, border_color, backdrop) = (1i32, DWMWCP_ROUND, DWMWA_COLOR_NONE, DWMSBT_NONE);
                let margins = Margins { cx_left_width: -1, cx_right_width: -1, cy_top_height: -1, cy_bottom_height: -1 };
                unsafe {
                    let _ = DwmExtendFrameIntoClientArea(hwnd.0, &margins);
                    let _ = dwm_set_attr(hwnd.0, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark_mode);
                    let _ = dwm_set_attr(hwnd.0, DWMWA_WINDOW_CORNER_PREFERENCE, &corner);
                    let _ = dwm_set_attr(hwnd.0, DWMWA_BORDER_COLOR, &border_color);
                    let _ = dwm_set_attr(hwnd.0, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop);
                }
            }
        }
        let _ = window_vibrancy::clear_acrylic(window);
        false
    }

    pub fn apply_win_main_chrome(window: &tauri::WebviewWindow, win11: bool) {
        if let Ok(hwnd) = window.hwnd() {
            let light_mode = 0i32;
            unsafe {
                let _ = dwm_set_attr(hwnd.0, DWMWA_USE_IMMERSIVE_DARK_MODE, &light_mode);
                if win11 {
                    let caption = super::rgb_to_colorref(255, 255, 255);
                    let text = super::rgb_to_colorref(17, 19, 23);
                    let border = super::rgb_to_colorref(232, 234, 231);
                    let _ = dwm_set_attr(hwnd.0, DWMWA_CAPTION_COLOR, &caption);
                    let _ = dwm_set_attr(hwnd.0, DWMWA_TEXT_COLOR, &text);
                    let _ = dwm_set_attr(hwnd.0, DWMWA_BORDER_COLOR, &border);
                }
            }
        }
    }
}

pub fn apply_main_window_chrome(window: &tauri::WebviewWindow) {
    #[cfg(target_os = "windows")]
    windows::apply_win_main_chrome(window, detect_win11());
    #[cfg(not(target_os = "windows"))]
    let _ = window;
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
    use super::{is_win11_build, rgb_to_colorref};

    #[test]
    fn distinguishes_win11_and_win10_builds_correctly() {
        assert!(!is_win11_build(10, 19045));
        assert!(!is_win11_build(10, 21999));
        assert!(is_win11_build(10, 22000));
        assert!(is_win11_build(10, 26100));
    }

    #[test]
    fn encodes_rgb_as_win32_bgr_colorref() {
        assert_eq!(rgb_to_colorref(255, 255, 255), 0x00FF_FFFF);
        assert_eq!(rgb_to_colorref(17, 19, 23), 0x0017_1311);
    }
}
