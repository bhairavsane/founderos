use founderos_domain::{Citation, CitationType, MatchType, SearchResult, SourceChunk};

pub fn synthesize_answer(
    question: &str,
    results: &[SearchResult],
    citations: &[Citation],
) -> String {
    if results.is_empty() {
        return format!("No matching documents found for \"{}\".", escape_injection(question));
    }
    let top = &results[0];
    if top.score < 0.03 && top.match_type == MatchType::VectorSemantic && top.snippet.contains("matching segment") {
        return format!("No relevant records found for \"{}\" in your indexed files. Please verify that the target folder has been indexed.", escape_injection(question));
    }
    let mut sources: Vec<&str> = citations.iter().map(|c| c.file_name.as_str()).collect();
    sources.sort();
    sources.dedup();
    let source_list = sources.join(", ");
    let snippet_text = sanitize_snippet(&top.snippet);
    format!(
        "Found matching records in [{source_list}]:\n\n\"{snippet_text}\"\n\n(Grounded from {} verified source reference(s))",
        citations.len()
    )
}

pub fn synthesize_stream_text(question: &str, chunks: &[SourceChunk]) -> String {
    if chunks.is_empty() {
        return format!("No matching records found for \"{}\".", escape_injection(question));
    }
    let top = &chunks[0];
    format!(
        "Found relevant grounded information in {} [1].\n\nKey excerpt from record:\n\"{}\"\n\n(Local AI engine offline — showing direct verified citation from {} indexed records)",
        top.display_name, top.excerpt, chunks.len(),
    )
}

pub fn tokenize_text(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        current.push(ch);
        if ch.is_whitespace() || ch == '.' || ch == ',' || ch == '[' || ch == ']' {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

pub fn match_type_label(m: &MatchType) -> &'static str {
    match m {
        MatchType::VectorSemantic => "768-d Semantic Vector",
        MatchType::LexicalFts => "Lexical FTS5 Exact Match",
        MatchType::HybridFused => "Reciprocal Rank Fused (Hybrid)",
    }
}

pub fn escape_injection(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_control() && *c != '<' && *c != '>')
        .take(120)
        .collect()
}

pub enum EvidenceSufficiency {
    Sufficient,
    MediaOnlyNoText { count: usize, names: Vec<String> },
    WeakEvidence { top_score: f32 },
}

pub fn check_evidence_sufficiency(chunks: &[SourceChunk]) -> EvidenceSufficiency {
    if chunks.is_empty() {
        return EvidenceSufficiency::WeakEvidence { top_score: 0.0 };
    }
    let has_text = chunks.iter().any(|c| {
        let trimmed = c.excerpt.trim();
        !trimmed.is_empty()
            && trimmed != c.display_name
            && c.modality != founderos_domain::Modality::Image
    });
    if !has_text {
        let names = chunks.iter().map(|c| c.display_name.clone()).collect();
        return EvidenceSufficiency::MediaOnlyNoText { count: chunks.len(), names };
    }
    if chunks[0].score < 0.015 {
        return EvidenceSufficiency::WeakEvidence { top_score: chunks[0].score };
    }
    EvidenceSufficiency::Sufficient
}

pub fn strip_markup_and_control(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            if ch == '\n' {
                out.push('\n');
            } else if ch == '\r' {
                continue;
            } else if ch.is_whitespace() {
                out.push(' ');
            } else if !ch.is_control() {
                out.push(ch);
            }
        }
    }
    out
}

pub fn normalize_whitespace(input: &str) -> String {
    let normalized = input.replace("\r\n", "\n");
    let mut out = String::with_capacity(normalized.len());
    let mut blank_run = 0usize;
    let mut started = false;
    for raw_line in normalized.split('\n') {
        let line = raw_line.trim_end();
        if line.is_empty() {
            if !started {
                continue;
            }
            blank_run += 1;
            if blank_run <= 1 {
                out.push('\n');
            }
            continue;
        }
        if started {
            out.push('\n');
        }
        started = true;
        blank_run = 0;
        out.push_str(line);
    }
    out
}

pub fn sanitize_snippet(snippet: &str) -> String {
    let stripped = strip_markup_and_control(snippet);
    let normalized = normalize_whitespace(&stripped);
    if normalized.chars().count() > 500 {
        let truncated: String = normalized.chars().take(497).collect();
        format!("{truncated}...")
    } else {
        normalized
    }
}

pub fn deduplicate_chunks(
    chunks: Vec<SourceChunk>,
    max_per_file: usize,
    max_total: usize,
) -> Vec<SourceChunk> {
    let mut file_counts = std::collections::HashMap::new();
    let mut seen_fps = std::collections::HashSet::new();
    let mut accepted: Vec<SourceChunk> = Vec::new();

    for chunk in chunks {
        if accepted.len() >= max_total {
            break;
        }
        let fp: String = chunk
            .excerpt
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .take(96)
            .collect();
        if fp.len() >= 32 && !seen_fps.insert(fp) {
            continue;
        }
        let count = file_counts.entry(chunk.file_path.clone()).or_insert(0);
        if *count >= max_per_file {
            continue;
        }
        let is_dup = accepted.iter().any(|existing| {
            if existing.file_path != chunk.file_path {
                return false;
            }
            let e1 = existing.excerpt.trim();
            let e2 = chunk.excerpt.trim();
            e1 == e2 || (!e1.is_empty() && !e2.is_empty() && (e1.contains(e2) || e2.contains(e1)))
        });
        if !is_dup {
            *count += 1;
            accepted.push(chunk);
        }
    }
    accepted
}

pub fn format_chunk_context(chunk: &SourceChunk) -> String {
    let loc = if let Some(p) = chunk.page_number {
        format!("Page {p}")
    } else if let (Some(s), Some(e)) = (chunk.timestamp_start, chunk.timestamp_end) {
        let s_min = (s / 60.0).floor() as u32;
        let s_sec = (s % 60.0).floor() as u32;
        let e_min = (e / 60.0).floor() as u32;
        let e_sec = (e % 60.0).floor() as u32;
        format!("{s_min:02}:{s_sec:02} - {e_min:02}:{e_sec:02}")
    } else {
        "general".to_string()
    };
    format!("{}, {loc}: {}", chunk.display_name, chunk.excerpt)
}

pub fn build_citations(results: &[SearchResult]) -> Vec<Citation> {
    results
        .iter()
        .take(5)
        .map(|r| {
            let citation_type = match r.match_type {
                MatchType::VectorSemantic => CitationType::Native,
                _ => CitationType::Derived,
            };
            let loc_info = r.timestamp_or_page.as_deref().unwrap_or("general");
            Citation {
                asset_id: r.asset_id,
                file_path: r.file_path.clone(),
                file_name: r.file_name.clone(),
                citation_type,
                evidence_detail: format!(
                    "{} [{loc_info}] (score: {:.3}) | \"{}\"",
                    match_type_label(&r.match_type),
                    r.score,
                    sanitize_snippet(&r.snippet)
                ),
                page_number: None,
                timestamp_start: None,
                timestamp_end: None,
            }
        })
        .collect()
}
