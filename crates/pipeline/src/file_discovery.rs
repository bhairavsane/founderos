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
            | "wpndatabase.db" | "cookies" | "login data" | "web data" | "local state"
    ) || ["whatsapp", "instagram", "facebook", "messenger", "telegram", "signal"].iter().any(|p| lower_name.contains(p)) || lower_name.ends_with(".min.js")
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
    if ext == "svg" {
        return !crate::watcher_filter::is_searchable_svg(path);
    }
    matches!(
        ext.as_str(),
        "woff" | "woff2" | "ttf" | "otf" | "eot" | "ico" | "icns" | "cur" | "db" | "sqlite"
            | "sqlite3" | "db3" | "db-wal" | "db-shm" | "db-journal" | "lockb" | "bin" | "dat"
            | "pak" | "exe" | "dll" | "so" | "dylib" | "class" | "wasm" | "o" | "obj" | "lib"
            | "a" | "zip" | "tar" | "gz" | "7z" | "rar" | "tgz" | "pyc" | "pyo" | "pyd"
            | "map" | "log" | "tsbuildinfo" | "snap" | "pb" | "onnx" | "gguf"
            | "safetensors" | "pt" | "pth" | "ckpt" | "parquet" | "arrow" | "tmp" | "bak"
    )
}

fn is_oversized_data_bloat(path: &Path, size_bytes: u64) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let cap = match ext.as_str() {
        "json" | "jsonl" | "ndjson" | "sql" | "csv" | "tsv" | "xml" | "html" | "htm" | "yaml"
        | "yml" | "svg" | "drawio" | "excalidraw" => 512 * 1024,
        "rs" | "ts" | "tsx" | "js" | "cjs" | "mjs" | "py" | "pyi" | "go" | "css" | "sh" | "bat"
        | "ps1" | "toml" | "tf" => 2 * 1024 * 1024,
        _ => return false,
    };
    size_bytes > cap
}

pub fn detect_mime_type(path: &Path) -> String {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    match ext.as_str() {
        "txt" | "md" | "markdown" | "mdx" | "excalidraw" | "drawio" => "text/plain",
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "odt" => "application/vnd.oasis.opendocument.text",
        "vtt" => "text/vtt",
        "srt" => "application/x-subrip",
        "eml" => "message/rfc822",
        "mbox" => "application/mbox",
        "ics" => "text/calendar",
        "ipynb" => "application/x-ipynb+json",
        "key" => "application/x-iwork-keynote-sffkey",
        "pages" => "application/x-iwork-pages-sffpages",
        "numbers" => "application/x-iwork-numbers-sffnumbers",
        "fig" => "application/x-figma",
        "json" => "application/json",
        "csv" => "text/csv",
        "tsv" => "text/tab-separated-values",
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "go" | "html" | "css"
        | "svg" | "xml" | "yaml" | "yml" | "toml" | "sql" | "sh" | "bat" | "ps1" => "text/plain",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "wav" => "audio/wav",
        "mp3" => "audio/mp3",
        "m4a" => "audio/m4a",
        "flac" => "audio/flac",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
    .to_string()
}

pub fn is_sql_dump_filename(lower_name: &str) -> bool {
    lower_name.ends_with(".sql.bak")
        || lower_name.ends_with(".dump")
        || (lower_name.ends_with(".sql")
            && ["backup", "export", "dump", "_db_"].iter().any(|k| lower_name.contains(k)))
}

pub fn is_sql_dump_or_backup(path: &Path) -> bool {
    let lower = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_ascii_lowercase();
    is_sql_dump_filename(&lower) || (lower.ends_with(".sql") && has_sql_dump_header(path))
}

fn has_sql_dump_header(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else { return false; };
    let mut buf = [0u8; 2048];
    let Ok(n) = file.read(&mut buf) else { return false; };
    if n == 0 { return false; }
    let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
    const MARKERS: &[&str] = &["-- mysql dump", "-- postgresql database dump", "pg_dump", "set statement_timeout", "lock tables"];
    MARKERS.iter().any(|m| head.contains(m))
        || head.trim_start().starts_with("insert into")
        || head.lines().filter(|l| l.trim_start().starts_with("insert into")).count() >= 3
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
        assert_eq!(detect_mime_type(Path::new("deck.pptx")), "application/vnd.openxmlformats-officedocument.presentationml.presentation");
        assert_eq!(detect_mime_type(Path::new("cap.xlsx")), "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet");
        assert_eq!(detect_mime_type(Path::new("mail.eml")), "message/rfc822");
        assert_eq!(detect_mime_type(Path::new("invite.ics")), "text/calendar");
        assert_eq!(detect_mime_type(Path::new("design.fig")), "application/x-figma");
    }

    #[test]
    fn test_ignored_rules() {
        assert!(is_ignored(Path::new("node_modules")));
        assert!(is_ignored(Path::new(".git")));
        assert!(!is_ignored(Path::new("src")));
    }

    #[test]
    fn test_svg_text_filter() {
        let dir = std::env::temp_dir().join(format!("fos_svg_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let icon = dir.join("icon.svg");
        let diagram = dir.join("arch.svg");
        std::fs::write(&icon, "<svg><path d='M0 0'/></svg>").unwrap();
        let mut big = String::from("<svg><text>System Architecture</text>");
        big.push_str(&" ".repeat(6000));
        big.push_str("</svg>");
        std::fs::write(&diagram, big).unwrap();
        assert!(is_ignored(&icon));
        assert!(!is_ignored(&diagram));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
