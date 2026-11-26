#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(
        attrs: *const core::ffi::c_void,
        initial_owner: i32,
        name: *const u16,
    ) -> *mut core::ffi::c_void;
    fn GetLastError() -> u32;
}

#[cfg(target_os = "windows")]
#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(class_name: *const u16, window_name: *const u16) -> *mut core::ffi::c_void;
    fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd_show: i32) -> i32;
    fn SetForegroundWindow(hwnd: *mut core::ffi::c_void) -> i32;
}

/// Holds the Windows named mutex for the process lifetime.
pub struct InstanceLock {
    #[cfg(target_os = "windows")]
    _handle: *mut core::ffi::c_void,
}

#[cfg(target_os = "windows")]
unsafe impl Send for InstanceLock {}
#[cfg(target_os = "windows")]
unsafe impl Sync for InstanceLock {}

/// Returns `Some(lock)` if this is the primary instance, or `None` after focusing the existing window.
pub fn acquire_or_focus_existing() -> Option<InstanceLock> {
    #[cfg(target_os = "windows")]
    unsafe {
        let name: Vec<u16> = "Local\\FounderOS_Desktop_SingleInstance\0"
            .encode_utf16()
            .collect();
        let handle = CreateMutexW(core::ptr::null(), 1, name.as_ptr());
        // ERROR_ALREADY_EXISTS == 183
        if GetLastError() == 183 {
            let title: Vec<u16> = "FounderOS\0".encode_utf16().collect();
            let hwnd = FindWindowW(core::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, 9);
                SetForegroundWindow(hwnd);
            }
            return None;
        }
        Some(InstanceLock { _handle: handle })
    }
    #[cfg(not(target_os = "windows"))]
    {
        Some(InstanceLock {})
    }
}
