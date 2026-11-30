use crate::rag_grounding::extract_meaningful_keywords;
use crate::retrieval::HybridRetriever;
use founderos_domain::{
    ActionProofBundle, CommitmentDirection, CommitmentStatus, ContradictionAlert, MeetingSegment,
    SearchQuery, SpeakerChannel, SubtextAdvisory, TrackedQuestion,
};
use founderos_storage::SqliteStorage;
use uuid::Uuid;

const ACTION_VERBS: &[&str] = &[
    "i'll ", "i will ", "we'll ", "we will ", "send ", "share ",
    "follow up", "schedule ", "draft ", "deliver ", "prepare ", "update ",
];

pub struct CompiledMeetingOutput {
    pub private_dossier_md: String,
    pub external_recap_md: String,
    pub commitments: Vec<ActionProofBundle>,
}

pub fn extract_action_candidates(
    segments: &[MeetingSegment],
) -> Vec<(SpeakerChannel, String, String, f64, f64, Option<SubtextAdvisory>)> {
    let mut out = Vec::new();
    for seg in segments {
        let low = seg.transcript.to_ascii_lowercase();
        if ACTION_VERBS.iter().any(|v| low.contains(v)) {
            out.push((
                seg.speaker_channel,
                seg.speaker_label.clone(),
                seg.transcript.trim().to_string(),
                seg.start_sec,
                seg.end_sec,
                seg.advisory.clone(),
            ));
        }
    }
    out
}

fn find_drifted_match<'a>(action: &str, open: &'a [ActionProofBundle]) -> Option<&'a ActionProofBundle> {
    let kws = extract_meaningful_keywords(action);
    if kws.is_empty() {
        return None;
    }
    open.iter().find(|prev| {
        let prev_kw = extract_meaningful_keywords(&prev.action_text);
        let overlap = kws.iter().filter(|k| prev_kw.contains(k)).count();
        overlap >= 2 || (kws.len() == 1 && overlap == 1)
    })
}

pub struct CompileDossierInput<'a> {
    pub meeting_id: Uuid,
    pub title: &'a str,
    pub segments: &'a [MeetingSegment],
    pub contradictions: &'a [ContradictionAlert],
    pub unresolved_questions: &'a [TrackedQuestion],
    pub now_epoch: i64,
}

pub async fn compile_meeting_dossier(
    retriever: &HybridRetriever,
    storage: &SqliteStorage,
    input: CompileDossierInput<'_>,
) -> CompiledMeetingOutput {
    let CompileDossierInput {
        meeting_id, title, segments, contradictions, unresolved_questions, now_epoch,
    } = input;
    let open_prior = storage.list_open_commitments(64).unwrap_or_default();
    let candidates = extract_action_candidates(segments);
    let mut commitments = Vec::with_capacity(candidates.len());

    for (chan, owner, text, start_sec, end_sec, advisory) in candidates {
        let dir = if chan == SpeakerChannel::You {
            CommitmentDirection::OutboundByMe
        } else {
            CommitmentDirection::InboundToMe
        };
        let q = extract_meaningful_keywords(&text).into_iter().take(5).collect::<Vec<_>>().join(" ");
        let mut attached_asset_ids = Vec::new();
        let mut attached_file_names = Vec::new();
        if !q.is_empty() {
            if let Ok(hits) = retriever.search(&SearchQuery::new_text(q)).await {
                for h in hits.into_iter().filter(|h| !h.file_path.starts_with("founderos://meetings/")).take(2) {
                    if !attached_asset_ids.contains(&h.asset_id) {
                        attached_asset_ids.push(h.asset_id);
                        attached_file_names.push(h.file_name);
                    }
                }
            }
        }
        let drifted = find_drifted_match(&text, &open_prior);
        let (status, slip_count) = match drifted {
            Some(prev) => (CommitmentStatus::Drifted, prev.slip_count + 1),
            None => (CommitmentStatus::Open, 0),
        };
        let files_ref = if attached_file_names.is_empty() {
            String::new()
        } else {
            format!(" (Ref: {})", attached_file_names.join(", "))
        };
        let staged_draft = format!("Hi {owner},\n\nFollowing up on \"{title}\" regarding: {text}{files_ref}.\n\nBest,");
        commitments.push(ActionProofBundle {
            id: Uuid::new_v4(),
            meeting_id,
            direction: dir,
            owner_label: owner,
            action_text: text,
            due_hint: None,
            status,
            slip_count,
            attached_asset_ids,
            attached_file_names,
            staged_draft,
            evidence_start_sec: start_sec,
            evidence_end_sec: end_sec,
            advisory,
            created_at: now_epoch,
        });
    }

    let private_dossier_md = render_private_dossier(title, segments, contradictions, unresolved_questions, &commitments);
    let external_recap_md = render_external_recap(title, segments, &commitments);
    CompiledMeetingOutput { private_dossier_md, external_recap_md, commitments }
}

fn render_private_dossier(
    title: &str,
    segments: &[MeetingSegment],
    contradictions: &[ContradictionAlert],
    unresolved: &[TrackedQuestion],
    commitments: &[ActionProofBundle],
) -> String {
    let mut md = format!("# Private Founder Dossier: {title}\n\n");
    if !contradictions.is_empty() {
        md.push_str("## Reality-Check Contradictions\n");
        for c in contradictions {
            md.push_str(&format!("- **{}** — {} ({})\n", c.evidence_file, c.note, c.spoken_claim));
        }
        md.push('\n');
    }
    let advisories: Vec<&MeetingSegment> = segments.iter().filter(|s| s.advisory.is_some()).collect();
    if !advisories.is_empty() {
        md.push_str("## Alignment Check Advisories (Non-Decisive)\n");
        for s in advisories {
            if let Some(ref adv) = s.advisory {
                md.push_str(&format!("- [{:.0}s] **{}**: {}\n", s.start_sec, adv.advisory_tag, adv.recommendation));
            }
        }
        md.push('\n');
    }
    if !unresolved.is_empty() {
        md.push_str("## Unresolved Questions\n");
        for q in unresolved {
            md.push_str(&format!("- [{:.0}s] {}\n", q.asked_at_sec, q.question_text));
        }
        md.push('\n');
    }
    md.push_str("## Action Proofs & Drift\n");
    for c in commitments {
        md.push_str(&format!("- [{}] {} ({}x slip)\n", c.owner_label, c.action_text, c.slip_count));
    }
    md
}

fn render_external_recap(title: &str, segments: &[MeetingSegment], commitments: &[ActionProofBundle]) -> String {
    let mut md = format!("# Meeting Recap: {title}\n\n## Highlights\n");
    for seg in segments.iter().filter(|s| !s.transcript.contains("incinerated")).take(5) {
        md.push_str(&format!("- **{}**: {}\n", seg.speaker_label, seg.transcript));
    }
    md.push_str("\n## Next Steps\n");
    for c in commitments {
        md.push_str(&format!("- [{}] {}\n", c.owner_label, c.action_text));
    }
    md
}
