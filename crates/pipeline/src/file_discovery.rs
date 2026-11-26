use crate::error::PipelineError;
use founderos_domain::Modality;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct DiscoveredFile {
    pub path: PathBuf,
    pub name: String,
    pub mime_type: String,
    pub modality: Modality,
    pub size_bytes: u64,
}

pub struct FileScanner {
    pub max_file_size_bytes: u64,
}

impl Default for FileScanner {
    fn default() -> Self {
        Self {
            max_file_size_bytes: 200 * 1024 * 1024, // 200 MB
        }
    }
}

impl FileScanner {
    pub fn scan_directory(&self, root: &Path) -> Result<Vec<DiscoveredFile>, PipelineError> {
        let mut files = Vec::new();
        for entry in WalkDir::new(root)
            .into_iter()
            .filter_entry(|e| !is_ignored(e.path()))
        {
            let entry = entry.map_err(|e| PipelineError::Extraction(e.to_string()))?;
            if entry.file_type().is_file() {
                let path = entry.path().to_path_buf();
                if let Ok(meta) = entry.metadata() {
                    let len = meta.len();
                    if len <= self.max_file_size_bytes && !is_oversized_data_bloat(&path, len) {
                        let name = entry.file_name().to_string_lossy().to_string();
                        let mime_type = detect_mime_type(&path);
                        let modality = Modality::from_mime_type(&mime_type);
                        files.push(DiscoveredFile {
                            path,
                            name,
                            mime_type,
                            modality,
                            size_bytes: len,
                        });
                    }
                }
            }
        }
        Ok(files)
    }
}

fn is_ignored(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if name.starts_with('.') && name != "." {
        return true;
    }
    if matches!(
        name,
        "node_modules" | "target" | "dist" | "build" | "vendor" | ".git" | "venv" | ".venv"
            | "__pycache__" | "site-packages" | "env" | ".turbo" | "coverage" | "graphify-out"
            | ".next" | ".nuxt" | ".svelte-kit" | ".cache" | "out" | "bower_components"
            | ".pytest_cache" | ".mypy_cache" | ".ruff_cache" | ".tox" | "htmlcov"
            | "storybook-static"
    ) {
        return true;
    }

    let lower_name = name.to_ascii_lowercase();
    if matches!(
        lower_name.as_str(),
        "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "cargo.lock" | "poetry.lock"
            | "composer.lock" | "gemfile.lock" | "uv.lock" | "pipfile.lock" | "podfile.lock"
            | "flake.lock" | "bun.lock" | "thumbs.db" | "desktop.ini"
    ) || lower_name.ends_with(".min.js")
        || lower_name.ends_with(".min.css")
        || lower_name.ends_with(".bundle.js")
        || lower_name.ends_with(".chunk.js")
        || lower_name.ends_with("-wal")
        || lower_name.ends_with("-shm")
        || lower_name.ends_with("-journal")
        || is_sql_dump_or_backup(path)
    {
        return true;
    }

    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "woff" | "woff2" | "ttf" | "otf" | "eot" | "ico" | "icns" | "cur" | "db" | "sqlite"
            | "sqlite3" | "db3" | "db-wal" | "db-shm" | "db-journal" | "lockb" | "bin" | "dat"
            | "pak" | "exe" | "dll" | "so" | "dylib" | "class" | "wasm" | "o" | "obj" | "lib"
            | "a" | "zip" | "tar" | "gz" | "7z" | "rar" | "tgz" | "pyc" | "pyo" | "pyd"
            | "svg" | "map" | "log" | "tsbuildinfo" | "snap" | "pb" | "onnx" | "gguf"
            | "safetensors" | "pt" | "pth" | "ckpt" | "parquet" | "arrow" | "tmp" | "bak"
    )
}

fn is_oversized_data_bloat(path: &Path, size_bytes: u64) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let cap = match ext.as_str() {
        "json" | "jsonl" | "ndjson" | "sql" | "csv" | "xml" | "html" | "htm" | "yaml" | "yml" => {
            512 * 1024
        }
        "rs" | "ts" | "tsx" | "js" | "cjs" | "mjs" | "py" | "pyi" | "go" | "css" | "sh" | "bat"
        | "ps1" | "toml" | "tf" => 2 * 1024 * 1024,
        _ => return false,
    };
    size_bytes > cap
}

pub fn detect_mime_type(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match ext.as_str() {
        "txt" | "md" | "markdown" => "text/plain".to_string(),
        "pdf" => "application/pdf".to_string(),
        "json" => "application/json".to_string(),
        "csv" => "text/csv".to_string(),
        "rs" | "ts" | "tsx" | "js" | "py" | "go" | "html" | "css" | "svg" | "xml" | "yaml"
        | "yml" | "toml" | "sql" | "sh" | "bat" | "ps1" => "text/plain".to_string(),
        "png" => "image/png".to_string(),
        "jpg" | "jpeg" => "image/jpeg".to_string(),
        "webp" => "image/webp".to_string(),
        "gif" => "image/gif".to_string(),
        "wav" => "audio/wav".to_string(),
        "mp3" => "audio/mp3".to_string(),
        "m4a" => "audio/m4a".to_string(),
        "flac" => "audio/flac".to_string(),
        "mp4" => "video/mp4".to_string(),
        "mov" => "video/quicktime".to_string(),
        "mkv" => "video/x-matroska".to_string(),
        "webm" => "video/webm".to_string(),
        _ => "application/octet-stream".to_string(),
    }
}

pub fn is_sql_dump_filename(lower_name: &str) -> bool {
    if lower_name.ends_with(".sql.bak") || lower_name.ends_with(".dump") {
        return true;
    }
    lower_name.ends_with(".sql")
        && (lower_name.contains("backup")
            || lower_name.contains("export")
            || lower_name.contains("dump")
            || lower_name.contains("_db_"))
}

pub fn is_sql_dump_or_backup(path: &Path) -> bool {
    let lower_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if is_sql_dump_filename(&lower_name) {
        return true;
    }
    if lower_name.ends_with(".sql") {
        return has_sql_dump_header(path);
    }
    false
}

fn has_sql_dump_header(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut buf = [0u8; 2048];
    let Ok(n) = file.read(&mut buf) else {
        return false;
    };
    if n == 0 {
        return false;
    }
    let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
    const DUMP_MARKERS: &[&str] = &[
        "-- mysql dump",
        "-- postgresql database dump",
        "pg_dump",
        "set statement_timeout",
        "lock tables",
    ];
    if DUMP_MARKERS.iter().any(|m| head.contains(m)) {
        return true;
    }
    let insert_lines = head
        .lines()
        .filter(|l| l.trim_start().starts_with("insert into"))
        .count();
    insert_lines >= 3 || head.trim_start().starts_with("insert into")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mime_detection() {
        assert_eq!(detect_mime_type(Path::new("doc.pdf")), "application/pdf");
        assert_eq!(detect_mime_type(Path::new("pic.png")), "image/png");
        assert_eq!(detect_mime_type(Path::new("audio.wav")), "audio/wav");
        assert_eq!(detect_mime_type(Path::new("movie.mp4")), "video/mp4");
    }

    #[test]
    fn test_ignored_rules() {
        assert!(is_ignored(Path::new("node_modules")));
        assert!(is_ignored(Path::new(".git")));
        assert!(!is_ignored(Path::new("src")));
    }
}
