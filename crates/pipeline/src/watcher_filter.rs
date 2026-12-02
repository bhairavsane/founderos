use ignore::{gitignore::GitignoreBuilder, WalkBuilder};
use std::fs::Metadata;
use std::path::{Path, PathBuf};

pub const MACOS_SF_DATALESS: u32 = 0x4000_0000;
pub const WIN_FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
pub const WIN_FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
pub const WIN_FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;

const IGNORED_DIRS: &[&str] = &[
    "node_modules", ".git", "target", "dist", "build", ".venv", "venv",
    "__pycache__", ".turbo", ".next", ".nuxt", "coverage", ".founderos",
    "whatsapp", "instagram", "facebook", "messenger", "telegram", "signal", "imessage",
];

const SUPPORTED_EXTS: &[&str] = &[
    "txt", "md", "markdown", "mdx", "pdf", "json", "csv", "tsv", "docx", "pptx",
    "xlsx", "ods", "odt", "vtt", "srt", "eml", "mbox", "ics", "ipynb", "excalidraw",
    "drawio", "key", "pages", "numbers", "fig",
    "rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "go", "html",
    "css", "xml", "yaml", "yml", "toml", "sql", "sh", "bat", "ps1",
    "png", "jpg", "jpeg", "webp", "gif", "wav", "mp3", "m4a", "flac",
    "mp4", "mov", "mkv", "webm",
];

#[derive(Debug, Default)]
pub struct WalkedWatchTargets {
    pub watch_dirs: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

pub fn normalize_watch_path(path: &Path) -> PathBuf {
    let is_dir = std::fs::symlink_metadata(path).map(|m| m.is_dir()).unwrap_or(false);
    let resolved = if is_dir {
        path.canonicalize().ok()
    } else {
        path.parent().and_then(|p| p.canonicalize().ok()).and_then(|p| Some(p.join(path.file_name()?)))
    };
    let chosen = resolved.unwrap_or_else(|| path.to_path_buf());
    let raw = chosen.to_string_lossy();
    raw.strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(chosen)
}

pub fn founderos_home_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_else(|_| ".".to_string());
    normalize_watch_path(&PathBuf::from(home).join(".founderos"))
}

pub fn is_founderos_internal_path(path: &Path) -> bool {
    let norm = normalize_watch_path(path);
    norm.starts_with(founderos_home_dir())
        || norm.components().any(|c| c.as_os_str().to_str().is_some_and(|s| s.eq_ignore_ascii_case(".founderos")))
}

pub fn is_hardcoded_ignored_path(path: &Path) -> bool {
    if is_founderos_internal_path(path) { return true; }
    if path.components().any(|c| c.as_os_str().to_str().is_some_and(|n| IGNORED_DIRS.contains(&n.to_ascii_lowercase().as_str()))) {
        return true;
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    matches!(name.as_str(), ".ds_store" | "thumbs.db" | "desktop.ini" | ".env" | "id_rsa"
        | "wpndatabase.db" | "cookies" | "login data" | "web data" | "local state")
        || name.starts_with(".env.") || name.starts_with(".#")
        || ["whatsapp", "instagram", "facebook", "telegram", "signal"].iter().any(|p| name.contains(p))
        || [".lock", ".tmp", ".part", ".crdownload", ".swp", "~", ".pem", ".key", ".p12"].iter().any(|s| name.ends_with(s))
        || name.contains("id_rsa") || name.contains("credential") || name.contains("secret")
        || crate::file_discovery::is_sql_dump_or_backup(path)
}

/// Allows SVGs > 5KB (<= 512KB) containing `<text` nodes (architecture diagrams) while ignoring tiny UI icons.
pub fn is_searchable_svg(path: &Path) -> bool {
    if is_cloud_stub_path(path) {
        return false;
    }
    let Ok(meta) = std::fs::metadata(path) else { return false; };
    if meta.len() <= 5 * 1024 || meta.len() > 512 * 1024 {
        return false;
    }
    let Ok(bytes) = std::fs::read(path) else { return false; };
    let low = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
    low.contains("<text")
}

pub fn is_supported_watch_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else { return false; };
    let low = ext.to_ascii_lowercase();
    SUPPORTED_EXTS.contains(&low.as_str()) || (low == "svg" && is_searchable_svg(path))
}

pub fn is_macos_dataless_flags(st_flags: u32) -> bool {
    (st_flags & MACOS_SF_DATALESS) != 0
}

