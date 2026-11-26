use founderos_storage::SqliteStorage;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;

#[derive(Default)]
pub struct AssetScopeRegistry(pub Mutex<HashSet<PathBuf>>);

pub fn is_forbidden_scope_root(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    let lower = raw.to_ascii_lowercase();
    lower.contains(".founderos")
        || path.components().count() <= 1
}

pub fn normalize_scope_root(path: &Path) -> Option<PathBuf> {
    let trimmed = path.as_os_str();
    if trimmed.is_empty() || is_forbidden_scope_root(path) {
        return None;
    }
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    let cleaned = if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        resolved
    };
    if is_forbidden_scope_root(&cleaned) {
        None
    } else {
        Some(cleaned)
    }
}

pub fn allow_indexed_root(app: &tauri::AppHandle, path: &Path) -> Result<bool, String> {
    let Some(norm) = normalize_scope_root(path) else {
        return Ok(false);
    };
    let scope = app.asset_protocol_scope();
    scope
        .allow_directory(&norm, true)
        .map_err(|e| format!("Failed to allow asset directory: {e}"))?;
    if let Some(reg) = app.try_state::<AssetScopeRegistry>() {
        if let Ok(mut guard) = reg.0.lock() {
            guard.insert(norm);
        }
    }
    Ok(true)
}

pub fn allow_indexed_file(app: &tauri::AppHandle, path: &Path) -> Result<bool, String> {
    if !path.is_file() || is_forbidden_scope_root(path) {
        return Ok(false);
    }
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    let cleaned = s.strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(resolved);
    if is_forbidden_scope_root(&cleaned) {
        return Ok(false);
    }
    app.asset_protocol_scope()
        .allow_file(&cleaned)
        .map_err(|e| format!("Failed to allow asset file: {e}"))?;
    Ok(true)
}

pub fn forbid_removed_root(app: &tauri::AppHandle, path: &Path) -> Result<(), String> {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    let norm = s.strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(resolved);
    let scope = app.asset_protocol_scope();
    let _ = scope.forbid_directory(&norm, true);
    if let Some(reg) = app.try_state::<AssetScopeRegistry>() {
        if let Ok(mut guard) = reg.0.lock() {
            guard.remove(&norm);
        }
    }
    Ok(())
}

pub fn sync_scope_from_storage(app: &tauri::AppHandle, storage: &SqliteStorage) -> usize {
    let Ok(summary) = storage.query_library_summary() else {
        return 0;
    };
    let mut allowed = 0usize;
    for folder in summary.folders {
        if allow_indexed_root(app, Path::new(&folder.path)).unwrap_or(false) {
            allowed += 1;
        }
    }
    allowed
}

#[tauri::command]
pub fn remove_watched_folder_scope(app: tauri::AppHandle, dir_path: String) -> Result<(), String> {
    forbid_removed_root(&app, Path::new(&dir_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_guard_rejects_founderos_home_and_filesystem_roots() {
        assert!(is_forbidden_scope_root(Path::new("/")));
        assert!(is_forbidden_scope_root(Path::new("/Users/alice/.founderos/data")));
        assert!(!is_forbidden_scope_root(Path::new("/Users/alice/Documents/Deck")));
        assert_eq!(normalize_scope_root(Path::new("")), None);
        assert_eq!(normalize_scope_root(Path::new("/Users/alice/.founderos")), None);
    }
}
