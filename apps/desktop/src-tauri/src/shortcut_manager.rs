use crate::shortcut_config::{
    self, current_os, default_shortcut_for_os, is_cmd_space_alias,
    next_suggested_fallback, save_config_atomic, NodraConfig, ShortcutRegistrationStatus,
    ShortcutStatus,
};
use crate::spotlight_check::{
    self, CmdSpaceVerificationStage, CmdSpaceVerificationState, SpotlightVerificationStore,
};
use std::sync::{atomic::{AtomicBool, Ordering}, Mutex};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Default)]
struct InnerShortcutState {
    config: NodraConfig,
    status: Option<ShortcutRegistrationStatus>,
}

pub struct ShortcutManagerState {
    inner: Mutex<InnerShortcutState>,
    pub resident_mode: AtomicBool,
}

impl Default for ShortcutManagerState {
    fn default() -> Self {
        Self { inner: Mutex::new(InnerShortcutState::default()), resident_mode: AtomicBool::new(true) }
    }
}

pub fn is_wayland_session_from(xdg_session: Option<&str>, wayland_display: Option<&str>) -> bool {
    xdg_session.is_some_and(|v| v.eq_ignore_ascii_case("wayland"))
        || wayland_display.is_some_and(|v| !v.trim().is_empty())
}

pub fn is_wayland_session() -> bool {
    cfg!(target_os = "linux")
        && is_wayland_session_from(std::env::var("XDG_SESSION_TYPE").ok().as_deref(), std::env::var("WAYLAND_DISPLAY").ok().as_deref())
}

pub fn build_wayland_degraded_status(attempted: &str) -> ShortcutRegistrationStatus {
    ShortcutRegistrationStatus {
        registered: false,
        active_shortcut: None,
        status: ShortcutStatus::WaylandDegraded,
        error: Some(format!("Wayland blocks global hotkey capture ({attempted}). Bind `nodra --summon` in your desktop environment settings.")),
        suggested_fallback: None,
    }
}

pub fn init_shortcuts(app: &tauri::AppHandle) -> ShortcutRegistrationStatus {
    let config = shortcut_config::load_config();
    if let Some(mgr) = app.try_state::<ShortcutManagerState>() {
        mgr.resident_mode.store(config.resident_mode, Ordering::Relaxed);
    }
    let mut last_err = String::new();
    let candidates = startup_candidates(&config, app);
    for (idx, candidate) in candidates.iter().enumerate() {
        if let Err(err) = bind_shortcut(app, candidate) {
            crate::app_logger::log_event("WARN", "hotkey", &format!("Could not bind {candidate}: {err}"));
            last_err = err;
            continue;
        }
        let status = ShortcutRegistrationStatus {
            registered: true,
            active_shortcut: Some(candidate.clone()),
            status: if idx == 0 { ShortcutStatus::Active } else { ShortcutStatus::Collision },
            error: if idx == 0 { None } else { Some(last_err.clone()) },
            suggested_fallback: None,
        };
        crate::app_logger::log_event("INFO", "hotkey", &format!("Bound Quick Summon hotkey: {candidate}"));
        store_only(app, &config, &status);
        return status;
    }
    let failed = failed_status(&config.hud_shortcut, &last_err);
    store_only(app, &config, &failed);
    crate::app_logger::log_event("WARN", "hotkey", &format!("Startup hotkey fallback exhausted: {:?}", failed.error));
    failed
}

pub fn register_hud_shortcut(app: &tauri::AppHandle, requested: &str) -> ShortcutRegistrationStatus {
    let trimmed = requested.trim();
    if trimmed.is_empty() {
        return collision_keeping_previous(app, "Shortcut cannot be empty", None);
    }
    if cfg!(target_os = "macos") && is_cmd_space_alias(trimmed) && !is_cmd_space_confirmed(app) {
        return collision_keeping_previous(
            app,
            "Release Cmd+Space in System Settings -> Spotlight and complete the live Cmd+Space trigger confirmation first.",
            Some("Option+Space".to_string()),
        );
    }
    rebind_with_rollback(app, trimmed)
}

pub fn current_status(app: &tauri::AppHandle) -> ShortcutRegistrationStatus {
    if let Some(mgr) = app.try_state::<ShortcutManagerState>() {
        if let Ok(guard) = mgr.inner.lock() {
            if let Some(ref st) = guard.status {
                return st.clone();
            }
        }
    }
    ShortcutRegistrationStatus {
        registered: false,
        active_shortcut: None,
        status: ShortcutStatus::Collision,
        error: Some("Shortcut manager not initialized".to_string()),
        suggested_fallback: Some(default_shortcut_for_os(current_os()).to_string()),
    }
}

