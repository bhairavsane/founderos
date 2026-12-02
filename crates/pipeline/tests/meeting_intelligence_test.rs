use founderos_domain::{
    Asset, AssetStatus, Chunk, CommitmentDirection, CommitmentStatus, MeetingPlatform,
    MeetingSegment, MeetingStatus, Modality, SpeakerChannel, SubtextAdvisory, VectorRecord,
};
use founderos_pipeline::meeting_claims::{verify_claim_against_vault, verify_document_claims};
use founderos_pipeline::meeting_compiler::{compile_meeting_dossier, CompileDossierInput};
use founderos_pipeline::meeting_questions::{silent_ear_recall, QuestionTracker};
use founderos_pipeline::HybridRetriever;
use founderos_runtime::{DeterministicSidecarProvider, InferenceProvider, TaskType};
use founderos_storage::{MmapVectorStore, SqliteStorage, VectorRepository};
use std::sync::Arc;
use uuid::Uuid;

#[tokio::test]
async fn pipeline_verifies_contradictions_silent_ear_action_proofs_and_bifurcated_dossier() {
    let dir = std::env::temp_dir().join(format!("founderos_mtg_pipe_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    let storage = SqliteStorage::open_in_memory().unwrap();
    let provider: Arc<dyn InferenceProvider> = Arc::new(DeterministicSidecarProvider::new("cpu"));
    let sig = provider.identity();
    let vec_repo = Arc::new(MmapVectorStore::new(dir.join("m.slab"), sig.clone()));

    let doc_id = Uuid::new_v4();
    let doc_text = "Enterprise MSA Clause 4: annual minimum is $43,820 with 99.9% SLA and AES-256 encryption.";
    let asset = Asset::new("C:/vault/Enterprise_MSA.pdf".into(), "Enterprise_MSA.pdf".into(), "application/pdf".into(), 1024, "abc".into());
    let mut asset = asset;
    asset.id = doc_id;
    asset.status = AssetStatus::Indexed;
    storage.insert_asset(&asset).unwrap();
    let chunk = Chunk {
        id: Uuid::new_v4(), asset_id: doc_id, chunk_index: 0, modality: Modality::Text,
        text_content: Some(doc_text.into()), page_number: Some(4),
        timestamp_start: None, timestamp_end: None, metadata: serde_json::json!({}),
    };
    storage.insert_chunk(&chunk).unwrap();
    let emb = provider.embed_text(doc_text, TaskType::DocumentChunk).await.unwrap();
    vec_repo.insert_vectors(&[VectorRecord::new(chunk.id, doc_id, Modality::Text, &sig, emb).unwrap()]).await.unwrap();

    let retriever = HybridRetriever::new(storage.clone(), vec_repo.clone(), provider.clone());

    let recall = silent_ear_recall(&retriever, "What did Enterprise MSA say about annual minimum and encryption?")
        .await
        .expect("Silent Ear should recall MSA");
    assert_eq!(recall.source_file, "Enterprise_MSA.pdf");

    let alert = verify_claim_against_vault(&retriever, "We agreed on $35000 annual minimum in the Enterprise MSA.", None)
        .await
        .expect("Should catch numeric discrepancy against $43,820");
    assert_eq!(alert.evidence_file, "Enterprise_MSA.pdf");

    let doc_alerts = verify_document_claims(&retriever, Uuid::new_v4(), "Pitch_Deck.pptx", "Enterprise MSA annual minimum is $35000.").await;
    assert_eq!(doc_alerts.len(), 1);
    assert_eq!(doc_alerts[0].evidence_file, "Enterprise_MSA.pdf");

    let meeting_id = Uuid::new_v4();
    let m_asset_id = Uuid::new_v4();
    storage.upsert_meeting_session(meeting_id, m_asset_id, "Acme Renewal", MeetingPlatform::Zoom, 1_700_000_000, MeetingStatus::Recording).unwrap();

    let seg = MeetingSegment {
        id: Uuid::new_v4(), meeting_id, chunk_id: Uuid::new_v4(),
        speaker_channel: SpeakerChannel::You, speaker_label: "You".into(),
        start_sec: 42.0, end_sec: 55.0,
        transcript: "I'll send the Enterprise MSA pricing update by Friday.".into(),
        turn_latency_ms: None, rms_energy_ratio: None,
        advisory: Some(SubtextAdvisory {
            advisory_tag: "Check alignment?".into(),
            recommendation: "Advisory only".into(),
            turn_latency_ms: Some(2100), rms_energy_ratio: Some(0.6), hedge_phrases: vec!["potentially".into()],
        }),
        keyframe_path: None,
    };

    let mut q_tracker = QuestionTracker::default();
    q_tracker.track_local_question(20.0, "Who approves the Enterprise MSA security addendum?");
    let compiled = compile_meeting_dossier(
        &retriever,
        &storage,
        CompileDossierInput {
            meeting_id,
            title: "Acme Renewal",
            segments: &[seg],
            contradictions: &[alert],
            unresolved_questions: &q_tracker.unresolved_items(),
            now_epoch: 1_700_000_500,
        },
    ).await;

    assert_eq!(compiled.commitments.len(), 1);
    assert_eq!(compiled.commitments[0].direction, CommitmentDirection::OutboundByMe);
    assert_eq!(compiled.commitments[0].status, CommitmentStatus::Open);
    assert!(compiled.commitments[0].attached_file_names.contains(&"Enterprise_MSA.pdf".to_string()));
    assert!(compiled.private_dossier_md.contains("Reality-Check Contradictions"));
    assert!(compiled.private_dossier_md.contains("Alignment Check Advisories"));
    assert!(!compiled.external_recap_md.contains("Reality-Check Contradictions"));
    assert!(!compiled.external_recap_md.contains("Alignment Check Advisories"));

    let _ = std::fs::remove_dir_all(&dir);
}
