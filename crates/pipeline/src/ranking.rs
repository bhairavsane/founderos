use crate::pdf_text_clean::clean_pdf_metadata_noise;
use crate::rag_grounding::extract_meaningful_keywords;
use founderos_domain::{Modality, SourceChunk};
use founderos_storage::SqliteStorage;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

const DOC_INTENT_TERMS: &[&str] = &[
    "resume", "resumes", "cv", "candidate", "candidates", "profile", "hire", "hiring",
    "experience", "qualification", "education", "university", "internship", "pune",
    "bangalore", "bengaluru", "hyderabad", "mumbai", "delhi", "chennai", "india",
    "contract", "invoice", "agreement", "deck", "pitch", "slide", "slides", "report",
    "policy", "financial", "revenue", "runway", "burn", "budget", "salary", "board",
];

const CODE_EXTS: &[&str] = &[
    "ts", "tsx", "js", "jsx", "mjs", "cjs", "rs", "py", "go", "java", "c", "cpp", "h",
    "cs", "rb", "php", "swift", "kt", "sql", "sh", "bash", "ps1", "tf", "hcl", "toml",
    "yaml", "yml", "json", "css", "scss", "html", "lock",
];

static PDF_TEXT_CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

pub fn is_resume_query(query: &str) -> bool {
    extract_meaningful_keywords(query).iter().any(|k| {
        matches!(k.as_str(), "resume" | "resumes" | "cv" | "candidate" | "candidates")
    })
}

/// Returns true only when the question explicitly references prior conversation turns.
pub fn should_carry_history(question: &str, history: &[(String, String)]) -> bool {
    if history.is_empty() {
        return false;
    }
    question.split_whitespace().any(|w| {
        matches!(
            w.trim_matches(|c: char| !c.is_alphanumeric()).to_ascii_lowercase().as_str(),
            "it" | "its" | "that" | "this" | "those" | "they" | "them" | "their" | "his"
                | "her" | "more" | "else" | "above" | "also" | "same" | "both" | "first" | "second"
        )
    })
}

pub fn is_code_or_infra_file(file_name: &str) -> bool {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    CODE_EXTS.contains(&ext.as_str())
}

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
    if is_resume_query(query) && is_code_or_infra_file(file_name) {
        return -1.0;
    }
    let name_low = file_name.to_ascii_lowercase();
    let path_low = file_path.replace('\\', "/").to_ascii_lowercase();
    let snip_low = snippet.to_ascii_lowercase();
    let hay = format!("{name_low} {path_low} {snip_low}");

    let mut matched = 0usize;
    let mut name_hits = 0usize;
    for kw in &kws {
        let stem = if kw.len() >= 5 { &kw[..kw.len() - 1] } else { kw.as_str() };
        if hay.contains(stem) { matched += 1; }
        if name_low.contains(stem) { name_hits += 1; }
    }

    let coverage = matched as f32 / kws.len() as f32;
    let mut delta = coverage * 0.08 + (name_hits.min(3) as f32) * 0.02;
    let q_low = query.trim().to_ascii_lowercase();
    if q_low.len() >= 4 && (snip_low.contains(&q_low) || name_low.contains(&q_low)) {
        delta += 0.04;
    }

    let ext = Path::new(file_name).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let is_doc_ext = matches!(ext.as_str(), "pdf" | "docx" | "pptx" | "doc" | "rtf");
    let is_code = is_code_or_infra_file(file_name);
    let has_doc_intent = kws.iter().any(|k| DOC_INTENT_TERMS.contains(&k.as_str()));
    let has_code_intent = q_low.contains('.') || kws.iter().any(|k| matches!(k.as_str(), "function" | "struct" | "impl" | "hook" | "component" | "class"));

    if has_doc_intent && !has_code_intent {
        if is_doc_ext { delta += 0.075; } else if is_code { delta -= 0.085; }
    } else if has_code_intent && is_code {
        delta += 0.045;
    }
    if path_low.contains("/tests/") || path_low.contains("/fixtures/") || path_low.contains("_temp") || path_low.contains("backup") {
        delta -= 0.02;
    }
    if snippet.trim().len() >= 60 { delta += 0.01; }
    delta
}

/// On-the-fly `/FlateDecode` live hydration with in-memory caching for legacy PDF chunks.
pub fn hydrate_live_pdf_text_if_sparse(file_path: &str, existing_text: &str) -> Option<String> {
    if !file_path.to_ascii_lowercase().ends_with(".pdf") || existing_text.trim().len() >= 260 {
        return None;
    }
    let cache = PDF_TEXT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(file_path) {
            return (!cached.is_empty()).then(|| cached.clone());
        }
    }
    let path = Path::new(file_path);
    if !path.is_file() { return None; }
    let bytes = std::fs::read(path).ok()?;
    let pages = crate::pdf_parser::parse_pdf_bytes(&bytes).ok()?;
    let combined: String = pages
        .into_iter()
        .map(|p| clean_pdf_metadata_noise(&p.text))
        .filter(|t| !t.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let result = if combined.trim().len() > existing_text.trim().len() {
        combined
    } else {
        clean_pdf_metadata_noise(existing_text)
    };
    if let Ok(mut guard) = cache.lock() {
        if guard.len() < 512 {
            guard.insert(file_path.to_string(), result.clone());
        }
    }
    (!result.trim().is_empty()).then_some(result)
}

