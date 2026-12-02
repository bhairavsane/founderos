use crate::app_logger;
use crate::shortcut_manager::ShortcutManagerState;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent};

const TRAY_OPEN_HUD: &str = "open_hud";
const TRAY_SHOW_MAIN: &str = "show_main";
const TRAY_QUIT: &str = "quit_app";

pub fn init_tray_and_lifecycle(app: &tauri::App, show_main_on_startup: bool) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text(TRAY_OPEN_HUD, "Open HUD")
        .text(TRAY_SHOW_MAIN, "Show FounderOS")
        .separator()
        .text(TRAY_QUIT, "Quit FounderOS")
        .build()?;

    let mut builder = TrayIconBuilder::with_id("founderos-tray")
        .menu(&menu)
        .tooltip("FounderOS")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            TRAY_OPEN_HUD => {
                let _ = crate::hud_macos::toggle_hud(app);
            }
            TRAY_SHOW_MAIN => show_main_window(app),
            TRAY_QUIT => quit_application(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = crate::hud_macos::toggle_hud(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    wire_main_window(app, show_main_on_startup);
    Ok(())
}

fn wire_main_window(app: &tauri::App, show_main_on_startup: bool) {
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    if show_main_on_startup {
        let _ = w.show();
        let _ = w.set_focus();
    } else {
        let _ = w.hide();
    }
    let main_win = w.clone();
    w.on_window_event(move |event| match event {
        tauri::WindowEvent::CloseRequested { api, .. } => {
            let app_handle = main_win.app_handle();
            if is_resident_mode(app_handle) {
                api.prevent_close();
                let _ = main_win.hide();
                shrink_storage_memory(app_handle);
                app_logger::log_event("INFO", "tray", "Main window hidden to resident tray mode");
            } else {
                quit_application(app_handle);
            }
        }
        tauri::WindowEvent::Resized(_) => {
            let app_handle = main_win.app_handle();
            if is_resident_mode(app_handle) && main_win.is_minimized().unwrap_or(false) {
                let _ = main_win.hide();
                shrink_storage_memory(app_handle);
                app_logger::log_event("INFO", "tray", "Minimized main window hidden to system tray");
            }
        }
        _ => {}
    });
}

fn shrink_storage_memory(app: &tauri::AppHandle) {
    if let Some(st) = app.try_state::<founderos_storage::SqliteStorage>() {
        st.shrink_memory();
    }
}

pub fn ensure_autostart_registered() {
    #[cfg(all(target_os = "windows", not(debug_assertions)))]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        if let Ok(exe) = std::env::current_exe() {
            let cmd_val = format!("\"{}\" --minimized", exe.to_string_lossy());
            let _ = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "FounderOS",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &cmd_val,
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
    }
}

pub fn handle_run_event(app: &tauri::AppHandle, event: &RunEvent) {
    if let RunEvent::ExitRequested { code: None, api, .. } = event {
        if is_resident_mode(app) {
            api.prevent_exit();
        } else {
            cleanup_before_quit(app);
        }
    }
}

pub fn show_main_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn quit_application(app: &tauri::AppHandle) {
    cleanup_before_quit(app);
    app.exit(0);
}

fn is_resident_mode(app: &tauri::AppHandle) -> bool {
    app.try_state::<ShortcutManagerState>()
        .is_none_or(|s| s.resident_mode.load(Ordering::Relaxed))
}

fn cleanup_before_quit(app: &tauri::AppHandle) {
    app_logger::log_event("INFO", "app", "Exiting FounderOS cleanly");
    if let Some(engine) = app.try_state::<Arc<Mutex<Option<founderos_runtime::InferenceEngineManager>>>>() {
        if let Ok(mut guard) = engine.inner().lock() {
            if let Some(mut mgr) = guard.take() {
                mgr.stop();
            }
        }
    }
    tauri_plugin_single_instance::destroy(app);
}
