use crate::clipboard_commands::ClipboardItemDto;
use crate::clipboard_service::{now_epoch_secs, ClipboardService};
use crate::shortcut_config::{load_config, save_config_atomic};
use founderos_pipeline::WatcherService;
use founderos_runtime::HardwareProfile;
use founderos_storage::{MemoryItem, SqliteStorage};
use std::sync::{Arc, RwLock};

#[derive(Clone, Default)]
pub struct SharedHardwareProfile(pub Arc<RwLock<HardwareProfile>>);

pub fn parse_hardware_profile(s: &str) -> HardwareProfile {
    match s.trim().to_ascii_lowercase().as_str() {
        "lite" => HardwareProfile::Lite,
        "performance" => HardwareProfile::Performance,
        _ => HardwareProfile::Standard,
    }
}

pub fn hardware_profile_name(p: HardwareProfile) -> &'static str {
    match p {
        HardwareProfile::Lite => "lite",
        HardwareProfile::Standard => "standard",
        HardwareProfile::Performance => "performance",
    }
}

fn mem_to_dto(m: MemoryItem) -> ClipboardItemDto {
    ClipboardItemDto {
        id: m.id.to_string(),
        kind: m.kind,
        content: m.content,
        source_app: m.source_app,
        source_domain: m.source_domain,
        embed_status: m.embed_status,
        created_at: m.created_at,
        updated_at: m.updated_at,
        expires_at: m.expires_at,
    }
}

#[tauri::command]
pub async fn pin_memory_item(
    storage: tauri::State<'_, SqliteStorage>,
    content: String,
    source_label: Option<String>,
) -> Result<ClipboardItemDto, String> {
    let trimmed = content.trim().to_string();
    if trimmed.is_empty() {
        return Err("Cannot pin empty content.".to_string());
    }
    let s = storage.inner().clone();
    let item = tokio::task::spawn_blocking(move || {
        s.upsert_memory_item("pin", &trimmed, source_label.as_deref(), None, now_epoch_secs(), 365 * 86_400)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    Ok(mem_to_dto(item))
}

#[tauri::command]
pub async fn list_pinned_memories(
    storage: tauri::State<'_, SqliteStorage>,
) -> Result<Vec<ClipboardItemDto>, String> {
    let s = storage.inner().clone();
    let items = tokio::task::spawn_blocking(move || s.list_pinned_memory_items(now_epoch_secs(), 30))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(items.into_iter().map(mem_to_dto).collect())
}

#[tauri::command]
pub async fn unpin_memory_item(
    svc: tauri::State<'_, Arc<ClipboardService>>,
    id: String,
) -> Result<bool, String> {
    let parsed = id.trim().parse::<u64>().map_err(|_| "Invalid memory id.".to_string())?;
    svc.delete_item(parsed)
}

#[tauri::command]
pub fn get_hardware_profile(state: tauri::State<'_, SharedHardwareProfile>) -> HardwareProfile {
    state.0.read().map(|g| *g).unwrap_or_default()
}

#[tauri::command]
pub fn set_hardware_profile(
    profile: HardwareProfile,
    state: tauri::State<'_, SharedHardwareProfile>,
) -> Result<HardwareProfile, String> {
    if let Ok(mut g) = state.0.write() {
        *g = profile;
    }
    let mut cfg = load_config();
    cfg.hardware_profile = hardware_profile_name(profile).to_string();
    save_config_atomic(&cfg)?;
    Ok(profile)
}

#[tauri::command]
pub fn get_watcher_status(watcher: tauri::State<'_, Option<Arc<WatcherService>>>) -> usize {
    watcher.as_ref().map_or(0, |w| w.watched_dir_count())
}
