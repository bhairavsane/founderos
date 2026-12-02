use crate::document_parser::ParsedPage;
use crate::error::PipelineError;
use crate::zip_office::read_zip_entries;
use std::collections::HashSet;

const FIGMA_NOISE_TOKENS: &[&str] = &[
    "RECTANGLE", "VECTOR", "ELLIPSE", "FRAME", "GROUP", "INSTANCE", "COMPONENT",
    "SOLID", "NORMAL", "PASS_THROUGH", "SCALE", "MIN", "MAX", "CENTER", "STRETCH",
    "NONE", "ROUND", "MITER", "INSIDE", "OUTSIDE", "HORIZONTAL", "VERTICAL",
];

pub(crate) fn extract_iwork_pages(bytes: &[u8]) -> Result<Vec<ParsedPage>, PipelineError> {
    let entries = read_zip_entries(bytes, |n| {
        n.eq_ignore_ascii_case("QuickLook/Preview.pdf") || n.ends_with(".iwa")
    })?;
    if let Some((_, pdf_bytes)) = entries.iter().find(|(n, _)| n.eq_ignore_ascii_case("QuickLook/Preview.pdf")) {
        if let Ok(pages) = crate::pdf_parser::parse_pdf_bytes(pdf_bytes) {
            if pages.iter().any(|p| !p.text.trim().is_empty()) {
                return Ok(pages);
            }
        }
    }
    let mut runs = Vec::new();
    let mut seen = HashSet::new();
    for (_, raw) in &entries {
        collect_printable_runs(raw, &mut runs, &mut seen);
    }
    Ok(vec![ParsedPage { page_number: Some(1), text: runs.join("\n") }])
}

pub(crate) fn extract_fig_pages(bytes: &[u8]) -> Result<Vec<ParsedPage>, PipelineError> {
    let entries = read_zip_entries(bytes, |n| {
        n.eq_ignore_ascii_case("meta.json") || n.ends_with(".fig") || n.ends_with(".kiwi")
    })?;
    let mut sections = Vec::new();
    if let Some((_, meta_raw)) = entries.iter().find(|(n, _)| n.eq_ignore_ascii_case("meta.json")) {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(meta_raw) {
            if let Some(name) = v.get("file_name").and_then(|s| s.as_str()) {
                sections.push(format!("# Figma File: {name}"));
            }
        }
    }
    let mut runs = Vec::new();
    let mut seen = HashSet::new();
    for (name, raw) in &entries {
        if !name.eq_ignore_ascii_case("meta.json") {
            collect_printable_runs(raw, &mut runs, &mut seen);
        }
    }
    if !runs.is_empty() {
        sections.push(runs.join("\n"));
    }
    Ok(vec![ParsedPage { page_number: Some(1), text: sections.join("\n\n") }])
}

fn collect_printable_runs(raw: &[u8], out: &mut Vec<String>, seen: &mut HashSet<String>) {
    let mut cur = Vec::new();
    for &b in raw {
        if (0x20..=0x7E).contains(&b) {
            cur.push(b);
        } else {
            flush_run(&mut cur, out, seen);
        }
    }
    flush_run(&mut cur, out, seen);
}

fn flush_run(cur: &mut Vec<u8>, out: &mut Vec<String>, seen: &mut HashSet<String>) {
    if cur.len() < 4 {
        cur.clear();
        return;
    }
    let s = String::from_utf8_lossy(cur).trim().to_string();
    cur.clear();
    let alpha_count = s.chars().filter(|c| c.is_ascii_alphabetic()).count();
    let is_noise = FIGMA_NOISE_TOKENS.contains(&s.as_str()) || s.starts_with("IEND");
    if s.len() >= 4 && alpha_count >= 2 && !is_noise && seen.insert(s.clone()) {
        out.push(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip_office::tests::build_test_zip;

    #[test]
    fn extracts_fig_metadata_and_canvas_strings_filtering_enum_noise() {
        let meta = br#"{"file_name":"Onboarding Flow v2","exported_at":"2026-11-01"}"#;
        let canvas = b"\x00\x01RECTANGLE\x00\x0eSign up with SSO\x00\x02PASS_THROUGH\x00\x16Zero Cloud Latency <10ms\x00";
        let fig = build_test_zip(&[("meta.json", meta), ("canvas.fig", canvas)]);
        let pages = extract_fig_pages(&fig).unwrap();
        assert!(pages[0].text.contains("# Figma File: Onboarding Flow v2"));
        assert!(pages[0].text.contains("Sign up with SSO"));
        assert!(pages[0].text.contains("Zero Cloud Latency <10ms"));
        assert!(!pages[0].text.contains("RECTANGLE"));
        assert!(!pages[0].text.contains("PASS_THROUGH"));
    }

    #[test]
    fn extracts_iwork_quicklook_preview_pdf() {
        let fake_pdf = b"%PDF-1.4\n1 0 obj\n<< /Length 44 >>\nstream\nBT /F1 12 Tf (Series A Keynote Pitch) Tj ET\nendstream\nendobj\n%%EOF";
        let key = build_test_zip(&[("QuickLook/Preview.pdf", fake_pdf)]);
        let pages = extract_iwork_pages(&key).unwrap();
        assert!(!pages.is_empty());
        assert!(pages.iter().any(|p| p.text.contains("Series A Keynote Pitch")));
    }
}
