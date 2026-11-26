use crate::document_parser::ParsedPage;
use crate::error::PipelineError;
use std::path::Path;

pub fn count_pdf_pages_from_file(path: &Path) -> Option<u32> {
    let bytes = std::fs::read(path).ok()?;
    count_pdf_pages_from_bytes(&bytes)
}

pub fn count_pdf_pages_from_bytes(bytes: &[u8]) -> Option<u32> {
    let tree_count = extract_pages_tree_count(bytes);
    let marker_count = u32::try_from(find_real_pdf_page_offsets(bytes).len()).unwrap_or(u32::MAX);
    match (tree_count, marker_count) {
        (Some(c), _) if c > 0 => Some(c),
        (_, m) if m > 0 => Some(m),
        _ => None,
    }
}

pub fn parse_pdf_bytes(bytes: &[u8]) -> Result<Vec<ParsedPage>, PipelineError> {
    let content = String::from_utf8_lossy(bytes);
    let offsets = find_real_pdf_page_offsets(bytes);
    let real_total = count_pdf_pages_from_bytes(bytes).unwrap_or(1).max(1) as usize;
    if offsets.is_empty() {
        return Ok(vec![ParsedPage {
            page_number: Some(1),
            text: extract_pdf_stream_text(&content),
        }]);
    }
    let capped = offsets.len().min(real_total);
    let mut pages = Vec::with_capacity(capped);
    for (idx, start) in offsets.iter().take(capped).enumerate() {
        let end = offsets.get(idx + 1).copied().unwrap_or(bytes.len()).min(bytes.len());
        let slice = String::from_utf8_lossy(&bytes[*start..end]);
        pages.push(ParsedPage {
            page_number: Some((idx + 1) as u32),
            text: extract_pdf_stream_text(&slice),
        });
    }
    Ok(pages)
}

pub fn find_real_pdf_page_offsets(bytes: &[u8]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut i = 0;
    while i + 10 <= bytes.len() {
        if bytes[i..].starts_with(b"/Type") {
            let mut j = i + 5;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                j += 1;
            }
            if bytes[j..].starts_with(b"/Page") {
                let after = bytes.get(j + 5).copied().unwrap_or(b' ');
                // Exclude /Type /Pages, /Type /PageLabel, /Type /PageMode, etc.
                if !after.is_ascii_alphanumeric() && after != b'_' {
                    offsets.push(i);
                    i = j + 5;
                    continue;
                }
            }
        }
        i += 1;
    }
    offsets
}

fn extract_pages_tree_count(bytes: &[u8]) -> Option<u32> {
    let mut max_count = 0u32;
    let mut i = 0;
    while i + 11 <= bytes.len() {
        if bytes[i..].starts_with(b"/Type") {
            let mut j = i + 5;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                j += 1;
            }
            if bytes[j..].starts_with(b"/Pages") {
                let end = (j + 512).min(bytes.len());
                if let Some(c) = find_count_token(&bytes[j..end]) {
                    max_count = max_count.max(c);
                }
            }
        }
        i += 1;
    }
    (max_count > 0).then_some(max_count)
}

fn find_count_token(window: &[u8]) -> Option<u32> {
    for idx in 0..window.len().saturating_sub(7) {
        if window[idx..].starts_with(b"/Count") {
            let mut k = idx + 6;
            while k < window.len() && matches!(window[k], b' ' | b'\t' | b'\r' | b'\n') {
                k += 1;
            }
            let start = k;
            while k < window.len() && window[k].is_ascii_digit() {
                k += 1;
            }
            if k > start {
                if let Ok(s) = std::str::from_utf8(&window[start..k]) {
                    if let Ok(n) = s.parse::<u32>() {
                        return Some(n);
                    }
                }
            }
        }
    }
    None
}

pub(crate) fn extract_pdf_stream_text(stream: &str) -> String {
    let mut extracted = Vec::new();
    let mut inside_paren = false;
    let mut current = String::new();
    for ch in stream.chars() {
        if ch == '(' && !inside_paren {
            inside_paren = true;
            current.clear();
        } else if ch == ')' && inside_paren {
            inside_paren = false;
            if current.len() > 1 && is_clean_pdf_text(&current) {
                extracted.push(current.clone());
            }
        } else if inside_paren && current.len() < 4096 {
            current.push(ch);
        }
    }
    if extracted.is_empty() {
        stream
            .lines()
            .filter(|l| !l.starts_with('/') && !l.starts_with('%') && l.len() > 3 && is_clean_pdf_text(l))
            .take(20)
            .collect::<Vec<&str>>()
            .join(" ")
    } else {
        extracted.join(" ")
    }
}

fn is_clean_pdf_text(s: &str) -> bool {
    !s.contains('\u{FFFD}')
        && s.bytes().filter(|b| (0x20..0x7F).contains(b)).count() * 4 >= s.len() * 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_pages_tree_from_page_offsets_and_reads_count() {
        let fake_pdf = b"%PDF-1.4\n2 0 obj << /Type /Pages /Count 1 /Kids [3 0 R] >> endobj\n3 0 obj << /Type /Page /Contents 4 0 R >> (Resume Page One) endobj\n";
        assert_eq!(count_pdf_pages_from_bytes(fake_pdf), Some(1));
        assert_eq!(find_real_pdf_page_offsets(fake_pdf).len(), 1);
        let parsed = parse_pdf_bytes(fake_pdf).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].page_number, Some(1));
        assert!(parsed[0].text.contains("Resume Page One"));
    }
}
