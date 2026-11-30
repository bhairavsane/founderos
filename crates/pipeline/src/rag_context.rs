use crate::pdf_text_clean::clean_pdf_metadata_noise;
use crate::rag_formatter::{format_chunk_context, normalize_whitespace, sanitize_snippet, strip_markup_and_control};
use crate::rag_grounding::extract_meaningful_keywords;
use crate::snippet_extract::is_corrupt_or_binary_text;
use founderos_domain::{SearchResult, SourceChunk};
use founderos_storage::SqliteStorage;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const MAX_RAG_CHUNK_CHARS: usize = 820;

pub(crate) fn build_source_chunks(
    storage: &SqliteStorage,
    question: &str,
    results: &[SearchResult],
) -> Vec<SourceChunk> {
    if let Some((_tot, resume_matches)) = crate::ranking::scan_resume_corpus(storage, question) {
        if !resume_matches.is_empty() {
            return resume_matches;
        }
    }
    let chunk_ids: Vec<Uuid> = results.iter().map(|r| r.chunk_id).collect();
    let asset_ids: Vec<Uuid> = results.iter().map(|r| r.asset_id).collect();
    let (_, chunk_map) = storage.get_hydration_batch(&chunk_ids, &asset_ids).unwrap_or_default();
    let kws = extract_meaningful_keywords(question);
    let spec_kws: Vec<&String> = kws.iter().filter(|k| !matches!(k.as_str(), "resume" | "resumes" | "cv" | "candidate" | "candidates" | "file" | "files" | "document" | "documents")).collect();
    let resume_mode = crate::ranking::is_resume_query(question);

    let mut scored: Vec<(usize, usize, SourceChunk)> = results
        .iter()
        .filter(|r| !is_corrupt_or_binary_text(&r.snippet))
        .filter(|r| !resume_mode || !crate::ranking::is_code_or_infra_file(&r.file_name))
        .filter_map(|r| {
            let loc = chunk_map.get(&r.chunk_id).map(|(_, l)| *l).unwrap_or((None, None, None));
            let ext = std::path::Path::new(&r.file_name).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
            let paginated = matches!(ext.as_str(), "pdf" | "docx" | "pptx");
            let is_media = matches!(r.modality, founderos_domain::Modality::Audio | founderos_domain::Modality::Video);
            let db_txt = if paginated {
                let all = storage.list_chunks_for_asset(r.asset_id).unwrap_or_default();
                let joined: String = all.iter().filter_map(|c| c.text_content.as_deref()).collect::<Vec<_>>().join(" ");
                if joined.trim().is_empty() { r.snippet.clone() } else { joined }
            } else {
                chunk_map.get(&r.chunk_id).and_then(|(t, _)| t.clone()).unwrap_or_else(|| r.snippet.clone())
            };
            let live_pdf = crate::ranking::hydrate_live_pdf_text_if_sparse(&r.file_path, &db_txt);
            let full_txt = clean_pdf_metadata_noise(live_pdf.as_deref().unwrap_or(&db_txt));
            if paginated && full_txt.trim().len() < 32 { return None; }
            let raw_snip = if paginated {
                let head: String = full_txt.chars().take(220).collect();
                let tail = crate::snippet_extract::extract_readable_snippet(&full_txt, question, 240);
                if tail.is_empty() || head.contains(&tail) { head } else { format!("{head} ... {tail}") }
            } else {
                r.snippet.clone()
            };
            let cleaned_excerpt = clean_pdf_metadata_noise(&sanitize_snippet(&raw_snip));
            if cleaned_excerpt.trim().len() < 20 { return None; }
            let hay = format!("{} {} {}", r.file_name, cleaned_excerpt, full_txt).to_ascii_lowercase();
            let kw_hits = kws.iter().filter(|kw| hay.contains(if kw.len() >= 5 { &kw[..kw.len() - 1] } else { kw.as_str() })).count();
            let spec_hits = spec_kws.iter().filter(|kw| hay.contains(if kw.len() >= 5 { &kw[..kw.len() - 1] } else { kw.as_str() })).count();
            let boost = crate::ranking::compute_authority_boost(question, &r.file_name, &r.file_path, &full_txt);
            Some((
                spec_hits,
                kw_hits,
                SourceChunk {
                    chunk_id: r.chunk_id.to_string(),
                    asset_id: r.asset_id.to_string(),
                    file_path: r.file_path.clone(),
                    display_name: r.file_name.clone(),
                    modality: r.modality,
                    page_number: if paginated { loc.0.map(|p| if live_pdf.is_some() { 1 } else { p }) } else { None },
                    timestamp_start: if is_media { loc.1 } else { None },
                    timestamp_end: if is_media { loc.2 } else { None },
                    excerpt: cleaned_excerpt,
                    score: (r.score + boost).max(0.001),
                },
            ))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)).then_with(|| b.2.score.partial_cmp(&a.2.score).unwrap_or(std::cmp::Ordering::Equal)));
    let max_spec = scored.iter().map(|(s, _, _)| *s).max().unwrap_or(0);
    let max_kw = scored.iter().map(|(_, h, _)| *h).max().unwrap_or(0);
    let min_spec = if resume_mode && !spec_kws.is_empty() { spec_kws.len().min(max_spec.max(1)) } else { usize::from(max_spec >= 1) };
    let min_kw = usize::from(max_kw >= 1);
    scored.into_iter().filter(|(s, h, _)| *s >= min_spec && *h >= min_kw).map(|(_, _, chunk)| chunk).collect()
}

