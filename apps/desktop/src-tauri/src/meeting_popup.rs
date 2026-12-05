use crate::meeting_native::apply_screen_share_stealth;
use crate::meeting_session::{DetectorPhase, DetectorSnapshot};
use tauri::{Manager, PhysicalPosition, PhysicalSize, Position};

pub fn setup_meeting_popup(app: &tauri::App) {
    let Some(win) = app.get_webview_window("meeting-popup") else {
        return;
    };
    let w = win.clone();
    win.on_window_event(move |ev| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = ev {
            api.prevent_close();
            let _ = w.hide();
        }
    });
}

fn position_top_right(win: &tauri::WebviewWindow) {
    let monitor = win
        .cursor_position()
        .ok()
        .and_then(|pos| win.monitor_from_point(pos.x, pos.y).ok().flatten())
        .or_else(|| win.primary_monitor().ok().flatten())
        .or_else(|| win.current_monitor().ok().flatten());
    let Some(mon) = monitor else { return };
    let area = mon.work_area();
    let sz = win.outer_size().unwrap_or(PhysicalSize::new(388, 290));
    let x = area.position.x + area.size.width as i32 - sz.width as i32 - 20;
    let y = area.position.y + 20;
    let _ = win.set_position(Position::Physical(PhysicalPosition::new(x.max(area.position.x), y)));
}

pub fn sync_meeting_popup(app: &tauri::AppHandle, snap: &DetectorSnapshot) {
    let Some(win) = app.get_webview_window("meeting-popup") else {
        return;
    };
    let should_show = matches!(snap.phase, DetectorPhase::PreRollPrompt | DetectorPhase::Recording);
    if should_show {
        let _ = apply_screen_share_stealth(&win, snap.stealth_enabled);
        if !win.is_visible().unwrap_or(false) {
            position_top_right(&win);
            let _ = win.show();
        }
    } else if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
    }
}
