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
    let flate_streams = crate::pdf_flate::extract_flate_streams_list(bytes);

    if offsets.is_empty() {
        let plain = extract_pdf_stream_text(&content);
        let flate = flate_streams.join(" ");
        let text = match (plain.trim().is_empty(), flate.trim().is_empty()) {
            (false, false) => format!("{flate} {plain}"),
            (true, false) => flate,
            _ => plain,
        };
        return Ok(vec![ParsedPage { page_number: Some(1), text }]);
    }

    let capped = offsets.len().min(real_total);
    let mut pages = Vec::with_capacity(capped);
    for (idx, start) in offsets.iter().take(capped).enumerate() {
        let end = offsets.get(idx + 1).copied().unwrap_or(bytes.len()).min(bytes.len());
        let slice = String::from_utf8_lossy(&bytes[*start..end]);
        let mut page_text = extract_pdf_stream_text(&slice);
        if let Some(flate_page) = flate_streams.get(idx) {
            if !flate_page.trim().is_empty() {
                page_text = if page_text.trim().is_empty() {
                    flate_page.clone()
                } else {
                    format!("{flate_page} {page_text}")
                };
            }
        }
        pages.push(ParsedPage {
            page_number: Some((idx + 1) as u32),
            text: page_text,
        });
    }

    if flate_streams.len() > capped {
        let extra = flate_streams[capped..].join(" ");
        if let Some(first) = pages.first_mut() {
            first.text = if first.text.trim().is_empty() { extra } else { format!("{} {extra}", first.text) };
        }
    } else if pages.first().is_some_and(|p| p.text.trim().len() < 32) && !flate_streams.is_empty() {
        let all_flate = flate_streams.join(" ");
        if let Some(first) = pages.first_mut() {
            if !first.text.contains(&all_flate) {
                first.text = if first.text.trim().is_empty() { all_flate } else { format!("{all_flate} {}", first.text) };
            }
        }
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

pub fn is_raw_pdf_syntax(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    if low.contains("endobj")
        || low.contains("endstream")
        || low.contains("/flatedecode")
        || low.contains("/objstm")
        || low.contains("startxref")
    {
        return true;
    }
    has_numbered_pdf_obj_marker(&low)
}

fn has_numbered_pdf_obj_marker(low: &str) -> bool {
    let tokens: Vec<&str> = low.split_whitespace().collect();
    tokens.windows(3).any(|w| {
        !w[0].is_empty()
            && !w[1].is_empty()
            && w[0].bytes().all(|b| b.is_ascii_digit())
            && w[1].bytes().all(|b| b.is_ascii_digit())
            && w[2].starts_with("obj")
    })
}

pub fn sanitize_pdf_excerpt(raw: &str) -> Option<String> {
    let cleaned = crate::pdf_text_clean::clean_pdf_metadata_noise(raw);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || is_raw_pdf_syntax(trimmed) {
        return None;
    }
    Some(trimmed.to_string())
}

pub(crate) fn extract_pdf_stream_text(stream: &str) -> String {
    let mut extracted = Vec::new();
    let (mut inside, mut escaped, mut current) = (false, false, String::new());
    for ch in stream.chars() {
        if escaped {
            if inside && current.len() < 4096 { current.push(ch); }
            escaped = false;
            continue;
        }
        if ch == '\\' { escaped = true; continue; }
        if ch == '(' && !inside { inside = true; current.clear(); }
        else if ch == ')' && inside {
            inside = false;
            let cleaned = crate::pdf_text_clean::clean_pdf_metadata_noise(&current);
            if cleaned.len() > 1 && is_clean_pdf_text(&cleaned) && !is_raw_pdf_syntax(&cleaned) {
                extracted.push(cleaned);
            }
        } else if inside && current.len() < 4096 { current.push(ch); }
    }
    crate::pdf_text_clean::clean_pdf_metadata_noise(&extracted.join(" "))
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

    #[test]
    fn rejects_raw_pdf_syntax_and_flate_stream_fallback() {
        let flate_pdf = b"%PDF-1.4\n11 0 obj\n<< /Length 20 /Filter /FlateDecode >>\nstream\nrawbytes\nendstream\nendobj\n";
        let parsed = parse_pdf_bytes(flate_pdf).unwrap();
        assert!(parsed[0].text.is_empty());
        assert!(is_raw_pdf_syntax("endobj 11 0 obj << /Filter /FlateDecode >>"));
        assert!(sanitize_pdf_excerpt("endobj 11 0 obj").is_none());
        assert_eq!(sanitize_pdf_excerpt("Cloud DevOps Engineer").as_deref(), Some("Cloud DevOps Engineer"));
    }
}
