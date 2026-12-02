use crate::rag_formatter::{normalize_whitespace, strip_markup_and_control};

/// Detects pre-filter binary/corrupt chunks containing replacement chars or high control noise.
pub fn is_corrupt_or_binary_text(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    if text.contains('\u{FFFD}') || text.contains('\0') || crate::pdf_parser::is_raw_pdf_syntax(text) {
        return true;
    }
    let mut total = 0usize;
    let mut bad = 0usize;
    for ch in text.chars().take(512) {
        total += 1;
        if (ch.is_control() && !ch.is_whitespace()) || (!ch.is_ascii() && ch as u32 > 0x2FFF) {
            bad += 1;
        }
    }
    total >= 16 && (bad * 100 / total) > 15
}

/// Extracts a clean, word-aligned snippet centered around the earliest matching query keyword.
pub fn extract_readable_snippet(raw: &str, query: &str, max_chars: usize) -> String {
    if is_corrupt_or_binary_text(raw) {
        return String::new();
    }
    let stripped = strip_markup_and_control(raw);
    let cleaned = normalize_whitespace(&stripped);
    if cleaned.is_empty() || max_chars == 0 {
        return cleaned;
    }

    let chars: Vec<char> = cleaned.chars().collect();
    if chars.len() <= max_chars {
        return cleaned;
    }

    let lower = cleaned.to_ascii_lowercase();
    let hit_byte = find_earliest_keyword_byte(&lower, query).unwrap_or(0);
    let hit_char = cleaned[..hit_byte].chars().count();

    let lead = max_chars / 3;
    let mut start = hit_char.saturating_sub(lead);
    if start + max_chars > chars.len() {
        start = chars.len().saturating_sub(max_chars);
    }
    while start > 0 && start < chars.len() && !chars[start - 1].is_whitespace() {
        start += 1;
        if start >= hit_char || start >= chars.len() {
            start = hit_char.saturating_sub(lead);
            break;
        }
    }

    let mut end = (start + max_chars).min(chars.len());
    while end < chars.len() && end > start + 24 && !chars[end].is_whitespace() {
        end -= 1;
    }

    let slice: String = chars[start..end].iter().collect();
    let trimmed = slice.trim();
    let mut out = String::new();
    if start > 0 {
        out.push_str("...");
    }
    out.push_str(trimmed);
    if end < chars.len() {
        out.push_str("...");
    }
    out
}

fn find_earliest_keyword_byte(lower_text: &str, query: &str) -> Option<usize> {
    let mut best: Option<usize> = None;
    for raw_word in query.split_whitespace() {
        let w: String = raw_word
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if w.len() < 2 {
            continue;
        }
        if let Some(pos) = lower_text.find(&w) {
            best = Some(best.map_or(pos, |prev| prev.min(pos)));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_readable_snippet_word_aligned_and_clean() {
        let raw = "Header block with unrelated words. ".repeat(8)
            + "Q3 revenue growth reached 42% in enterprise accounts. "
            + &"Trailing detail section ".repeat(8);
        let snippet = extract_readable_snippet(&raw, "revenue growth", 120);
        assert!(snippet.contains("revenue growth"));
        assert!(snippet.chars().count() <= 130);
    }

    #[test]
    fn test_rejects_binary_pdf_garbage() {
        let garbage = "fw\x1d\u{FFFD}16 %\x18i&vX";
        assert!(is_corrupt_or_binary_text(garbage));
        assert!(extract_readable_snippet(garbage, "fw", 120).is_empty());
    }
}