pub fn is_windows_cloud_stub_attrs(attrs: u32) -> bool {
    (attrs & (WIN_FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | WIN_FILE_ATTRIBUTE_RECALL_ON_OPEN | WIN_FILE_ATTRIBUTE_OFFLINE)) != 0
}

pub fn is_cloud_stub_metadata(meta: &Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        is_macos_dataless_flags(meta.st_flags())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        is_windows_cloud_stub_attrs(meta.file_attributes())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = meta;
        false
    }
}

pub fn is_cloud_stub_path(path: &Path) -> bool {
    std::fs::symlink_metadata(path).map(|m| is_cloud_stub_metadata(&m)).unwrap_or(false)
}

pub fn is_ignored_by_ancestors(roots: &[PathBuf], target: &Path, is_dir: bool) -> bool {
    if is_hardcoded_ignored_path(target) {
        return true;
    }
    let norm_target = normalize_watch_path(target);
    let root = roots.iter().find(|r| norm_target.starts_with(r));
    let Some(base_root) = root else { return false };
    let mut dir = if is_dir { norm_target.as_path() } else { norm_target.parent().unwrap_or(base_root) };
    loop {
        for gi_name in [".gitignore", ".ignore"] {
            let gi_path = dir.join(gi_name);
            if gi_path.is_file() {
                let mut builder = GitignoreBuilder::new(dir);
                if builder.add(&gi_path).is_none() {
                    if let Ok(matcher) = builder.build() {
                        if matcher.matched_path_or_any_parents(&norm_target, is_dir).is_ignore() {
                            return true;
                        }
                    }
                }
            }
        }
        if dir == base_root {
            break;
        }
        let Some(parent) = dir.parent() else { break };
        dir = parent;
    }
    false
}

pub fn discover_watch_tree(root: &Path) -> WalkedWatchTargets {
    let mut out = WalkedWatchTargets::default();
    if is_hardcoded_ignored_path(root) || !root.exists() {
        return out;
    }
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .standard_filters(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true)
        .ignore(true)
        .require_git(false)
        .filter_entry(|entry| !is_hardcoded_ignored_path(entry.path()))
        .build();

    for entry in walker.flatten() {
        let path = normalize_watch_path(entry.path());
        if entry.file_type().is_some_and(|ft| ft.is_dir()) {
            out.watch_dirs.push(path);
        } else if entry.file_type().is_some_and(|ft| ft.is_file())
            && is_supported_watch_file(&path)
        {
            out.files.push(path);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_stub_bitmasks_match_macos_and_windows_specs() {
        assert!(is_macos_dataless_flags(MACOS_SF_DATALESS));
        assert!(!is_macos_dataless_flags(0));
        assert!(is_windows_cloud_stub_attrs(WIN_FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS));
        assert!(is_windows_cloud_stub_attrs(WIN_FILE_ATTRIBUTE_RECALL_ON_OPEN));
        assert!(is_windows_cloud_stub_attrs(WIN_FILE_ATTRIBUTE_OFFLINE));
        assert!(!is_windows_cloud_stub_attrs(0x20)); // FILE_ATTRIBUTE_ARCHIVE only
    }

    #[test]
    fn founderos_home_and_bloat_dirs_are_always_ignored() {
        let internal = founderos_home_dir().join("data").join("founderos.db-wal");
        assert!(is_founderos_internal_path(&internal));
        assert!(is_hardcoded_ignored_path(&internal));
        assert!(is_hardcoded_ignored_path(Path::new("/repo/.venv/bin/python")));
        assert!(is_hardcoded_ignored_path(Path::new("/repo/node_modules/x/a.js")));
        assert!(is_hardcoded_ignored_path(Path::new("/Users/me/WhatsApp/chat.txt")));
        assert!(is_hardcoded_ignored_path(Path::new("/Users/me/wpndatabase.db")));
        assert!(is_hardcoded_ignored_path(Path::new("/Chrome/User Data/Default/Login Data")));
        assert!(is_supported_watch_file(Path::new("notes.md")));
        assert!(!is_supported_watch_file(Path::new("archive.zip")));
        for ext in ["pptx", "xlsx", "ods", "odt", "vtt", "srt", "eml", "mbox", "ics", "ipynb", "excalidraw", "key", "pages", "fig"] {
            assert!(is_supported_watch_file(Path::new(&format!("sample.{ext}"))), "missing ext {ext}");
        }
    }
}
