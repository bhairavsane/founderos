use serde::{Deserialize, Serialize};
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutConfig {
    pub hotkey: String,
    pub is_registered: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn toggle_hud(app: tauri::AppHandle) -> Result<bool, String> {
    if let Some(w) = app.get_webview_window("hud") {
        let is_vis = w.is_visible().unwrap_or(false);
        if is_vis {
            w.hide().map_err(|e| e.to_string())?;
            Ok(false)
        } else {
            w.show().map_err(|e| e.to_string())?;
            w.set_focus().map_err(|e| e.to_string())?;
            Ok(true)
        }
    } else {
        Err("HUD window not found".to_string())
    }
}

#[tauri::command]
pub async fn hide_hud(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("hud") {
        w.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_hud_shortcut_config() -> ShortcutConfig {
    let default_hotkey = if cfg!(target_os = "macos") {
        "Option+Space"
    } else {
        "Alt+Space"
    };
    ShortcutConfig {
        hotkey: default_hotkey.to_string(),
        is_registered: false,
        error: Some("Global shortcut registration not yet implemented".to_string()),
    }
}
