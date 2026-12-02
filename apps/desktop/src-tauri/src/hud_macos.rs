use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, Position};

pub fn setup_hud_window(app: &tauri::App) -> tauri::Result<()> {
    let Some(hud) = app.get_webview_window("hud") else {
        return Ok(());
    };
    let blur_app = app.handle().clone();
    hud.on_window_event(move |event| match event {
        tauri::WindowEvent::Focused(false) => {
            let _ = hide_hud(&blur_app);
        }
        tauri::WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = hide_hud(&blur_app);
        }
        _ => {}
    });
    #[cfg(target_os = "macos")]
    macos::configure_panel(app, &hud)?;
    let _ = crate::hud_effects::apply_hud_backdrop(&hud, false);
    Ok(())
}

pub fn position_on_cursor_monitor(window: &tauri::WebviewWindow) {
    let target_monitor = window
        .cursor_position()
        .ok()
        .and_then(|pos| window.monitor_from_point(pos.x, pos.y).ok().flatten())
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = target_monitor else { return };
    let mon_pos = monitor.position();
    let mon_size = monitor.size();
    let win_size = window.outer_size().unwrap_or(PhysicalSize::new(820, 540));
    let x = mon_pos.x + ((mon_size.width as i32 - win_size.width as i32) / 2);
    let y = mon_pos.y + ((mon_size.height as i32 - win_size.height as i32) / 3);
    let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
}

pub fn toggle_hud(app: &tauri::AppHandle) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    let shown = macos::toggle_panel(app)?;
    #[cfg(not(target_os = "macos"))]
    let shown = {
        let Some(w) = app.get_webview_window("hud") else {
            return Err("HUD window not found".to_string());
        };
        if w.is_visible().unwrap_or(false) {
            w.hide().map_err(|e| e.to_string())?;
            false
        } else {
            position_on_cursor_monitor(&w);
            w.show().map_err(|e| e.to_string())?;
            w.set_focus().map_err(|e| e.to_string())?;
            true
        }
    };
    let _ = app.emit("hud-visibility-changed", shown);
    Ok(shown)
}

pub fn hide_hud(app: &tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    macos::hide_panel(app)?;
    #[cfg(not(target_os = "macos"))]
    if let Some(w) = app.get_webview_window("hud") {
        w.hide().map_err(|e| e.to_string())?;
    }
    let _ = app.emit("hud-visibility-changed", false);
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn apply_hud_vibrancy(hud: &tauri::WebviewWindow, reduce_transparency: bool) -> Result<bool, String> {
    macos::apply_vibrancy_and_corners(hud, reduce_transparency)
}

#[cfg(target_os = "macos")]
mod macos {
    use super::position_on_cursor_monitor;
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWindowStyleMask, NSWorkspace};
    use std::sync::Mutex;
    use tauri::Manager;
    use tauri_nspanel::objc2::{msg_send, rc::Retained, runtime::AnyObject};
    use tauri_nspanel::objc2_foundation::{MainThreadMarker, NSString};
    use tauri_nspanel::{CollectionBehavior, ManagerExt, PanelLevel, WebviewWindowExt};
    use window_vibrancy::{apply_vibrancy, clear_vibrancy, NSVisualEffectMaterial, NSVisualEffectState};

    mod panel_def {
        use tauri_nspanel::tauri_panel;
        tauri_panel! {
            panel!(HudPanel {
                config: { can_become_key_window: true, can_become_main_window: false, is_floating_panel: true }
            })
        }
    }
    use panel_def::HudPanel;

    #[derive(Default)]
    pub struct PreviousAppState(Mutex<Option<Retained<NSRunningApplication>>>);

    pub fn configure_panel(app: &tauri::App, hud: &tauri::WebviewWindow) -> tauri::Result<()> {
        app.manage(PreviousAppState::default());
        let panel = hud.to_panel::<HudPanel>()?;
        panel.set_level(PanelLevel::Status.value());
        panel.set_floating_panel(true);
        panel.set_hides_on_deactivate(false);
        panel.set_released_when_closed(false);
        panel.set_has_shadow(true);
        let _ = panel.add_style_mask(NSWindowStyleMask::NonactivatingPanel);
        panel.set_collection_behavior(CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary().into());
        Ok(())
    }

    pub fn apply_vibrancy_and_corners(hud: &tauri::WebviewWindow, reduce: bool) -> Result<bool, String> {
        let active = if reduce {
            let _ = clear_vibrancy(hud);
            false
        } else {
            apply_vibrancy(hud, NSVisualEffectMaterial::HudWindow, Some(NSVisualEffectState::Active), Some(20.0)).is_ok()
        };
        if let Ok(ns_win_ptr) = hud.ns_window() {
            unsafe {
                let ns_win: *mut AnyObject = ns_win_ptr.cast();
                let _: () = msg_send![ns_win, setHasShadow: true];
                let view: *mut AnyObject = msg_send![ns_win, contentView];
                if !view.is_null() {
                    let _: () = msg_send![view, setWantsLayer: true];
                    let layer: *mut AnyObject = msg_send![view, layer];
                    if !layer.is_null() {
                        let curve = NSString::from_str("continuous"); // kCACornerCurveContinuous
                        let _: () = msg_send![layer, setCornerRadius: 20.0f64];
                        let _: () = msg_send![layer, setCornerCurve: &*curve];
                        let _: () = msg_send![layer, setMasksToBounds: true];
                    }
                }
            }
        }
        Ok(active)
    }

    pub fn toggle_panel(app: &tauri::AppHandle) -> Result<bool, String> {
        run_on_main(app, |h| {
            let panel = h.get_webview_panel("hud").map_err(|_| "HUD panel not initialized".to_string())?;
            if panel.is_visible() { hide_panel_on_main(h, &panel); Ok(false) } else {
                if let Some(w) = h.get_webview_window("hud") { position_on_cursor_monitor(&w); }
                capture_previous_app(h);
                panel.show_and_make_key();
                Ok(true)
            }
        })
    }

    pub fn hide_panel(app: &tauri::AppHandle) -> Result<(), String> {
        run_on_main(app, |h| { if let Ok(panel) = h.get_webview_panel("hud") { hide_panel_on_main(h, &panel); } Ok(()) })
    }

    fn hide_panel_on_main(app: &tauri::AppHandle, panel: &tauri_nspanel::PanelHandle<tauri::Wry>) {
        panel.hide();
        if let Some(prev_state) = app.try_state::<PreviousAppState>() {
            if let Ok(mut guard) = prev_state.0.lock() {
                if let Some(prev) = guard.take().filter(|p| !p.isTerminated()) {
                    let _ = prev.activateWithOptions(NSApplicationActivationOptions::empty());
                }
            }
        }
    }

    fn capture_previous_app(app: &tauri::AppHandle) {
        let current = NSRunningApplication::currentApplication();
        let front = NSWorkspace::sharedWorkspace().frontmostApplication().filter(|f| f != &current);
        if let Some(prev_state) = app.try_state::<PreviousAppState>() {
            if let Ok(mut guard) = prev_state.0.lock() { *guard = front; }
        }
    }

    fn run_on_main<T, F>(app: &tauri::AppHandle, op: F) -> Result<T, String>
    where T: Send + 'static, F: FnOnce(&tauri::AppHandle) -> Result<T, String> + Send + 'static {
        if MainThreadMarker::new().is_some() { return op(app); }
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = app.clone();
        app.run_on_main_thread(move || { let _ = tx.send(op(&handle)); }).map_err(|e| e.to_string())?;
        rx.recv().map_err(|_| "Main thread channel dropped".to_string())?
    }
}
