use nodra_domain::Modality;
use nodra_runtime::{
    ChatAdapter, HybridInferenceProvider, InferenceProvider, SharedInferenceConfig,
    SidecarChatAdapter, SidecarEmbeddingAdapter, SidecarEndpoint, TaskType, UnifiedChatAdapter,
};
use std::sync::atomic::AtomicBool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn spawn_mock_sidecar(expected_auth: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 16 * 1024];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let lower = req.to_ascii_lowercase();
                let auth_ok = lower.contains(&format!("authorization: bearer {expected_auth}").to_ascii_lowercase());
                if !auth_ok {
                    let resp = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 12\r\n\r\nunauthorized";
                    let _ = sock.write_all(resp.as_bytes()).await;
                    return;
                }

                if req.starts_with("POST /v1/embeddings ") {
                    let vec768: Vec<f32> = (0..768).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect();
                    let is_batch = req.contains("chunk two");
                    let data = if is_batch {
                        serde_json::json!([
                            { "index": 1, "embedding": vec768 },
                            { "index": 0, "embedding": vec768 }
                        ])
                    } else {
                        serde_json::json!([
                            { "index": 0, "embedding": vec768 }
                        ])
                    };
                    let body = serde_json::json!({ "data": data }).to_string();
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                } else if req.starts_with("POST /v1/chat/completions ") {
                    if req.contains("\"stream\":true") {
                        let sse = concat!(
                            "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"},\"finish_reason\":null}]}\n\n",
                            "data: {\"choices\":[{\"delta\":{\"content\":\"from sidecar [1].\"},\"finish_reason\":null}]}\n\n",
                            "data: [DONE]\n\n"
                        );
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{}",
                            sse.len(),
                            sse
                        );
                        let _ = sock.write_all(resp.as_bytes()).await;
                    } else {
                        let body = serde_json::json!({
                            "choices": [{
                                "message": { "role": "assistant", "content": "Direct answer [1]." }
                            }]
                        })
                        .to_string();
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = sock.write_all(resp.as_bytes()).await;
                    }
                }
            });
        }
    });
    format!("http://127.0.0.1:{}", addr.port())
}

#[tokio::test]
async fn sidecar_provider_embeds_text_batch_and_image_with_bearer_auth() {
    let base_url = spawn_mock_sidecar("secret-token").await;
    let shared = SharedInferenceConfig::default();
    shared.set_sidecar(Some(SidecarEndpoint {
        base_url: base_url.clone(),
        api_key: "secret-token".into(),
        embed_model: Some("embeddinggemma-2-740m-q8_0".into()),
        has_mmproj: true,
        chat_models: vec!["smollm2-1.7b-instruct-q4_k_m".into()],
    }));

    let provider = HybridInferenceProvider::with_shared_config(
        "cpu",
        shared,
        "http://127.0.0.1:9",
        "nodra-embed",
    );
    assert_eq!(provider.capabilities().len(), 4);

    let batch = provider
        .embed_text_batch(&["chunk one".into(), "chunk two".into()], TaskType::DocumentChunk)
        .await
        .expect("batch embed must route to sidecar");
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].len(), 768);

    let img = provider
        .embed(b"\x89PNG\r\n\x1a\n", Modality::Image, TaskType::DocumentChunk)
        .await
        .expect("image embed must route to sidecar");
    assert_eq!(img.len(), 768);

    // Wrong auth must fail closed
    let bad = SidecarEmbeddingAdapter::with_auth(base_url, "embeddinggemma-2-740m-q8_0".into(), "wrong".into(), false);
    assert!(bad.embed_text_batch(&["hi".into()], true).await.is_err());
}

#[tokio::test]
async fn sidecar_and_unified_chat_adapter_stream_openai_sse() {
    let base_url = spawn_mock_sidecar("chat-token").await;
    let sc = SidecarChatAdapter::new(
        base_url.clone(),
        "chat-token".into(),
        vec!["smollm2-1.7b-instruct-q4_k_m".into()],
    );
    let direct = sc
        .generate_answer("auto", "What?", &["doc.md: hello".into()], &[], &[])
        .await
        .unwrap();
    assert_eq!(direct, "Direct answer [1].");

    let shared = SharedInferenceConfig::default();
    shared.set_sidecar(Some(SidecarEndpoint {
        base_url,
        api_key: "chat-token".into(),
        embed_model: None,
        has_mmproj: false,
        chat_models: vec!["smollm2-1.7b-instruct-q4_k_m".into()],
    }));
    let unified = UnifiedChatAdapter::new(shared, "http://127.0.0.1:9".into());
    let cancel = AtomicBool::new(false);
    let mut streamed = String::new();
    let model = unified
        .generate_answer_stream("auto", "What?", &["doc.md: hello".into()], &[], &cancel, &mut |tok| {
            streamed.push_str(&tok);
        })
        .await
        .unwrap();
    assert_eq!(model, "smollm2-1.7b-instruct-q4_k_m");
    assert_eq!(streamed, "Hello from sidecar [1].");
}

#[cfg(unix)]
#[tokio::test]
async fn sidecar_health_check_fails_fast_when_process_exits() {
    let mut server = nodra_runtime::SidecarServer::new(
        std::path::PathBuf::from("/usr/bin/true"),
        std::path::PathBuf::from("unused.gguf"),
        None,
    )
    .expect("ephemeral port should bind");
    server.start().expect("spawning /usr/bin/true should succeed");
    let t0 = std::time::Instant::now();
    let healthy = server.wait_until_healthy(std::time::Duration::from_secs(10)).await;
    assert!(!healthy, "exited process must not report healthy");
    assert!(
        t0.elapsed() < std::time::Duration::from_secs(2),
        "health check should fail fast on process exit instead of waiting 10s (elapsed {:?})",
        t0.elapsed()
    );
}