/// Expands short pronoun-based follow-up questions with keywords from the previous user turn.
pub fn contextualize_query(question: &str, history: &[(String, String)]) -> String {
    let trimmed = question.trim();
    if trimmed.is_empty() || !crate::ranking::should_carry_history(trimmed, history) {
        return trimmed.to_string();
    }
    let Some((_, prev_user)) = history.iter().rev().find(|(role, _)| role == "user") else {
        return trimmed.to_string();
    };
    let prev_kw = extract_meaningful_keywords(prev_user);
    if prev_kw.is_empty() { return trimmed.to_string(); }
    let extra: Vec<String> = prev_kw.into_iter().take(4).collect();
    format!("{trimmed} {}", extra.join(" "))
}

/// Hydrates chunk text (up to 820 chars) and appends matching Founder Memory pins.
pub fn hydrate_rag_context(
    storage: &SqliteStorage,
    query: &str,
    chunks: &[SourceChunk],
) -> Vec<String> {
    let chunk_ids: Vec<Uuid> = chunks.iter().filter_map(|c| Uuid::parse_str(&c.chunk_id).ok()).collect();
    let asset_ids: Vec<Uuid> = chunks.iter().filter_map(|c| Uuid::parse_str(&c.asset_id).ok()).collect();
    let (asset_map, chunk_map) = storage.get_hydration_batch(&chunk_ids, &asset_ids).unwrap_or_default();

    let mut out: Vec<String> = chunks
        .iter()
        .map(|c| {
            let multi_doc = Uuid::parse_str(&c.asset_id).ok().and_then(|aid| {
                let all = storage.list_chunks_for_asset(aid).ok()?;
                let joined: String = all.iter().take(4).filter_map(|ch| ch.text_content.as_deref()).collect::<Vec<_>>().join(" ");
                (!joined.trim().is_empty()).then_some(joined)
            });
            let db_raw = multi_doc.as_deref().or_else(|| {
                Uuid::parse_str(&c.chunk_id).ok().and_then(|id| chunk_map.get(&id)).and_then(|(txt, _)| txt.as_deref())
            }).unwrap_or(&c.excerpt);
            let live_pdf = crate::ranking::hydrate_live_pdf_text_if_sparse(&c.file_path, db_raw);
            let raw = live_pdf.as_deref().unwrap_or(db_raw);
            let clean = clean_pdf_metadata_noise(&normalize_whitespace(&strip_markup_and_control(raw)));
            let full_text = (!clean.is_empty()).then(|| {
                if clean.chars().count() > MAX_RAG_CHUNK_CHARS {
                    let s: String = clean.chars().take(MAX_RAG_CHUNK_CHARS).collect();
                    format!("{s}...")
                } else {
                    clean
                }
            });
            let formatted = match full_text {
                Some(t) => format!("{}, {}: {}", c.display_name, chunk_loc_tag(c), t),
                None => format_chunk_context(c),
            };
            let asset_opt = Uuid::parse_str(&c.asset_id).ok().and_then(|id| asset_map.get(&id));
            let is_ext = crate::mail_parser::is_external_untrusted_source(&c.file_path, asset_opt.map(|a| a.mime_type.as_str()).unwrap_or(""), asset_opt.map(|a| &a.metadata));
            crate::mail_parser::wrap_untrusted_context(formatted, is_ext)
        })
        .collect();

    let now = chrono::Utc::now().timestamp();
    let mut seen_mem = HashSet::new();
    if let Ok(pinned) = storage.list_pinned_memory_items(now, 2) {
        for item in pinned {
            if seen_mem.insert(item.id) {
                out.push(format!("[Founder Memory - Pinned]: {}", item.content.chars().take(400).collect::<String>()));
            }
        }
    }
    if let Ok(mem_hits) = storage.search_memory_fts(query, now, 2) {
        for (item, _) in mem_hits {
            if seen_mem.insert(item.id) {
                out.push(format!("[Founder Memory - {}]: {}", item.kind, item.content.chars().take(350).collect::<String>()));
            }
        }
    }
    let tot_resumes = crate::ranking::scan_resume_corpus(storage, query).map(|(t, _)| t);
    if let Some(hdr) = crate::ranking::build_corpus_inventory_header(chunks, tot_resumes) {
        out.push(hdr);
    }
    out
}

