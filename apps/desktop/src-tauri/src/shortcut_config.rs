use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn default_retention_days() -> u32 { 7 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct NodraConfig {
    pub hud_shortcut: String,
    pub hud_shortcut_customized: bool,
    pub resident_mode: bool,
    pub cmd_space_confirmed: bool,
    pub clipboard_paused: bool,
    #[serde(default = "default_retention_days")]
    pub clipboard_retention_days: u32,
    pub clipboard_excluded_apps: Vec<String>,
    pub clipboard_excluded_domains: Vec<String>,
    #[serde(default)]
    pub hardware_profile: String,
}

impl Default for NodraConfig {
    fn default() -> Self { Self::default_for_os(current_os()) }
}

impl NodraConfig {
    pub fn default_for_os(os: &str) -> Self {
        Self {
            hud_shortcut: default_shortcut_for_os(os).to_string(),
            hud_shortcut_customized: false,
            resident_mode: true,
            cmd_space_confirmed: false,
            clipboard_paused: false,
            clipboard_retention_days: 7,
            clipboard_excluded_apps: Vec::new(),
            clipboard_excluded_domains: Vec::new(),
            hardware_profile: "standard".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutStatus {
    Active,
    Collision,
    WaylandDegraded,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortcutRegistrationStatus {
    pub registered: bool,
    pub active_shortcut: Option<String>,
    pub status: ShortcutStatus,
    pub error: Option<String>,
    pub suggested_fallback: Option<String>,
}

pub fn current_os() -> &'static str {
    if cfg!(target_os = "macos") { "macos" } else if cfg!(target_os = "windows") { "windows" } else { "linux" }
}

pub fn default_shortcut_for_os(os: &str) -> &'static str {
    if os.eq_ignore_ascii_case("macos") { "Option+Space" } else { "Alt+Space" }
}

pub fn fallback_chain_for_os(os: &str) -> &'static [&'static str] {
    if os.eq_ignore_ascii_case("macos") {
        &["Option+Space"]
    } else {
        &["Alt+Space", "Alt+Shift+Space", "Ctrl+Shift+Space"]
    }
}

pub fn candidates_for_config(config: &NodraConfig, os: &str, cmd_space_ok: bool) -> Vec<String> {
    let mut list = Vec::new();
    let allow_saved = config.hud_shortcut_customized
        && (!os.eq_ignore_ascii_case("macos") || !is_cmd_space_alias(&config.hud_shortcut) || cmd_space_ok);
    if allow_saved && !config.hud_shortcut.trim().is_empty() {
        list.push(config.hud_shortcut.clone());
    }
    for fb in fallback_chain_for_os(os) {
        if !list.iter().any(|item| item.eq_ignore_ascii_case(fb)) {
            list.push((*fb).to_string());
        }
    }
    list
}

pub fn next_suggested_fallback(os: &str, failed: &str) -> Option<String> {
    let norm = normalize_token(failed);
    fallback_chain_for_os(os)
        .iter()
        .find(|c| normalize_token(c) != norm)
        .map(|s| (*s).to_string())
}

pub fn is_cmd_space_alias(shortcut: &str) -> bool {
    matches!(normalize_token(shortcut).as_str(), "cmd+space" | "command+space" | "super+space" | "meta+space")
}

pub fn normalize_token(shortcut: &str) -> String {
    shortcut.split('+').map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("+")
}

pub fn config_path() -> PathBuf {
    crate::paths::get_nodra_root().join("config.json")
}

pub fn load_config() -> NodraConfig {
    load_config_from(&config_path())
}

pub fn load_config_from(path: &Path) -> NodraConfig {
    let Ok(raw) = fs::read_to_string(path) else { return NodraConfig::default(); };
    serde_json::from_str(&raw).unwrap_or_else(|e| {
        crate::app_logger::log_event("WARN", "config", &format!("Invalid {}: {e}", path.display()));
        NodraConfig::default()
    })
}

pub fn save_config_atomic(cfg: &NodraConfig) -> Result<(), String> {
    save_config_atomic_to(&config_path(), cfg)
}

pub fn save_config_atomic_to(path: &Path, cfg: &NodraConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create config dir failed: {e}"))?;
    }
    let payload = serde_json::to_vec_pretty(cfg).map_err(|e| format!("serialize config failed: {e}"))?;
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("config.json");
    let tmp = path.with_file_name(format!(".{name}.{}.{seq}.tmp", std::process::id()));
    let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(&tmp)
        .map_err(|e| format!("open temp config failed: {e}"))?;
    f.write_all(&payload).and_then(|_| f.sync_all()).map_err(|e| format!("write temp config failed: {e}"))?;
    drop(f);
    fs::rename(&tmp, path).map_err(|e| format!("rename config failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcut_manager::{build_wayland_degraded_status, is_wayland_session_from};
    use crate::spotlight_check::parse_spotlight_plist_bytes;

    fn tmp_cfg(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nodra_cfg_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        dir.join("config.json")
    }

    #[test]
    fn config_atomic_round_trip_and_overwrite() {
        let p = tmp_cfg("round_trip");
        let a = NodraConfig { hud_shortcut: "Alt+Shift+Space".into(), resident_mode: true, cmd_space_confirmed: false, ..Default::default() };
        save_config_atomic_to(&p, &a).unwrap(); assert_eq!(load_config_from(&p), a);
        let b = NodraConfig { hud_shortcut: "Ctrl+Shift+Space".into(), resident_mode: false, cmd_space_confirmed: true, clipboard_paused: true, clipboard_retention_days: 30, ..Default::default() };
        save_config_atomic_to(&p, &b).unwrap(); assert_eq!(load_config_from(&p), b);
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn corrupt_json_recovers_to_os_defaults() {
        let p = tmp_cfg("corrupt"); fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "{not-valid-json").unwrap(); assert_eq!(load_config_from(&p), NodraConfig::default());
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn os_default_and_fallback_chains_avoid_ctrl_space() {
        assert_eq!(default_shortcut_for_os("macos"), "Option+Space");
        assert_eq!(default_shortcut_for_os("windows"), "Alt+Space");
        assert_eq!(default_shortcut_for_os("linux"), "Alt+Space");
        assert_eq!(fallback_chain_for_os("macos"), &["Option+Space"]);
        assert_eq!(fallback_chain_for_os("windows"), &["Alt+Space", "Alt+Shift+Space", "Ctrl+Shift+Space"]);
        assert_eq!(fallback_chain_for_os("linux"), &["Alt+Space", "Alt+Shift+Space", "Ctrl+Shift+Space"]);
        for os in ["macos", "windows", "linux"] {
            assert!(!fallback_chain_for_os(os).iter().any(|s| normalize_token(s) == "ctrl+space"));
        }
    }

    #[test]
    fn wayland_session_detection_and_degraded_status() {
        assert!(is_wayland_session_from(Some("wayland"), None));
        assert!(is_wayland_session_from(Some("x11"), Some("wayland-0")));
        assert!(!is_wayland_session_from(Some("x11"), None));
        let st = build_wayland_degraded_status("Alt+Space");
        assert!(!st.registered);
        assert_eq!(st.status, ShortcutStatus::WaylandDegraded);
        assert!(st.error.as_deref().unwrap_or("").contains("nodra --summon"));
        assert_eq!(serde_json::to_value(&st).unwrap()["status"], "wayland_degraded");
    }

    #[test]
    fn legacy_fallback_config_deserializes_with_customized_false() {
        let legacy: NodraConfig = serde_json::from_str(r#"{"hud_shortcut":"Alt+Shift+Space"}"#).unwrap();
        assert!(!legacy.hud_shortcut_customized);
        assert_eq!(candidates_for_config(&legacy, "windows", false), vec!["Alt+Space", "Alt+Shift+Space", "Ctrl+Shift+Space"]);
        let custom = NodraConfig { hud_shortcut_customized: true, ..legacy };
        assert_eq!(candidates_for_config(&custom, "windows", false), vec!["Alt+Shift+Space", "Alt+Space", "Ctrl+Shift+Space"]);
    }

    fn plist_fixture(hotkeys: Vec<(&str, Option<bool>)>) -> Vec<u8> {
        let mut hk = plist::Dictionary::new();
        for (id, enabled) in hotkeys {
            let mut entry = plist::Dictionary::new();
            if let Some(flag) = enabled { entry.insert("enabled".into(), plist::Value::Boolean(flag)); }
            hk.insert(id.into(), plist::Value::Dictionary(entry));
        }
        let mut root = plist::Dictionary::new();
        root.insert("AppleSymbolicHotKeys".into(), plist::Value::Dictionary(hk));
        let mut out = Vec::new();
        plist::Value::Dictionary(root).to_writer_binary(&mut out).unwrap();
        out
    }

    #[test]
    fn spotlight_plist_fixtures_handle_missing_enabled_and_disabled_key_64() {
        for (id, flag, expect_owned) in [("65", Some(false), true), ("64", None, true), ("64", Some(true), true), ("64", Some(false), false)] {
            let st = parse_spotlight_plist_bytes(&plist_fixture(vec![(id, flag)]));
            assert_eq!((st.spotlight_owns_cmd_space, st.plist_readable), (expect_owned, true));
        }
    }
}
