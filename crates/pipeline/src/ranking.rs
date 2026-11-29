use crate::pdf_text_clean::clean_pdf_metadata_noise;
use crate::rag_grounding::extract_meaningful_keywords;
use founderos_domain::SourceChunk;
use std::collections::HashSet;
use std::path::Path;

const DOC_INTENT_TERMS: &[&str] = &[
    "resume", "resumes", "cv", "candidate", "candidates", "profile", "hire", "hiring",
    "experience", "qualification", "education", "university", "internship", "pune",
    "bangalore", "bengaluru", "hyderabad", "mumbai", "delhi", "chennai", "india",
    "contract", "invoice", "agreement", "deck", "pitch", "slide", "slides", "report",
    "policy", "financial", "revenue", "runway", "burn", "budget", "salary", "board",
];

const CODE_EXTS: &[&str] = &[
    "ts", "tsx", "js", "jsx", "rs", "py", "go", "java", "c", "cpp", "h", "cs", "rb",
    "php", "swift", "kt", "sql", "sh", "ps1", "toml", "yaml", "yml", "json", "css", "scss", "html",
];

/// Multi-signal authority & relevance boost for ranking search and RAG candidates.
pub fn compute_authority_boost(
    query: &str,
    file_name: &str,
    file_path: &str,
    snippet: &str,
) -> f32 {
    let kws = extract_meaningful_keywords(query);
    if kws.is_empty() {
        return 0.0;
    }
    let name_low = file_name.to_ascii_lowercase();
    let path_low = file_path.replace('\\', "/").to_ascii_lowercase();
    let snip_low = snippet.to_ascii_lowercase();
    let hay = format!("{name_low} {path_low} {snip_low}");

    let mut matched = 0usize;
    let mut name_hits = 0usize;
    for kw in &kws {
        let stem = if kw.len() >= 5 { &kw[..kw.len() - 1] } else { kw.as_str() };
        if hay.contains(stem) {
            matched += 1;
        }
        if name_low.contains(stem) {
            name_hits += 1;
        }
    }

    let coverage = matched as f32 / kws.len() as f32;
    let mut delta = coverage * 0.08 + (name_hits.min(3) as f32) * 0.02;

    let q_low = query.trim().to_ascii_lowercase();
    if q_low.len() >= 4 && (snip_low.contains(&q_low) || name_low.contains(&q_low)) {
        delta += 0.04;
    }

    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_doc_ext = matches!(ext.as_str(), "pdf" | "docx" | "pptx" | "doc" | "rtf");
    let is_code_ext = CODE_EXTS.contains(&ext.as_str());

    let has_doc_intent = kws.iter().any(|k| DOC_INTENT_TERMS.contains(&k.as_str()));
    let has_code_intent = q_low.contains('.')
        || kws.iter().any(|k| matches!(k.as_str(), "function" | "struct" | "impl" | "hook" | "component" | "class" | "method"));

    if has_doc_intent && !has_code_intent {
        if is_doc_ext {
            delta += 0.065;
        } else if is_code_ext {
            delta -= 0.065;
        }
    } else if has_code_intent && is_code_ext {
        delta += 0.045;
    }

    if path_low.contains("/tests/") || path_low.contains("/fixtures/") || path_low.contains("_temp") || path_low.contains("backup") {
        delta -= 0.025;
    }
    if snippet.trim().len() >= 60 {
        delta += 0.01;
    }
    delta
}

/// On-the-fly `/FlateDecode` live hydration for legacy PDF chunks that only stored `/Info` titles.
pub fn hydrate_live_pdf_text_if_sparse(file_path: &str, existing_text: &str) -> Option<String> {
    if !file_path.to_ascii_lowercase().ends_with(".pdf") || existing_text.trim().len() >= 220 {
        return None;
    }
    let path = Path::new(file_path);
    if !path.is_file() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let pages = crate::pdf_parser::parse_pdf_bytes(&bytes).ok()?;
    let combined: String = pages
        .into_iter()
        .map(|p| clean_pdf_metadata_noise(&p.text))
        .filter(|t| !t.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (combined.trim().len() > existing_text.trim().len()).then_some(combined)
}

/// Builds a corpus-wide inventory header so the LLM knows exact total matching file counts.
pub fn build_corpus_inventory_header(all_chunks: &[SourceChunk]) -> Option<String> {
    let mut seen_files = HashSet::new();
    let mut distinct: Vec<&SourceChunk> = Vec::new();
    for c in all_chunks {
        if seen_files.insert(c.file_path.as_str()) {
            distinct.push(c);
        }
    }
    if distinct.len() <= 1 {
        return None;
    }
    let preview_list: Vec<String> = distinct
        .iter()
        .take(15)
        .enumerate()
        .map(|(i, c)| {
            let short_ex: String = c.excerpt.chars().take(90).collect();
            format!("{}. {} ({})", i + 1, c.display_name, short_ex.trim())
        })
        .collect();
    Some(format!(
        "[Corpus Inventory: Found {} distinct matching files across your library for this query. Matching files overview: {}]",
        distinct.len(),
        preview_list.join(" | ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_intent_boosts_pdf_resumes_over_source_code() {
        let pdf_boost = compute_authority_boost(
            "devops engineer resume from pune",
            "candidate_resume.pdf",
            "D:/Resumes/candidate_resume.pdf",
            "DevOps Engineer in Pune with AWS and Kubernetes experience",
        );
        let code_boost = compute_authority_boost(
            "devops engineer resume from pune",
            "useWebcamRecording.ts",
            "D:/src/hooks/useWebcamRecording.ts",
            "export function useWebcamRecording() {}",
        );
        assert!(pdf_boost > 0.10, "expected strong positive boost for matching PDF resume: {pdf_boost}");
        assert!(code_boost < 0.0, "expected negative boost for unrelated TS code file: {code_boost}");
    }
}