fn chunk_loc_tag(c: &SourceChunk) -> String {
    if let Some(p) = c.page_number { format!("Page {p}") }
    else if let (Some(s), Some(e)) = (c.timestamp_start, c.timestamp_end) {
        format!("{:02}:{:02}-{:02}:{:02}", (s / 60.0) as u32, (s % 60.0) as u32, (e / 60.0) as u32, (e % 60.0) as u32)
    } else { "excerpt".to_string() }
}

pub fn extract_instant_flash(question: &str, chunks: &[SourceChunk], context_texts: &[String]) -> Option<(String, Vec<String>)> {
    if chunks.is_empty() || context_texts.is_empty() { return None; }
    let kws = extract_meaningful_keywords(question);
    let (mut best_sent, mut best_hits, mut facts, mut seen_facts) = (String::new(), 0usize, Vec::new(), HashSet::new());

    for txt in context_texts.iter().take(4) {
        let cleaned_body = clean_pdf_metadata_noise(txt.split_once(": ").map(|(_, b)| b).unwrap_or(txt.as_str()));
        for raw_line in cleaned_body.split(['.', '\n']) {
            let line = raw_line.trim();
            if line.len() < 18 || line.len() > 200 { continue; }
            let low = line.to_ascii_lowercase();
            let hits = kws.iter().filter(|k| low.contains(k.as_str())).count();
            if hits > best_hits { best_hits = hits; best_sent = line.to_string(); }
        }
        for tok in cleaned_body.split_whitespace() {
            let clean = tok.trim_matches(|c: char| matches!(c, ',' | ';' | '(' | ')' | '"' | '\''));
            let is_metric = (clean.starts_with('$') || clean.ends_with('%')) && clean.len() >= 2 && clean.chars().any(|c| c.is_ascii_digit());
            if is_metric && facts.len() < 4 && seen_facts.insert(clean.to_string()) { facts.push(clean.to_string()); }
        }
    }
    if let Some(conflict) = detect_version_conflict(chunks) { facts.push(conflict); }
    let summary = if !best_sent.is_empty() { best_sent } else { clean_pdf_metadata_noise(&chunks[0].excerpt).chars().take(180).collect() };
    (!summary.is_empty()).then_some((summary, facts))
}

fn detect_version_conflict(chunks: &[SourceChunk]) -> Option<String> {
    let mut by_stem: HashMap<String, Vec<&str>> = HashMap::new();
    for c in chunks {
        let stem = crate::version_lineage::normalize_doc_stem(&c.display_name);
        if stem.len() >= 4 {
            let entry = by_stem.entry(stem).or_default();
            if !entry.contains(&c.display_name.as_str()) { entry.push(c.display_name.as_str()); }
        }
    }
    by_stem.into_values().find(|names| names.len() >= 2).map(|names| format!("Multiple versions found: {}", names.join(" vs ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use founderos_domain::Modality;

    #[test]
    fn contextualize_follow_up_and_extract_flash_with_version_radar() {
        let hist = vec![("user".into(), "What was Acme Q4 revenue?".into())];
        let q = contextualize_query("How about its margin?", &hist);
        assert!(q.contains("acme") && q.contains("revenue"));

        let c1 = SourceChunk {
            chunk_id: "1".into(), asset_id: "a1".into(), file_path: "/d/deck_v1.pdf".into(),
            display_name: "deck_v1.pdf".into(), modality: Modality::Text, page_number: Some(1),
            timestamp_start: None, timestamp_end: None, excerpt: "Revenue $4.2M".into(), score: 0.9,
        };
        let c2 = SourceChunk {
            chunk_id: "2".into(), asset_id: "a2".into(), file_path: "/d/deck_v3.pdf".into(),
            display_name: "deck_v3.pdf".into(), modality: Modality::Text, page_number: Some(1),
            timestamp_start: None, timestamp_end: None, excerpt: "Revenue $5.1M at 78% margin".into(), score: 0.95,
        };
        let (summary, facts) = extract_instant_flash("revenue margin", &[c1, c2], &[
            "deck_v1.pdf, Page 1: Acme Q4 revenue reached $4.2M.".into(),
            "deck_v3.pdf, Page 1: Updated Acme Q4 revenue reached $5.1M with 78% gross margin.".into(),
        ]).unwrap();
        assert!(summary.contains("revenue"));
        assert!(facts.iter().any(|f| f.contains("$5.1M")));
        assert!(facts.iter().any(|f| f.contains("78%")));
        assert!(facts.iter().any(|f| f.contains("Multiple versions found")));
    }
}
