use crate::tap_policy::{validate_tap_request, TapIngestPayload, MAX_TAP_BODY_BYTES};
use founderos_pipeline::IngestionPipeline;
use serde::Serialize;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TapServerState {
    pub port: u16,
    pub token: String,
}

pub fn start_tap_server(pipeline: Arc<IngestionPipeline>) -> TapServerState {
    let token = uuid::Uuid::new_v4().simple().to_string();
    let listener = match std::net::TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(_) => return TapServerState::default(),
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let _ = listener.set_nonblocking(true);
    let tok_srv = token.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(async_listener) = TcpListener::from_std(listener) else { return; };
        loop {
            let Ok((stream, _)) = async_listener.accept().await else { continue; };
            let (p, t) = (pipeline.clone(), tok_srv.clone());
            tokio::spawn(async move { handle_connection(stream, p, t).await; });
        }
    });
    TapServerState { port, token }
}

async fn handle_connection(mut stream: TcpStream, pipeline: Arc<IngestionPipeline>, token: String) {
    let mut buf = vec![0u8; 8192];
    let Ok(mut n) = stream.read(&mut buf).await else { return; };
    if n == 0 { return; }
    let mut raw = buf[..n].to_vec();
    while !raw.windows(4).any(|w| w == b"\r\n\r\n") && raw.len() < 16_384 {
        let Ok(m) = stream.read(&mut buf).await else { return; };
        if m == 0 { break; }
        raw.extend_from_slice(&buf[..m]);
    }
    let Some(hdr_end) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        write_http(&mut stream, 400, "Bad Request").await;
        return;
    };
    let hdr_str = String::from_utf8_lossy(&raw[..hdr_end]);
    let first_line = hdr_str.lines().next().unwrap_or("");
    if first_line.starts_with("OPTIONS ") {
        write_http(&mut stream, 204, "").await;
        return;
    }
    if !first_line.starts_with("POST /v1/tap") {
        write_http(&mut stream, 404, "Not Found").await;
        return;
    }
    let content_len = header_value(&hdr_str, "Content-Length").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    if content_len == 0 || content_len > MAX_TAP_BODY_BYTES {
        write_http(&mut stream, 400, "Invalid Content-Length").await;
        return;
    }
    let mut body = raw[hdr_end + 4..].to_vec();
    while body.len() < content_len {
        let Ok(m) = stream.read(&mut buf).await else { return; };
        if m == 0 { break; }
        n = m.min(content_len - body.len());
        body.extend_from_slice(&buf[..n]);
    }
    let auth = header_value(&hdr_str, "Authorization");
    let Ok(payload) = serde_json::from_slice::<TapIngestPayload>(&body[..content_len.min(body.len())]) else {
        write_http(&mut stream, 400, "Invalid JSON").await;
        return;
    };
    match validate_tap_request(&token, auth.as_deref(), &payload) {
        Ok(bundle) => match pipeline.ingest_virtual_bundles(&[bundle]).await {
            Ok(c) => write_http(&mut stream, 200, &format!(r#"{{"ingested":{c}}}"#)).await,
            Err(_) => write_http(&mut stream, 500, "Ingestion failed").await,
        },
        Err((code, msg)) => write_http(&mut stream, code, msg).await,
    }
}

fn header_value(hdrs: &str, name: &str) -> Option<String> {
    hdrs.lines().skip(1).find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string())
    })
}

async fn write_http(stream: &mut TcpStream, code: u16, body: &str) {
    let reason = match code { 200 => "OK", 204 => "No Content", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", _ => "Error" };
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Authorization, Content-Type\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;
}
