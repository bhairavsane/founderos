use founderos_domain::{Citation, CitationType};
use founderos_runtime::OllamaChatAdapter;
use uuid::Uuid;

#[test]
fn test_multimodal_heuristic_detection() {
    assert!(OllamaChatAdapter::check_multimodal_heuristic(
        "llava:latest"
    ));
    assert!(OllamaChatAdapter::check_multimodal_heuristic(
        "llama3.2-vision:11b"
    ));
    assert!(OllamaChatAdapter::check_multimodal_heuristic(
        "minicpm-v:8b"
    ));
    assert!(!OllamaChatAdapter::check_multimodal_heuristic("qwen2.5:7b"));
    assert!(!OllamaChatAdapter::check_multimodal_heuristic("llama3:8b"));
}

#[test]
fn test_citation_native_vs_derived() {
    let native_cite = Citation {
        asset_id: Uuid::new_v4(),
        file_path: "/data/mockup.png".to_string(),
        file_name: "mockup.png".to_string(),
        citation_type: CitationType::Native,
        evidence_detail: "Direct 768-d vision embedding match".to_string(),
        page_number: None,
        timestamp_start: None,
        timestamp_end: None,
    };
    let derived_cite = Citation {
        asset_id: Uuid::new_v4(),
        file_path: "/data/meeting.wav".to_string(),
        file_name: "meeting.wav".to_string(),
        citation_type: CitationType::Derived,
        evidence_detail: "Whisper STT token index".to_string(),
        page_number: None,
        timestamp_start: Some(120.0),
        timestamp_end: Some(150.0),
    };

    let f1 = native_cite.format_citation();
    let f2 = derived_cite.format_citation();

    assert!(f1.contains("Type: Native"));
    assert!(f2.contains("Type: Derived"));
    assert!(f2.contains("02:00 - 02:30"));
}

#[test]
fn test_clean_model_answer_defensive_post_processing() {
    let dirty = "Here is the answer based on records [1].\n\n### Sources & Evidence:\n- [Source: fts.rs (Page 1) | Type: Derived | Evidence: test code]";
    let cleaned = founderos_runtime::chat_adapter::clean_model_answer(dirty);
    assert_eq!(cleaned, "Here is the answer based on records [1].");
    assert!(!cleaned.contains("### Sources"));
    assert!(!cleaned.contains("[Source:"));

    let dirty_lines = "FounderOS, a private company intelligence assistant, provides evidence-based responses.\n[Evidence 1]: notes.txt\nActual answer text [2].\n[Source: foo.txt | Type: Native]";
    let cleaned_lines = founderos_runtime::chat_adapter::clean_model_answer(dirty_lines);
    assert_eq!(cleaned_lines, "Actual answer text [2].");
}

#[test]
fn test_dev_prompt_dump_tacitly_and_kautilai() {
    let tacitly_chunks = vec![
        "fts.rs, Page 1: seen.insert(item.1); combined.push(item);".to_string(),
        "fts_precision_test.rs, Page 1: // 1. Ingest an irrelevant schema file".to_string(),
    ];
    let tacitly_prompt = OllamaChatAdapter::build_prompt("tacitly", &tacitly_chunks);
    assert!(tacitly_prompt.contains("Question: tacitly"));
    assert!(tacitly_prompt.contains("[1] fts.rs, Page 1:"));

    let kautilai_chunks = vec![
        "kautilai_logomark.png: kautilai_logomark.png".to_string(),
        "kautilai_logomark.svg, Page 1: <svg width=\"56\" height=\"56\"".to_string(),
    ];
    let kautilai_prompt =
        OllamaChatAdapter::build_prompt("kautilai ai interviewer", &kautilai_chunks);
    assert!(kautilai_prompt.contains("Question: kautilai ai interviewer"));
    assert!(kautilai_prompt.contains("[1] kautilai_logomark.png"));

    if std::env::var("FOUNDEROS_DUMP_PROMPT").as_deref() == Ok("1") {
        eprintln!("[DEV_PROMPT_DUMP query=\"tacitly\"]\n{tacitly_prompt}\n[/DEV_PROMPT_DUMP]");
        eprintln!("[DEV_PROMPT_DUMP query=\"kautilai ai interviewer\"]\n{kautilai_prompt}\n[/DEV_PROMPT_DUMP]");
    }
}

#[test]
fn test_strips_think_blocks_from_reasoning_models() {
    let raw = "<think>Let me analyze the context carefully...</think>\n\nRevenue grew 25% YoY [1].\n\nSources:\n[Source: q3.pdf]";
    let cleaned = founderos_runtime::chat_adapter::clean_model_answer(raw);
    assert_eq!(cleaned, "Revenue grew 25% YoY [1].");
}
