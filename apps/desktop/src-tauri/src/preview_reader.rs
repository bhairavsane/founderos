use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

pub const PREVIEW_MAX_BYTES: usize = 32 * 1024;
const PREVIEW_SCAN_LIMIT_BYTES: usize = 512 * 1024;
const PREVIEW_CONTEXT_RADIUS: usize = 40;
const MAX_LINE_CHARS: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BoundedPreviewLine { pub line_number: usize, pub text: String, pub is_match: bool }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BoundedPreviewResult {
    pub exists: bool, pub is_binary: bool, pub is_pdf: bool,
    pub total_lines: usize, pub start_line: usize, pub match_line: Option<usize>,
    pub truncated: bool, pub page: Option<u32>, pub total_pages: Option<u32>,
    pub excerpt_text: Option<String>, pub lines: Vec<BoundedPreviewLine>, pub error: Option<String>,
}

pub fn is_pdf_path(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false)
}

fn find_match_line_index(lines: &[String], query: Option<&str>, snippet: Option<&str>) -> Option<usize> {
    let q_terms: Vec<String> = query
        .unwrap_or("")
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric() && c != '_').to_lowercase())
        .filter(|t| t.len() >= 2)
        .collect();
    let needle = snippet
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .find(|l| l.len() >= 6)
        .map(|s| s.chars().take(48).collect::<String>().to_lowercase());

    if let Some(ref snip) = needle {
        if let Some(idx) = lines.iter().position(|l| l.to_lowercase().contains(snip)) {
            return Some(idx);
        }
    }
    if q_terms.is_empty() {
        return None;
    }
    lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let low = line.to_lowercase();
            let hits = q_terms.iter().filter(|t| low.contains(t.as_str())).count();
            (hits > 0).then_some((i, hits))
        })
        .max_by_key(|&(_, hits)| hits)
        .map(|(i, _)| i)
}

fn is_non_utf8_or_nul(sample: &[u8]) -> bool {
    if sample.contains(&0) {
        return true;
    }
    match std::str::from_utf8(sample) {
        Ok(_) => false,
        Err(e) => e.error_len().is_some(),
    }
}

fn read_text_lines_bounded(path: &Path) -> Result<(Vec<String>, usize), String> {
    let mut file = File::open(path).map_err(|_| "Unable to read file".to_string())?;
    let file_len = file.metadata().map(|m| m.len() as usize).unwrap_or(0);
    let mut head = [0u8; 4096];
    let n = file.read(&mut head).unwrap_or(0);
    if is_non_utf8_or_nul(&head[..n]) {
        return Err("BINARY".to_string());
    }
    drop(file);

    let reopen = File::open(path).map_err(|_| "Unable to open file".to_string())?;
    let mut reader = BufReader::new(reopen.take(PREVIEW_SCAN_LIMIT_BYTES as u64));
    let (mut raw_lines, mut buf) = (Vec::new(), Vec::new());
    loop {
        buf.clear();
        let read = reader.read_until(b'\n', &mut buf).unwrap_or(0);
        if read == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&buf)
            .trim_end_matches(['\r', '\n'])
            .chars()
            .take(MAX_LINE_CHARS)
            .collect();
        raw_lines.push(line);
    }
    Ok((raw_lines, file_len))
}

fn slice_window_lines(
    raw_lines: &[String],
    match_idx: Option<usize>,
    file_len: usize,
) -> (Vec<BoundedPreviewLine>, usize, bool) {
    let total = raw_lines.len();
    let center = match_idx.unwrap_or(0);
    let start = center.saturating_sub(PREVIEW_CONTEXT_RADIUS);
    let end = (center + PREVIEW_CONTEXT_RADIUS + 1).min(total);
    let (mut out, mut emitted) = (Vec::new(), 0usize);
    for (idx, text) in raw_lines.iter().enumerate().take(end).skip(start) {
        if emitted + text.len() > PREVIEW_MAX_BYTES && !out.is_empty() {
            break;
        }
        emitted += text.len();
        out.push(BoundedPreviewLine {
            line_number: idx + 1,
            text: text.clone(),
            is_match: match_idx == Some(idx),
        });
    }
    let truncated =
        file_len > PREVIEW_SCAN_LIMIT_BYTES || start > 0 || start + out.len() < total;
    (out, start, truncated)
}

fn make_error_preview(exists: bool, is_pdf: bool, is_binary: bool, msg: Option<String>) -> BoundedPreviewResult {
    BoundedPreviewResult { exists, is_pdf, is_binary, error: msg, ..Default::default() }
}

pub fn extract_bounded_file_preview(path: &Path, query: Option<&str>, snippet: Option<&str>) -> BoundedPreviewResult {
    let is_pdf = is_pdf_path(path);
    if !path.exists() {
        return make_error_preview(false, is_pdf, false, Some("File not found on disk".to_string()));
    }
    if is_pdf {
        return make_error_preview(true, true, true, None);
    }
    match read_text_lines_bounded(path) {
        Err(code) if code == "BINARY" => make_error_preview(true, is_pdf, true, None),
        Err(err) => make_error_preview(true, is_pdf, false, Some(err)),
        Ok((raw_lines, file_len)) => {
            let total_lines = raw_lines.len();
            let match_idx = find_match_line_index(&raw_lines, query, snippet);
            let (lines, start, truncated) = slice_window_lines(&raw_lines, match_idx, file_len);
            BoundedPreviewResult {
                exists: true,
                is_pdf,
                total_lines,
                start_line: start + 1,
                match_line: match_idx.map(|i| i + 1),
                truncated,
                lines,
                ..Default::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_preview_caps_output_to_32kb_and_centers_match() {
        let dir = std::env::temp_dir().join(format!("founderos_prev_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("big.rs");
        let content: String = (1..=300)
            .map(|i| if i == 150 { "let needle_target = 42;\n".into() } else { format!("// filler {i} {}\n", "x".repeat(200)) })
            .collect();
        std::fs::write(&file, content).unwrap();
        let res = extract_bounded_file_preview(&file, Some("needle_target"), None);
        let bytes: usize = res.lines.iter().map(|l| l.text.len()).sum();
        assert!(res.exists && !res.is_binary && res.truncated && res.match_line == Some(150));
        assert!(bytes <= PREVIEW_MAX_BYTES && res.lines.len() <= 81);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bounded_preview_detects_binary_non_utf8_and_missing_file() {
        let missing = extract_bounded_file_preview(Path::new("missing_xyz_99.txt"), None, None);
        assert!(!missing.exists && missing.error.is_some());
        let dir = std::env::temp_dir().join(format!("founderos_bin_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("blob.bin");
        std::fs::write(&bin, [0xFFu8, 0xFE, 0x80, 0x90]).unwrap();
        let res = extract_bounded_file_preview(&bin, None, None);
        assert!(res.exists && res.is_binary && res.lines.is_empty());
        let utf8 = dir.join("emoji.txt");
        std::fs::write(&utf8, format!("{}match", "🦀".repeat(50))).unwrap();
        let ok = extract_bounded_file_preview(&utf8, Some("match"), None);
        assert!(ok.exists && !ok.is_binary && ok.lines.len() == 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
