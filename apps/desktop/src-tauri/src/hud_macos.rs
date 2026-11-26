use tauri::{Manager, PhysicalPosition, PhysicalSize, Position};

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
    Ok(())
}

pub fn position_on_cursor_monitor(window: &tauri::WebviewWindow) {
    let target_monitor = window
        .cursor_position()
        .ok()
        .and_then(|pos| window.monitor_from_point(pos.x, pos.y).ok().flatten())
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = target_monitor else {
        return;
    };
    let mon_pos = monitor.position();
    let mon_size = monitor.size();
    let win_size = window.outer_size().unwrap_or(PhysicalSize::new(720, 480));
    let x = mon_pos.x + ((mon_size.width as i32 - win_size.width as i32) / 2);
    let y = mon_pos.y + ((mon_size.height as i32 - win_size.height as i32) / 3);
    let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
}

pub fn toggle_hud(app: &tauri::AppHandle) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        return macos::toggle_panel(app);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let Some(w) = app.get_webview_window("hud") else {
            return Err("HUD window not found".to_string());
        };
        if w.is_visible().unwrap_or(false) {
            w.hide().map_err(|e| e.to_string())?;
            Ok(false)
        } else {
            position_on_cursor_monitor(&w);
            w.show().map_err(|e| e.to_string())?;
            w.set_focus().map_err(|e| e.to_string())?;
            Ok(true)
        }
    }
}

pub fn hide_hud(app: &tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        return macos::hide_panel(app);
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(w) = app.get_webview_window("hud") {
            w.hide().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::position_on_cursor_monitor;
    use objc2_app_kit::{
        NSApplicationActivationOptions, NSRunningApplication, NSWindowStyleMask, NSWorkspace,
    };
    use std::sync::Mutex;
    use tauri::Manager;
    use tauri_nspanel::objc2::rc::Retained;
    use tauri_nspanel::objc2_foundation::MainThreadMarker;
    use tauri_nspanel::{
        tauri_panel, CollectionBehavior, ManagerExt, PanelLevel, WebviewWindowExt,
    };

    tauri_panel! {
        panel!(HudPanel {
            config: {
                can_become_key_window: true,
                can_become_main_window: false,
                is_floating_panel: true
            }
        })
    }

    #[derive(Default)]
    pub struct PreviousAppState(Mutex<Option<Retained<NSRunningApplication>>>);

    pub fn configure_panel(app: &tauri::App, hud: &tauri::WebviewWindow) -> tauri::Result<()> {
        app.manage(PreviousAppState::default());
        let panel = hud.to_panel::<HudPanel>()?;
        panel.set_level(PanelLevel::Status.value());
        panel.set_floating_panel(true);
        panel.set_hides_on_deactivate(false);
        panel.set_released_when_closed(false);
        let _ = panel.add_style_mask(NSWindowStyleMask::NonactivatingPanel);
        panel.set_collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary()
                .into(),
        );
        Ok(())
    }

    pub fn toggle_panel(app: &tauri::AppHandle) -> Result<bool, String> {
        run_on_main(app, |h| {
            let panel = h.get_webview_panel("hud").map_err(|_| "HUD panel not initialized".to_string())?;
            if panel.is_visible() {
                hide_panel_on_main(h, &panel);
                Ok(false)
            } else {
                if let Some(w) = h.get_webview_window("hud") {
                    position_on_cursor_monitor(&w);
                }
                capture_previous_app(h);
                panel.show_and_make_key();
                Ok(true)
            }
        })
    }

    pub fn hide_panel(app: &tauri::AppHandle) -> Result<(), String> {
        run_on_main(app, |h| {
            if let Ok(panel) = h.get_webview_panel("hud") {
                hide_panel_on_main(h, &panel);
            }
            Ok(())
        })
    }

    fn hide_panel_on_main(app: &tauri::AppHandle, panel: &tauri_nspanel::PanelHandle<tauri::Wry>) {
        panel.hide();
        let Some(prev_state) = app.try_state::<PreviousAppState>() else {
            return;
        };
        if let Ok(mut guard) = prev_state.0.lock() {
            if let Some(prev) = guard.take() {
                if !prev.isTerminated() {
                    let _ = prev.activateWithOptions(NSApplicationActivationOptions::empty());
                }
            }
        }
    }

    fn capture_previous_app(app: &tauri::AppHandle) {
        let workspace = NSWorkspace::sharedWorkspace();
        let current = NSRunningApplication::currentApplication();
        let front = workspace.frontmostApplication().filter(|f| f != &current);
        if let Some(prev_state) = app.try_state::<PreviousAppState>() {
            if let Ok(mut guard) = prev_state.0.lock() {
                *guard = front;
            }
        }
    }

    fn run_on_main<T, F>(app: &tauri::AppHandle, op: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce(&tauri::AppHandle) -> Result<T, String> + Send + 'static,
    {
        if MainThreadMarker::new().is_some() {
            return op(app);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = app.clone();
        app.run_on_main_thread(move || {
            let _ = tx.send(op(&handle));
        })
        .map_err(|e| e.to_string())?;
        rx.recv().map_err(|_| "Main thread channel dropped".to_string())?
    }
}
