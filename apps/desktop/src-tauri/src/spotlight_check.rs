use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct SpotlightConflictStatus {
    pub spotlight_owns_cmd_space: bool,
    pub plist_readable: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CmdSpaceVerificationStage {
    #[default]
    Unverified,
    PlistReleasedAwaitingTrigger,
    Confirmed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CmdSpaceVerificationState {
    pub stage: CmdSpaceVerificationStage,
    pub spotlight_owns_cmd_space: bool,
    pub plist_readable: bool,
}

#[derive(Default)]
pub struct SpotlightVerificationStore(pub Mutex<CmdSpaceVerificationStage>);

impl SpotlightVerificationStore {
    pub fn from_config(cmd_space_confirmed: bool) -> Self {
        let initial = if cfg!(target_os = "macos")
            && cmd_space_confirmed
            && !check_spotlight_conflict_os().spotlight_owns_cmd_space
        {
            CmdSpaceVerificationStage::Confirmed
        } else {
            CmdSpaceVerificationStage::Unverified
        };
        Self(Mutex::new(initial))
    }

    pub fn stage(&self) -> CmdSpaceVerificationStage {
        self.0.lock().map(|g| *g).unwrap_or_default()
    }

    pub fn set_stage(&self, next: CmdSpaceVerificationStage) {
        if let Ok(mut g) = self.0.lock() {
            *g = next;
        }
    }
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn parse_spotlight_plist_bytes(bytes: &[u8]) -> SpotlightConflictStatus {
    let Ok(root) = plist::Value::from_reader(std::io::Cursor::new(bytes)) else {
        return SpotlightConflictStatus {
            spotlight_owns_cmd_space: true,
            plist_readable: false,
        };
    };
    let Some(root_dict) = root.as_dictionary() else {
        return SpotlightConflictStatus {
            spotlight_owns_cmd_space: true,
            plist_readable: false,
        };
    };
    // Apple defaults key "64" (Spotlight Cmd+Space) to enabled when key "64" or "enabled" is absent.
    let enabled = root_dict
        .get("AppleSymbolicHotKeys")
        .and_then(|v| v.as_dictionary())
        .and_then(|hotkeys| hotkeys.get("64"))
        .and_then(|v| v.as_dictionary())
        .and_then(|entry| entry.get("enabled"))
        .and_then(|v| v.as_boolean());

    SpotlightConflictStatus {
        spotlight_owns_cmd_space: enabled != Some(false),
        plist_readable: true,
    }
}

#[cfg(target_os = "macos")]
pub fn check_spotlight_conflict_os() -> SpotlightConflictStatus {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let plist_path = std::path::PathBuf::from(home)
        .join("Library")
        .join("Preferences")
        .join("com.apple.symbolichotkeys.plist");
    let Ok(bytes) = std::fs::read(&plist_path) else {
        return SpotlightConflictStatus {
            spotlight_owns_cmd_space: true,
            plist_readable: false,
        };
    };
    parse_spotlight_plist_bytes(&bytes)
}

#[cfg(not(target_os = "macos"))]
pub fn check_spotlight_conflict_os() -> SpotlightConflictStatus {
    SpotlightConflictStatus {
        spotlight_owns_cmd_space: false,
        plist_readable: false,
    }
}

pub fn begin_verification(store: &SpotlightVerificationStore) -> CmdSpaceVerificationState {
    let conflict = check_spotlight_conflict_os();
    let stage = if cfg!(target_os = "macos") && conflict.spotlight_owns_cmd_space {
        CmdSpaceVerificationStage::Unverified
    } else if store.stage() == CmdSpaceVerificationStage::Confirmed {
        CmdSpaceVerificationStage::Confirmed
    } else {
        CmdSpaceVerificationStage::PlistReleasedAwaitingTrigger
    };
    store.set_stage(stage);
    CmdSpaceVerificationState {
        stage,
        spotlight_owns_cmd_space: conflict.spotlight_owns_cmd_space,
        plist_readable: conflict.plist_readable,
    }
}

pub fn confirm_trigger(store: &SpotlightVerificationStore) -> Result<CmdSpaceVerificationState, String> {
    let conflict = check_spotlight_conflict_os();
    if cfg!(target_os = "macos") && conflict.spotlight_owns_cmd_space {
        store.set_stage(CmdSpaceVerificationStage::Unverified);
        return Err("Spotlight still owns Cmd+Space in System Settings".to_string());
    }
    if store.stage() == CmdSpaceVerificationStage::Unverified {
        return Err("Begin Cmd+Space plist verification before confirming trigger".to_string());
    }
    store.set_stage(CmdSpaceVerificationStage::Confirmed);
    Ok(CmdSpaceVerificationState {
        stage: CmdSpaceVerificationStage::Confirmed,
        spotlight_owns_cmd_space: conflict.spotlight_owns_cmd_space,
        plist_readable: conflict.plist_readable,
    })
}

pub fn get_verification_state(store: &SpotlightVerificationStore) -> CmdSpaceVerificationState {
    let conflict = check_spotlight_conflict_os();
    let mut stage = store.stage();
    if cfg!(target_os = "macos") && conflict.spotlight_owns_cmd_space {
        stage = CmdSpaceVerificationStage::Unverified;
        store.set_stage(stage);
    }
    CmdSpaceVerificationState {
        stage,
        spotlight_owns_cmd_space: conflict.spotlight_owns_cmd_space,
        plist_readable: conflict.plist_readable,
    }
}

pub fn open_keyboard_shortcuts_settings_os() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
            .status()
            .map_err(|e| format!("Failed to open System Settings: {e}"))?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!("open System Settings exited with {status}"))
        };
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("macOS Keyboard Shortcuts settings are only available on macOS".to_string())
    }
}
