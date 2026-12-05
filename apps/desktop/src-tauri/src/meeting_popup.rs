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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupVisibilityAction {
    Show { stealth: bool },
    Hide,
}

pub fn decide_popup_action(snap: &DetectorSnapshot) -> PopupVisibilityAction {
    if matches!(snap.phase, DetectorPhase::PreRollPrompt | DetectorPhase::Recording | DetectorPhase::Paused) {
        PopupVisibilityAction::Show { stealth: snap.stealth_enabled }
    } else {
        PopupVisibilityAction::Hide
    }
}

#[cfg(target_os = "macos")]
fn configure_macos_floating_window(win: &tauri::WebviewWindow) {
    use tauri_nspanel::objc2::{msg_send, runtime::AnyObject};
    if let Ok(ns_win_ptr) = win.ns_window() {
        unsafe {
            let ns_win: *mut AnyObject = ns_win_ptr.cast();
            let _: () = msg_send![ns_win, setLevel: 3isize]; // NSFloatingWindowLevel
            let _: () = msg_send![ns_win, setHidesOnDeactivate: false];
            let _: () = msg_send![ns_win, setCollectionBehavior: 257usize]; // CanJoinAllSpaces | FullScreenAuxiliary
            let _: () = msg_send![ns_win, orderFrontRegardless];
        }
    }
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
    if let Err(e) = win.set_position(Position::Physical(PhysicalPosition::new(x.max(area.position.x), y))) {
        crate::app_logger::log_event("WARN", "meetings", &format!("Failed to position meeting popup: {e}"));
    }
}

pub fn sync_meeting_popup(app: &tauri::AppHandle, snap: &DetectorSnapshot) {
    let action = decide_popup_action(snap);
    let app_handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || {
        let Some(win) = app_handle.get_webview_window("meeting-popup") else {
            return;
        };
        match action {
            PopupVisibilityAction::Show { stealth } => {
                let _ = apply_screen_share_stealth(&win, stealth);
                if !win.is_visible().unwrap_or(false) {
                    position_top_right(&win);
                    if let Err(err) = win.show() {
                        crate::app_logger::log_event("WARN", "meetings", &format!("Failed to show meeting popup: {err}"));
                    }
                    #[cfg(target_os = "macos")]
                    configure_macos_floating_window(&win);
                }
            }
            PopupVisibilityAction::Hide => {
                if win.is_visible().unwrap_or(false) {
                    if let Err(err) = win.hide() {
                        crate::app_logger::log_event("WARN", "meetings", &format!("Failed to hide meeting popup: {err}"));
                    }
                }
            }
        }
    }) {
        crate::app_logger::log_event("WARN", "meetings", &format!("Failed to dispatch meeting popup sync: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot(phase: DetectorPhase, stealth_enabled: bool) -> DetectorSnapshot {
        DetectorSnapshot {
            phase,
            platform: None,
            title: None,
            pre_roll_secs: 0.0,
            brain_load: None,
            active_meeting_id: None,
            elapsed_secs: 0.0,
            monologue_nudge: None,
            live_recall: None,
            live_contradictions: Vec::new(),
            wrapup_rescue: Vec::new(),
            stealth_enabled,
            stt_warning: None,
        }
    }

    #[test]
    fn popup_visibility_action_matches_detector_phase() {
        assert_eq!(
            decide_popup_action(&sample_snapshot(DetectorPhase::PreRollPrompt, true)),
            PopupVisibilityAction::Show { stealth: true }
        );
        assert_eq!(
            decide_popup_action(&sample_snapshot(DetectorPhase::Recording, false)),
            PopupVisibilityAction::Show { stealth: false }
        );
        assert_eq!(
            decide_popup_action(&sample_snapshot(DetectorPhase::Paused, true)),
            PopupVisibilityAction::Show { stealth: true }
        );
        assert_eq!(
            decide_popup_action(&sample_snapshot(DetectorPhase::Idle, true)),
            PopupVisibilityAction::Hide
        );
        assert_eq!(
            decide_popup_action(&sample_snapshot(DetectorPhase::Cooldown, true)),
            PopupVisibilityAction::Hide
        );
    }
}
