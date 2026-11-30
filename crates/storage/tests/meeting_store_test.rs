use founderos_domain::{
    ActionProofBundle, CommitmentDirection, CommitmentStatus, ContradictionAlert, MeetingPlatform,
    MeetingSegment, MeetingStatus, QuestionStatus, SpeakerChannel, SubtextAdvisory, TrackedQuestion,
};
use founderos_storage::{meeting_store::FinalizeMeetingInput, SqliteStorage};
use uuid::Uuid;

#[test]
fn meeting_store_persists_segments_fts_incinerator_and_brain_load() {
    let storage = SqliteStorage::open_in_memory().unwrap();
    let meeting_id = Uuid::new_v4();
    let asset_id = Uuid::new_v4();
    storage
        .upsert_meeting_session(meeting_id, asset_id, "Acme Pricing Sync", MeetingPlatform::GoogleMeet, 1_700_000_000, MeetingStatus::Recording)
        .unwrap();

    let seg1 = MeetingSegment {
        id: Uuid::new_v4(),
        meeting_id,
        chunk_id: Uuid::new_v4(),
        speaker_channel: SpeakerChannel::You,
        speaker_label: "You".into(),
        start_sec: 10.0,
        end_sec: 25.0,
        transcript: "We quoted $43,820 for the annual enterprise tier.".into(),
        turn_latency_ms: None,
        rms_energy_ratio: None,
        advisory: None,
        keyframe_path: None,
    };
    let seg2 = MeetingSegment {
        id: Uuid::new_v4(),
        meeting_id,
        chunk_id: Uuid::new_v4(),
        speaker_channel: SpeakerChannel::Them,
        speaker_label: "Alex".into(),
        start_sec: 125.0,
        end_sec: 150.0,
        transcript: "Off the record secret M&A code name Orion.".into(),
        turn_latency_ms: Some(2200),
        rms_energy_ratio: Some(0.58),
        advisory: Some(SubtextAdvisory {
            advisory_tag: "Check alignment?".into(),
            recommendation: "Pause and softer energy noted — consider confirming.".into(),
            turn_latency_ms: Some(2200),
            rms_energy_ratio: Some(0.58),
            hedge_phrases: vec!["potentially".into()],
        }),
        keyframe_path: None,
    };
    storage.append_meeting_segment(asset_id, &seg1, 0).unwrap();
    storage.append_meeting_segment(asset_id, &seg2, 1).unwrap();

    let fts_hits = storage.search_fts("$43,820", 5).unwrap();
    assert_eq!(fts_hits.len(), 1);
    assert_eq!(fts_hits[0].1, asset_id);

    let removed = storage.incinerate_meeting_window(meeting_id, 100.0, 160.0).unwrap();
    assert_eq!(removed, vec![seg2.chunk_id]);
    assert!(storage.search_fts("Orion", 5).unwrap().is_empty());

    let bundle = ActionProofBundle {
        id: Uuid::new_v4(),
        meeting_id,
        direction: CommitmentDirection::OutboundByMe,
        owner_label: "You".into(),
        action_text: "Send revised MSA to Alex".into(),
        due_hint: Some("Friday".into()),
        status: CommitmentStatus::Drifted,
        slip_count: 1,
        attached_asset_ids: vec![],
        attached_file_names: vec!["MSA_v2.pdf".into()],
        staged_draft: "Hi Alex, attached is MSA_v2.pdf.".into(),
        evidence_start_sec: 10.0,
        evidence_end_sec: 25.0,
        advisory: None,
        created_at: 1_700_000_200,
    };
    storage.upsert_meeting_commitments(std::slice::from_ref(&bundle)).unwrap();
    storage.finalize_meeting(FinalizeMeetingInput {
        meeting_id,
        ended_at: 1_700_000_210,
        status: MeetingStatus::Completed,
        private_md: "Private notes",
        external_md: "External recap line",
        contradictions: &[ContradictionAlert {
            spoken_claim: "$35k".into(),
            evidence_file: "MSA.pdf".into(),
            evidence_excerpt: "$43,820".into(),
            asset_id,
            chunk_id: seg1.chunk_id,
            timestamp_or_page: Some("p.2".into()),
            note: "Figure differs".into(),
        }],
        unresolved: &[TrackedQuestion {
            id: Uuid::new_v4(),
            asked_at_sec: 15.0,
            question_text: "What is Q4 budget?".into(),
            status: QuestionStatus::UnresolvedCheck,
        }],
    }).unwrap();

    let dossier = storage.get_meeting_dossier(meeting_id).unwrap().unwrap();
    assert_eq!(dossier.segments.len(), 2);
    assert!(dossier.segments[1].transcript.contains("incinerated"));
    assert_eq!(dossier.commitments.len(), 1);
    assert_eq!(dossier.contradictions.len(), 1);
    assert_eq!(dossier.unresolved_questions.len(), 1);

    let flash = storage.build_precall_brain_load("Acme", 1_700_000_250).unwrap();
    assert!(flash.previous_sealed_note.is_some());
    assert_eq!(flash.open_by_me, 1);
    assert_eq!(flash.drifted_count, 1);
    assert!(flash.last_outcome.as_deref().unwrap_or("").contains("Vault:"));

    assert!(storage.resolve_commitment_status(bundle.id, CommitmentStatus::Fulfilled).unwrap());
    assert!(storage.list_open_commitments(10).unwrap().is_empty());
}
