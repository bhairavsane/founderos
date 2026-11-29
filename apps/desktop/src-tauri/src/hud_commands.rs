use crate::shortcut_config::{load_config, save_config_atomic, ShortcutRegistrationStatus};
use crate::shortcut_manager::{self, ShortcutManagerState};
use crate::spotlight_check::{
    self, CmdSpaceVerificationState, SpotlightConflictStatus, SpotlightVerificationStore,
};
use std::sync::atomic::Ordering;

pub(crate) fn has_summon_flag(argv: &[String]) -> bool {
    argv.iter().any(|arg| arg == "--summon")
}

pub(crate) fn has_minimized_flag(argv: &[String]) -> bool {
    argv.iter().any(|arg| arg == "--minimized" || arg == "--autostart")
}

#[tauri::command]
pub fn set_hud_compact(app: tauri::AppHandle, compact: bool) -> Result<(), String> {
    use tauri::{LogicalSize, Manager, Size};
    let Some(w) = app.get_webview_window("hud") else {
        return Ok(());
    };
    let height = if compact { 60.0 } else { 540.0 };
    w.set_size(Size::Logical(LogicalSize::new(820.0, height)))
        .map_err(|e| e.to_string())
}

pub(crate) fn toggle_hud_window(app: &tauri::AppHandle) -> Result<bool, String> {
    crate::hud_macos::toggle_hud(app)
}

#[tauri::command]
pub async fn toggle_hud(app: tauri::AppHandle) -> Result<bool, String> {
    crate::hud_macos::toggle_hud(&app)
}

#[tauri::command]
pub async fn hide_hud(app: tauri::AppHandle) -> Result<(), String> {
    crate::hud_macos::hide_hud(&app)
}

#[tauri::command]
pub fn get_hud_shortcut_config(app: tauri::AppHandle) -> ShortcutRegistrationStatus {
    shortcut_manager::current_status(&app)
}

#[tauri::command]
pub fn register_hud_shortcut(
    app: tauri::AppHandle,
    shortcut: String,
) -> ShortcutRegistrationStatus {
    shortcut_manager::register_hud_shortcut(&app, &shortcut)
}

#[tauri::command]
pub fn get_resident_mode(app: tauri::AppHandle, state: tauri::State<'_, ShortcutManagerState>) -> bool {
    let _ = app;
    state.resident_mode.load(Ordering::Relaxed)
}

#[tauri::command]
pub fn set_resident_mode(
    enabled: bool,
    state: tauri::State<'_, ShortcutManagerState>,
) -> Result<bool, String> {
    state.resident_mode.store(enabled, Ordering::Relaxed);
    let mut cfg = load_config();
    cfg.resident_mode = enabled;
    save_config_atomic(&cfg)?;
    Ok(enabled)
}

#[tauri::command]
pub fn check_spotlight_conflict() -> SpotlightConflictStatus {
    spotlight_check::check_spotlight_conflict_os()
}

#[tauri::command]
pub fn open_keyboard_shortcuts_settings() -> Result<(), String> {
    spotlight_check::open_keyboard_shortcuts_settings_os()
}

#[tauri::command]
pub fn begin_cmd_space_verification(app: tauri::AppHandle) -> CmdSpaceVerificationState {
    shortcut_manager::arm_cmd_space_probe(&app)
}

#[tauri::command]
pub fn confirm_cmd_space_trigger(
    app: tauri::AppHandle,
    store: tauri::State<'_, SpotlightVerificationStore>,
) -> Result<CmdSpaceVerificationState, String> {
    let state = spotlight_check::confirm_trigger(&store)?;
    shortcut_manager::mark_cmd_space_confirmed_in_config(&app);
    Ok(state)
}

#[tauri::command]
pub fn get_cmd_space_verification_state(
    store: tauri::State<'_, SpotlightVerificationStore>,
) -> CmdSpaceVerificationState {
    spotlight_check::get_verification_state(&store)
}

#[cfg(test)]
mod tests {
    use super::has_summon_flag;

    #[test]
    fn detects_summon_cli_flag() {
        assert!(has_summon_flag(&["founderos".into(), "--summon".into()]));
        assert!(!has_summon_flag(&["founderos".into()]));
    }
}
