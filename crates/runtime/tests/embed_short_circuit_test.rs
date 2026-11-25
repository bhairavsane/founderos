use founderos_runtime::{EmbeddingAdapter, OllamaEmbeddingAdapter};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn test_media_501_short_circuits_without_tags_or_repeat_requests() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let embed_hits = Arc::new(AtomicUsize::new(0));
    let tags_hits = Arc::new(AtomicUsize::new(0));

    let e_cnt = embed_hits.clone();
    let t_cnt = tags_hits.clone();
    let server = tokio::spawn(async move {
        for _ in 0..8 {
            let Ok((mut sock, _)) = listener.accept().await else { break };
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.contains("/api/tags") {
                t_cnt.fetch_add(1, Ordering::SeqCst);
                let _ = sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 13\r\n\r\n{\"models\":[]}").await;
            } else {
                e_cnt.fetch_add(1, Ordering::SeqCst);
                let _ = sock.write_all(b"HTTP/1.1 501 Not Implemented\r\nContent-Length: 0\r\n\r\n").await;
            }
        }
    });

    let adapter = OllamaEmbeddingAdapter::new(format!("http://{addr}"), "founderos-embed".into());
    for _ in 0..5 {
        let _ = adapter.embed_image(b"PNG_FAKE_BYTES", false).await;
    }

    server.abort();
    assert_eq!(embed_hits.load(Ordering::SeqCst), 1, "501 media failure must short-circuit after first attempt");
    assert_eq!(tags_hits.load(Ordering::SeqCst), 0, "501 must never trigger GET /api/tags fallback scan");
}
