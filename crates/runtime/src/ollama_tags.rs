use crate::types::OllamaTagsResponse;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, Instant};

const TAGS_CACHE_TTL: Duration = Duration::from_secs(30);

type TagsCacheMap = HashMap<String, (Instant, Vec<String>)>;
static TAGS_CACHE: OnceLock<RwLock<TagsCacheMap>> = OnceLock::new();

fn cache() -> &'static RwLock<TagsCacheMap> {
    TAGS_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Fetches `/api/tags` with a 30s per-endpoint TTL cache to avoid duplicate status round-trips.
pub async fn fetch_ollama_tags_cached(client: &reqwest::Client, base_url: &str) -> Vec<String> {
    if let Ok(guard) = cache().read() {
        if let Some((fetched_at, names)) = guard.get(base_url) {
            if fetched_at.elapsed() < TAGS_CACHE_TTL {
                return names.clone();
            }
        }
    }

    let url = format!("{base_url}/api/tags");
    let Ok(res) = client.get(&url).timeout(Duration::from_millis(800)).send().await else {
        return Vec::new();
    };
    let Ok(tags) = res.json::<OllamaTagsResponse>().await else {
        return Vec::new();
    };
    let names: Vec<String> = tags.models.into_iter().map(|m| m.name).collect();
    if let Ok(mut guard) = cache().write() {
        guard.insert(base_url.to_string(), (Instant::now(), names.clone()));
    }
    names
}

pub fn invalidate_ollama_tags_cache(base_url: &str) {
    if let Ok(mut guard) = cache().write() {
        if base_url.is_empty() {
            guard.clear();
        } else {
            guard.remove(base_url);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn ollama_tags_cache_dedupes_within_ttl_and_clears_on_invalidate() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let base_url = format!("http://{addr}");

        let server = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf).await;
                let body = r#"{"models":[{"name":"founderos-embed:latest"},{"name":"qwen2.5-coder:3b"}]}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });

        let client = reqwest::Client::new();
        invalidate_ollama_tags_cache(&base_url);

        let first = fetch_ollama_tags_cached(&client, &base_url).await;
        assert_eq!(first, vec!["founderos-embed:latest", "qwen2.5-coder:3b"]);
        let _ = server.await;

        // Listener is closed; second call within 30s must hit cache with zero network requests.
        let second = fetch_ollama_tags_cached(&client, &base_url).await;
        assert_eq!(second, first);

        invalidate_ollama_tags_cache(&base_url);
        let third = fetch_ollama_tags_cached(&client, &base_url).await;
        assert!(third.is_empty(), "Invalidated cache with closed server must re-fetch cleanly");
    }
}
