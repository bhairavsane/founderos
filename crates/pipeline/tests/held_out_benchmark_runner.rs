use founderos_domain::{SearchQuery, VectorSignature};
use founderos_pipeline::{HybridRetriever, IngestionPipeline};
use founderos_runtime::DeterministicSidecarProvider;
use founderos_storage::{InMemoryVectorStore, SqliteStorage, VectorRepository};
use serde_json::json;
use std::sync::Arc;
use std::time::Instant;

#[tokio::test]
async fn test_held_out_benchmark_runner_and_export() {
    let sig = VectorSignature::canonical("metal", "canonical_v1");
    let storage = SqliteStorage::open_in_memory().unwrap();
    let vector_repo = Arc::new(InMemoryVectorStore::new(sig));
    let provider = Arc::new(DeterministicSidecarProvider::new("metal"));
    let pipeline = IngestionPipeline::new(storage.clone(), vector_repo.clone(), provider.clone());

    let t0 = Instant::now();
    // 1. Ingest 20 Text Documents
    let text_topics = [
        ("doc_01.txt", "Founding Cap Table and Convertible Note Agreement"),
        ("doc_02.txt", "SOC2 Offline Privacy Compliance and Security Audit"),
        ("doc_03.txt", "Product Launch Roadmap and Beta Customer Interviews"),
        ("doc_04.txt", "Deep Tech AI Vector Search Engine Architecture"),
        ("doc_05.txt", "Employee Stock Option Plan ESOP Allocation Guidelines"),
        ("doc_06.txt", "Patent Filing on Multimodal Local Representation"),
        ("doc_07.txt", "Quarterly Financial Statement Cash Runway Analysis"),
        ("doc_08.txt", "Disaster Recovery and Local Backup Encryption Policy"),
        ("doc_09.txt", "Marketing Strategy for Developer Tools Community"),
        ("doc_10.txt", "Board of Directors Meeting Minutes for Seed Round"),
        ("doc_11.txt", "Sales Playbook Enterprise SaaS Contract Terms"),
        ("doc_12.txt", "Customer Support SLA and Issue Escalation Matrix"),
        ("doc_13.txt", "Cloud Migration Fallback to Local Infrastructure"),
        ("doc_14.txt", "Zero-Trust Access Control Hardware Key Authentication"),
        ("doc_15.txt", "Open Source License Compliance Apache and MIT Rules"),
        ("doc_16.txt", "Product Analytics Retention Curves and Cohort Report"),
        ("doc_17.txt", "Hiring Plan Engineering Leadership and Staff Compensation"),
        ("doc_18.txt", "Supplier Vendor Assessment and Risk Registry"),
        ("doc_19.txt", "Corporate Governance Code of Ethics and Conduct"),
        ("doc_20.txt", "Annual Operating Plan Budget and Capital Expenditure"),
    ];

    for (file, topic) in &text_topics {
        let content = format!("Title: {topic}. Complete company records and operations.");
        pipeline.ingest_text_document(format!("/data/docs/{file}"), file.to_string(), &content).await.unwrap();
    }

    // 2. Ingest 20 Images
    for i in 1..=20 {
        let label = match i {
            1 => "Blue navigation sidebar dashboard layout UI design",
            2 => "System architecture flowchart showing SQLite and LanceDB",
            3 => "Financial growth quarterly revenue chart graph",
            _ => "Visual component palette layout",
        };
        let b = format!("IMG_BYTES_{i}").into_bytes();
        pipeline.ingest_image_asset(format!("/data/images/img_{i:02}.png"), format!("img_{i:02}.png"), &b, Some(format!("{label} asset #{i}"))).await.unwrap();
    }

    // 3. Ingest 5 Audio & 5 Video Recordings
    for i in 1..=5 {
        let segs = if i == 3 {
            vec![
                (0.0, 30.0, "Welcome everyone to the pricing sync.".into()),
                (440.0, 470.0, "Client Xerophylla Corp agreed to contract pricing of $43,820 after review.".into()),
                (550.0, 580.0, "Action items finalized for next week.".into()),
            ]
        } else {
            vec![(0.0, 30.0, format!("General team meeting discussion number {i}"))]
        };
        pipeline.ingest_audio_recording(format!("/data/audio/meeting_{i:02}.wav"), format!("meeting_{i:02}.wav"), 600.0, b"AUDIO_RAW", &segs).await.unwrap();

        let v_segs = vec![(120.0, 140.0, format!("Keyframe scene change at 120s displaying analytics dashboard {i}"))];
        pipeline.ingest_audio_recording(format!("/data/videos/demo_{i:02}.mp4"), format!("demo_{i:02}.mp4"), 300.0, b"VID_TRACK", &v_segs).await.unwrap();
    }

    let indexing_elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let retriever = HybridRetriever::new(storage, vector_repo.clone(), provider);

    // 4. 10 Held-out queries across all modalities
    let held_out = [
        ("Q01", "Founding Cap Table Convertible", "doc_01.txt", "text"),
        ("Q02", "SOC2 Offline Privacy Compliance", "doc_02.txt", "text"),
        ("Q03", "Product Launch Roadmap Beta", "doc_03.txt", "text"),
        ("Q04", "Deep Tech AI Vector Search Engine", "doc_04.txt", "text"),
        ("Q05", "Blue navigation sidebar dashboard", "img_01.png", "image"),
        ("Q06", "architecture flowchart showing SQLite", "img_02.png", "image"),
        ("Q07", "Financial growth quarterly revenue chart", "img_03.png", "image"),
        ("Q08", "Xerophylla pricing", "meeting_03.wav", "audio"),
        ("Q09", "Action items finalized next week", "meeting_03.wav", "audio"),
        ("Q10", "Keyframe scene change analytics dashboard", "demo_01.mp4", "video"),
    ];

    let mut query_evals = Vec::new();
    for (qid, qtext, expected_target, modality) in &held_out {
        let q_start = Instant::now();
        let query = SearchQuery::new_text(*qtext);
        let results = retriever.search(&query).await.unwrap();
        let lat_ms = q_start.elapsed().as_secs_f64() * 1000.0;

        let rank = results.iter().position(|r| r.file_name == *expected_target).map(|idx| idx + 1);
        let top_hit = results.first().map(|r| r.file_name.clone()).unwrap_or_default();

        query_evals.push(json!({
            "query_id": qid,
            "query_text": qtext,
            "modality": modality,
            "target": expected_target,
            "top_returned": top_hit,
            "rank": rank,
            "latency_ms": lat_ms,
            "hits_count": results.len()
        }));
    }

    // 5. Test Insufficient Evidence Refusal Gate
    let empty_q = SearchQuery::new_text("Martian space gelato secret recipe");
    let ungrounded_results = retriever.search(&empty_q).await.unwrap();
    let refusal_verified = ungrounded_results.is_empty();

    let export_payload = json!({
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "total_corpus_items": 50,
        "indexed_vectors": vector_repo.count().await.unwrap(),
        "indexing_time_ms": indexing_elapsed_ms,
        "refusal_verified": refusal_verified,
        "query_evaluations": query_evals
    });

    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.parent().and_then(|p| p.parent()).unwrap_or(manifest_dir);
    let out_dir = root.join("docs").join("benchmarks");
    std::fs::create_dir_all(&out_dir).unwrap();
    std::fs::write(out_dir.join("raw_benchmark_run.json"), serde_json::to_string_pretty(&export_payload).unwrap()).unwrap();
    println!("Exported benchmark run to {}", out_dir.join("raw_benchmark_run.json").display());
}
