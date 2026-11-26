#[cfg(target_os = "windows")]
use std::ffi::c_void;
#[cfg(target_os = "windows")]
use std::ptr::null_mut;

#[cfg(target_os = "windows")]
#[repr(C)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct FilterSpec {
    name: *const u16,
    spec: *const u16,
}

#[cfg(target_os = "windows")]
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const Guid,
        outer: *mut c_void,
        ctx: u32,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32;
    fn CoTaskMemFree(pv: *mut c_void);
}

#[cfg(target_os = "windows")]
const CLSID_FILE_OPEN_DIALOG: Guid = Guid {
    d1: 0xdc1c5a9c,
    d2: 0xe88a,
    d3: 0x4dde,
    d4: [0xa5, 0xa1, 0x60, 0xf8, 0x2a, 0x20, 0xae, 0xf7],
};

#[cfg(target_os = "windows")]
const IID_IFILE_OPEN_DIALOG: Guid = Guid {
    d1: 0xd57c7288,
    d2: 0xd4ad,
    d3: 0x4768,
    d4: [0xbe, 0x02, 0x9d, 0x96, 0x95, 0x32, 0xd9, 0x60],
};

#[cfg(target_os = "windows")]
unsafe fn vtable_fn(obj: *mut c_void, slot: usize) -> usize {
    let vtbl = *(obj as *const *const usize);
    *vtbl.add(slot)
}

#[cfg(target_os = "windows")]
unsafe fn com_release(obj: *mut c_void) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(vtable_fn(obj, 2));
        f(obj);
    }
}

#[cfg(target_os = "windows")]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn run_com_file_dialog(
    hwnd: *mut c_void,
    pick_folders: bool,
    title: &str,
) -> Result<Option<String>, String> {
    unsafe {
        let hr_init = CoInitializeEx(null_mut(), 0x2 | 0x4);
        let should_uninit = hr_init == 0 || hr_init == 1;
        // RPC_E_CHANGED_MODE (0x80010106) means COM is already initialized on this thread.
        if !should_uninit && hr_init != -2147417850i32 {
            return Err(format!("CoInitializeEx failed: 0x{hr_init:08X}"));
        }

        let res = run_dialog_inner(hwnd, pick_folders, title);
        if should_uninit {
            CoUninitialize();
        }
        res
    }
}

#[cfg(target_os = "windows")]
unsafe fn run_dialog_inner(
    hwnd: *mut c_void,
    pick_folders: bool,
    title: &str,
) -> Result<Option<String>, String> {
    let mut dialog: *mut c_void = null_mut();
    let hr = CoCreateInstance(
        &CLSID_FILE_OPEN_DIALOG,
        null_mut(),
        1,
        &IID_IFILE_OPEN_DIALOG,
        &mut dialog,
    );
    if hr < 0 || dialog.is_null() {
        return Err(format!("CoCreateInstance(FileOpenDialog) failed: 0x{hr:08X}"));
    }

    let get_opts: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
        std::mem::transmute(vtable_fn(dialog, 10));
    let set_opts: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
        std::mem::transmute(vtable_fn(dialog, 9));
    let mut opts: u32 = 0;
    let _ = get_opts(dialog, &mut opts);
    let extra = if pick_folders {
        0x20 | 0x40 | 0x800
    } else {
        0x40 | 0x800 | 0x1000
    };
    let _ = set_opts(dialog, opts | extra);

    if !pick_folders {
        let set_types: unsafe extern "system" fn(*mut c_void, u32, *const FilterSpec) -> i32 =
            std::mem::transmute(vtable_fn(dialog, 4));
        let lbl = to_wide("GGUF Model Weights (*.gguf)");
        let pat = to_wide("*.gguf");
        let spec = FilterSpec {
            name: lbl.as_ptr(),
            spec: pat.as_ptr(),
        };
        let _ = set_types(dialog, 1, &spec);
    }

    let title_w = to_wide(title);
    let set_title: unsafe extern "system" fn(*mut c_void, *const u16) -> i32 =
        std::mem::transmute(vtable_fn(dialog, 17));
    let _ = set_title(dialog, title_w.as_ptr());

    let show: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 =
        std::mem::transmute(vtable_fn(dialog, 3));
    let show_hr = show(dialog, hwnd);
    if show_hr == -2147023673i32 {
        com_release(dialog);
        return Ok(None);
    }
    if show_hr < 0 {
        com_release(dialog);
        return Err(format!("Dialog Show failed: 0x{show_hr:08X}"));
    }

    let get_result: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
        std::mem::transmute(vtable_fn(dialog, 20));
    let mut item: *mut c_void = null_mut();
    let res_hr = get_result(dialog, &mut item);
    com_release(dialog);
    if res_hr < 0 || item.is_null() {
        return Ok(None);
    }

    let get_name: unsafe extern "system" fn(*mut c_void, i32, *mut *mut u16) -> i32 =
        std::mem::transmute(vtable_fn(item, 5));
    let mut psz: *mut u16 = null_mut();
    let dn_hr = get_name(item, -2147123200i32, &mut psz);
    com_release(item);
    if dn_hr < 0 || psz.is_null() {
        return Ok(None);
    }

    let mut len = 0usize;
    while *psz.add(len) != 0 {
        len += 1;
    }
    let path = String::from_utf16_lossy(std::slice::from_raw_parts(psz, len));
    CoTaskMemFree(psz as *mut c_void);
    Ok(if path.is_empty() { None } else { Some(path) })
}

pub fn pick_folder_blocking(hwnd_raw: Option<isize>) -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let hwnd = hwnd_raw.map(|h| h as *mut c_void).unwrap_or(null_mut());
        run_com_file_dialog(hwnd, true, "Select Folder to Index")
    }
    #[cfg(target_os = "macos")]
    {
        let _ = hwnd_raw;
        let out = std::process::Command::new("osascript")
            .args(["-e", "POSIX path of (choose folder with prompt \"Select Folder\")"])
            .output()
            .map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Ok(if s.is_empty() { None } else { Some(s) });
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = hwnd_raw;
        Ok(None)
    }
}

pub fn pick_model_file_blocking(hwnd_raw: Option<isize>) -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let hwnd = hwnd_raw.map(|h| h as *mut c_void).unwrap_or(null_mut());
        run_com_file_dialog(hwnd, false, "Select Offline GGUF Model File")
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = hwnd_raw;
        Ok(None)
    }
}