/// Deterministic scan of indexed PDF/DOCX resume assets for exact role/location counts.
pub fn scan_resume_corpus(storage: &SqliteStorage, question: &str) -> Option<(usize, Vec<SourceChunk>)> {
    if !is_resume_query(question) {
        return None;
    }
    let page = storage.query_assets_page(0, 200, Some("resume"), Some("docs"), None).ok()?;
    let role_kws: Vec<String> = extract_meaningful_keywords(question)
        .into_iter()
        .filter(|k| !matches!(k.as_str(), "resume" | "resumes" | "cv" | "candidate" | "candidates" | "many" | "count" | "number" | "total" | "engineer" | "developer"))
        .collect();
    let all_kws: Vec<String> = extract_meaningful_keywords(question)
        .into_iter()
        .filter(|k| !matches!(k.as_str(), "resume" | "resumes" | "cv" | "candidate" | "candidates" | "many" | "count" | "number" | "total"))
        .collect();

    let mut seen_names = HashSet::new();
    let mut seen_fps = HashSet::new();
    let mut total_resumes = 0usize;
    let mut matched_chunks = Vec::new();

    for asset in page.items {
        if is_code_or_infra_file(&asset.file_name) { continue; }
        let ext = Path::new(&asset.file_name).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
        if !matches!(ext.as_str(), "pdf" | "docx" | "doc" | "rtf" | "txt" | "md") { continue; }
        if !seen_names.insert(asset.file_name.to_ascii_lowercase()) { continue; }

        let chunks = storage.list_chunks_for_asset(asset.id).unwrap_or_default();
        let db_txt: String = chunks.iter().filter_map(|c| c.text_content.as_deref()).collect::<Vec<_>>().join(" ");
        let full_txt = hydrate_live_pdf_text_if_sparse(&asset.file_path, &db_txt).unwrap_or_else(|| clean_pdf_metadata_noise(&db_txt));
        if full_txt.trim().len() < 40 { continue; }
        let fp: String = full_txt.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).take(80).collect();
        if fp.len() >= 30 && !seen_fps.insert(fp) { continue; }
        total_resumes += 1;

        let hay = format!("{} {}", asset.file_name, full_txt).to_ascii_lowercase();
        let required = if !role_kws.is_empty() { &role_kws } else { &all_kws };
        let hits = required.iter().filter(|kw| {
            let stem = if kw.len() >= 5 { &kw[..kw.len() - 1] } else { kw.as_str() };
            hay.contains(stem)
        }).count();

        if required.is_empty() || hits == required.len() {
            let head: String = full_txt.chars().take(240).collect();
            let tail = crate::snippet_extract::extract_readable_snippet(&full_txt, question, 260);
            let combined = if tail.is_empty() || head.contains(&tail) { head } else { format!("{head} ... {tail}") };
            matched_chunks.push(SourceChunk {
                chunk_id: chunks.first().map(|c| c.id.to_string()).unwrap_or_else(|| asset.id.to_string()),
                asset_id: asset.id.to_string(),
                file_path: asset.file_path,
                display_name: asset.file_name,
                modality: Modality::Text,
                page_number: Some(1),
                timestamp_start: None,
                timestamp_end: None,
                excerpt: combined,
                score: 0.95 + (hits as f32 * 0.02),
            });
        }
    }
    Some((total_resumes, matched_chunks))
}

pub fn build_corpus_inventory_header(all_chunks: &[SourceChunk], total_resumes_opt: Option<usize>) -> Option<String> {
    let mut seen_files = HashSet::new();
    let distinct: Vec<&SourceChunk> = all_chunks.iter().filter(|c| seen_files.insert(c.display_name.as_str())).collect();
    if distinct.is_empty() && total_resumes_opt.is_none() { return None; }
    let list: Vec<String> = distinct.iter().take(15).enumerate().map(|(i, c)| {
        format!("{}. {} ({})", i + 1, c.display_name, c.excerpt.chars().take(80).collect::<String>().trim())
    }).collect();
    match total_resumes_opt {
        Some(tot) => Some(format!(
            "[Corpus Inventory: Total resumes indexed in library = {tot}. Resumes matching this specific query = {}. Matching resume list: {}]",
            distinct.len(),
            if list.is_empty() { "None".to_string() } else { list.join(" | ") }
        )),
        None if distinct.len() > 1 => Some(format!(
            "[Corpus Inventory: Found {} matching files across your library: {}]",
            distinct.len(),
            list.join(" | ")
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_intent_boosts_pdf_resumes_and_rejects_source_code() {
        let pdf_boost = compute_authority_boost("devops engineer resume from pune", "cv.pdf", "D:/Resumes/cv.pdf", "DevOps Engineer Pune");
        let code_boost = compute_authority_boost("how many resume we have for frontend developer?", "Careers.tsx", "D:/src/Careers.tsx", "Frontend Developer");
        assert!(pdf_boost > 0.10);
        assert!(code_boost <= -0.5);
    }
}
