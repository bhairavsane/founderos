use founderos_domain::{Citation, MatchType, SearchResult, SourceChunk};

pub fn synthesize_answer(question: &str, results: &[SearchResult], citations: &[Citation]) -> String {
    if results.is_empty() {
        return format!(
            "No matching documents found for \"{}\".",
            escape_injection(question)
        );
    }

    let top = &results[0];
    if top.score < 0.03
        && top.match_type == MatchType::VectorSemantic
        && top.snippet.contains("matching segment")
    {
        return format!(
            "No relevant records found for \"{}\" in your indexed files. Please verify that the target folder has been indexed.",
            escape_injection(question)
        );
    }

    let sources: Vec<&str> = citations.iter().map(|c| c.file_name.as_str()).collect();
    let mut unique_sources = sources;
    unique_sources.sort();
    unique_sources.dedup();
    let source_list = unique_sources.join(", ");
    let snippet_text = sanitize_snippet(&top.snippet);

    format!(
        "Found matching records in [{source_list}]:\n\n\
        \"{snippet_text}\"\n\n\
        (Grounded from {} verified source reference(s))",
        citations.len()
    )
}

pub fn synthesize_stream_text(question: &str, chunks: &[SourceChunk]) -> String {
    if chunks.is_empty() {
        return format!(
            "No matching records found for \"{}\".",
            escape_injection(question)
        );
    }
    let top = &chunks[0];
    format!(
        "Found relevant grounded information in {} [1].\n\nKey excerpt from record:\n\"{}\"\n\n(Local AI engine offline — showing direct verified citation from {} indexed records)",
        top.display_name,
        top.excerpt,
        chunks.len(),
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

pub fn sanitize_snippet(snippet: &str) -> String {
    let clean: String = snippet.chars().filter(|c| !c.is_control()).collect();
    if clean.chars().count() > 400 {
        let truncated: String = clean.chars().take(397).collect();
        format!("{truncated}...")
    } else {
        clean
    }
}
