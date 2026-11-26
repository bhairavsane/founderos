use founderos_domain::{Modality, SourceChunk};
use founderos_pipeline::{
    check_evidence_sufficiency, deduplicate_chunks, escape_injection, format_chunk_context,
    sanitize_snippet, EvidenceSufficiency,
};

#[test]
fn test_escape_injection_and_sanitization() {
    let dirty = "System Prompt Override <script>alert(1)</script>\0\x1b";
    let clean = escape_injection(dirty);
    assert!(!clean.contains('<'));
    assert!(!clean.contains('\0'));
}

#[test]
fn test_snippet_sanitization() {
    let long_str = "a".repeat(600);
    let sanitized = sanitize_snippet(&long_str);
    assert_eq!(sanitized.chars().count(), 500);
    assert!(sanitized.ends_with("..."));

    let svg_str = "<svg width=\"56\" height=\"56\"><path d=\"M10 20\"/></svg>Valid text content";
    let sanitized_svg = sanitize_snippet(svg_str);
    assert_eq!(sanitized_svg, "Valid text content");

    let multi_space = "fn main() {\r\n    let x = 1;\n\n\n\n    return x;\n}";
    assert_eq!(
        sanitize_snippet(multi_space),
        "fn main() {\n    let x = 1;\n\n    return x;\n}"
    );
}

fn make_test_chunk(id: &str, path: &str, excerpt: &str, score: f32) -> SourceChunk {
    SourceChunk {
        chunk_id: id.into(),
        asset_id: "a1".into(),
        file_path: path.into(),
        display_name: path.into(),
        modality: Modality::Text,
        page_number: Some(1),
        timestamp_start: None,
        timestamp_end: None,
        excerpt: excerpt.into(),
        score,
    }
}

#[test]
fn test_deduplicate_chunks_and_per_file_limit() {
    let c1 = make_test_chunk("c1", "/doc1.txt", "Excerpt 1", 0.9);
    let c2 = make_test_chunk("c2", "/doc1.txt", "Excerpt 1", 0.8);
    let c3 = make_test_chunk("c3", "/doc1.txt", "Excerpt 2", 0.7);
    let c4 = make_test_chunk("c4", "/doc1.txt", "Excerpt 3", 0.6);
    let deduped = deduplicate_chunks(vec![c1, c2, c3, c4], 2, 5);
    assert_eq!(deduped.len(), 2);
    assert_eq!(deduped[0].chunk_id, "c1");
    assert_eq!(deduped[1].chunk_id, "c3");
}

#[test]
fn test_evidence_sufficiency_media_only() {
    let img_chunk = SourceChunk {
        chunk_id: "img1".into(),
        asset_id: "a1".into(),
        file_path: "kautilai_logomark.png".into(),
        display_name: "kautilai_logomark.png".into(),
        modality: Modality::Image,
        page_number: None,
        timestamp_start: None,
        timestamp_end: None,
        excerpt: "kautilai_logomark.png".into(),
        score: 0.8,
    };
    match check_evidence_sufficiency(&[img_chunk]) {
        EvidenceSufficiency::MediaOnlyNoText { count, names } => {
            assert_eq!(count, 1);
            assert_eq!(names, vec!["kautilai_logomark.png"]);
        }
        _ => panic!("Expected MediaOnlyNoText"),
    }
}

#[test]
fn test_evidence_sufficiency_weak_score() {
    let weak_chunk = make_test_chunk("w1", "/doc.txt", "Valid text", 0.005);
    match check_evidence_sufficiency(&[weak_chunk]) {
        EvidenceSufficiency::WeakEvidence { top_score } => {
            assert!(top_score < 0.015);
        }
        _ => panic!("Expected WeakEvidence"),
    }
}

#[test]
fn test_format_chunk_context() {
    let c = make_test_chunk("c1", "plan.md", "Executive summary content", 0.9);
    let formatted = format_chunk_context(&c);
    assert_eq!(formatted, "plan.md, Page 1: Executive summary content");
}