pub fn arm_cmd_space_probe(app: &tauri::AppHandle) -> CmdSpaceVerificationState {
    let store = app.state::<SpotlightVerificationStore>();
    let state = spotlight_check::begin_verification(&store);
    if cfg!(target_os = "macos") && state.stage == CmdSpaceVerificationStage::PlistReleasedAwaitingTrigger {
        let _ = app.global_shortcut().unregister("Command+Space");
        let _ = app.global_shortcut().on_shortcut("Command+Space", |app, _s, event| {
            if event.state == ShortcutState::Pressed {
                let store = app.state::<SpotlightVerificationStore>();
                if let Ok(confirmed) = spotlight_check::confirm_trigger(&store) {
                    mark_cmd_space_confirmed_in_config(app);
                    let _ = app.global_shortcut().unregister("Command+Space");
                    let _ = app.emit("cmd-space-verification", &confirmed);
                }
            }
        });
    }
    state
}

pub fn mark_cmd_space_confirmed_in_config(app: &tauri::AppHandle) {
    let mut cfg = shortcut_config::load_config();
    cfg.cmd_space_confirmed = true;
    let _ = save_config_atomic(&cfg);
    if let Some(mgr) = app.try_state::<ShortcutManagerState>() {
        if let Ok(mut g) = mgr.inner.lock() {
            g.config.cmd_space_confirmed = true;
        }
    }
}

fn is_cmd_space_confirmed(app: &tauri::AppHandle) -> bool {
    app.try_state::<SpotlightVerificationStore>()
        .is_some_and(|s| s.stage() == CmdSpaceVerificationStage::Confirmed)
}

fn rebind_with_rollback(app: &tauri::AppHandle, next: &str) -> ShortcutRegistrationStatus {
    let (prev_cfg, previous) = {
        let mgr = app.state::<ShortcutManagerState>();
        let g = mgr.inner.lock().unwrap();
        (g.config.clone(), g.status.as_ref().and_then(|s| s.active_shortcut.clone()))
    };
    if let Some(ref prev) = previous { let _ = app.global_shortcut().unregister(prev.as_str()); }
    match bind_shortcut(app, next) {
        Ok(()) => {
            let status = active_status(next);
            persist_and_store(app, &prev_cfg, next, &status);
            status
        }
        Err(err) => {
            let restored = previous.filter(|prev| bind_shortcut(app, prev).is_ok());
            let mut status = failed_status(next, &err);
            status.active_shortcut = restored;
            store_only(app, &prev_cfg, &status);
            status
        }
    }
}

fn bind_shortcut(app: &tauri::AppHandle, shortcut: &str) -> Result<(), String> {
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _s, event| {
            if event.state == ShortcutState::Pressed {
                let _ = crate::hud_macos::toggle_hud(app);
            }
        })
        .map_err(|e| format!("Failed to register {shortcut}: {e}"))
}

fn startup_candidates(config: &NodraConfig, app: &tauri::AppHandle) -> Vec<String> {
    shortcut_config::candidates_for_config(config, current_os(), is_cmd_space_confirmed(app))
}

fn failed_status(attempted: &str, err: &str) -> ShortcutRegistrationStatus {
    if is_wayland_session() { return build_wayland_degraded_status(attempted); }
    ShortcutRegistrationStatus {
        registered: false,
        active_shortcut: None,
        status: ShortcutStatus::Collision,
        error: Some(err.to_string()),
        suggested_fallback: next_suggested_fallback(current_os(), attempted),
    }
}

fn collision_keeping_previous(app: &tauri::AppHandle, err: &str, fallback: Option<String>) -> ShortcutRegistrationStatus {
    ShortcutRegistrationStatus {
        registered: false,
        active_shortcut: current_status(app).active_shortcut,
        status: ShortcutStatus::Collision,
        error: Some(err.to_string()),
        suggested_fallback: fallback,
    }
}

fn active_status(shortcut: &str) -> ShortcutRegistrationStatus {
    ShortcutRegistrationStatus {
        registered: true, active_shortcut: Some(shortcut.to_string()),
        status: ShortcutStatus::Active, error: None, suggested_fallback: None,
    }
}

fn persist_and_store(app: &tauri::AppHandle, base: &NodraConfig, shortcut: &str, status: &ShortcutRegistrationStatus) {
    let mut updated = base.clone();
    updated.hud_shortcut = shortcut.to_string();
    updated.hud_shortcut_customized = !shortcut.eq_ignore_ascii_case(default_shortcut_for_os(current_os()));
    if cfg!(target_os = "macos") && is_cmd_space_alias(shortcut) { updated.cmd_space_confirmed = true; }
    let _ = save_config_atomic(&updated);
    store_only(app, &updated, status);
}

fn store_only(app: &tauri::AppHandle, config: &NodraConfig, status: &ShortcutRegistrationStatus) {
    if let Some(mgr) = app.try_state::<ShortcutManagerState>() {
        if let Ok(mut g) = mgr.inner.lock() { g.config = config.clone(); g.status = Some(status.clone()); }
    }
}
