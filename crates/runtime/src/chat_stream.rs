use crate::error::RuntimeError;
use crate::types::OllamaChatRequest;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Deserialize)]
struct StreamLine {
    message: Option<StreamMessage>,
    done: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct StreamMessage {
    content: Option<String>,
}

pub(crate) async fn stream_ollama_chat<F>(
    client: &reqwest::Client,
    url: &str,
    req: &OllamaChatRequest,
    is_cancelled: &AtomicBool,
    mut on_token: F,
) -> Result<String, RuntimeError>
where
    F: FnMut(String),
{
    let mut res = client
        .post(url)
        .json(req)
        .send()
        .await
        .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?;

    if !res.status().is_success() {
        let status = res.status();
        let err_txt = res.text().await.unwrap_or_default();
        return Err(RuntimeError::Inference(format!("Chat error {status}: {err_txt}")));
    }

    let mut line_buf = String::new();
    let mut full_raw = String::new();
    let mut in_think = false;
    let mut stop_emitting = false;

    while let Some(bytes) = res
        .chunk()
        .await
        .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?
    {
        if is_cancelled.load(Ordering::Relaxed) {
            break;
        }
        line_buf.push_str(&String::from_utf8_lossy(&bytes));
        while let Some(pos) = line_buf.find('\n') {
            let line = line_buf[..pos].trim().to_string();
            line_buf.drain(..=pos);
            if line.is_empty() {
                continue;
            }
            if let Ok(parsed) = serde_json::from_str::<StreamLine>(&line) {
                if let Some(msg) = parsed.message {
                    if let Some(chunk) = msg.content {
                        process_stream_chunk(
                            &chunk,
                            &mut full_raw,
                            &mut in_think,
                            &mut stop_emitting,
                            &mut on_token,
                        );
                    }
                }
                if parsed.done == Some(true) {
                    return Ok(crate::chat_adapter::clean_model_answer(&full_raw));
                }
            }
        }
    }

    if !line_buf.trim().is_empty() {
        if let Ok(parsed) = serde_json::from_str::<StreamLine>(line_buf.trim()) {
            if let Some(chunk) = parsed.message.and_then(|m| m.content) {
                process_stream_chunk(
                    &chunk,
                    &mut full_raw,
                    &mut in_think,
                    &mut stop_emitting,
                    &mut on_token,
                );
            }
        }
    }

    let cleaned = crate::chat_adapter::clean_model_answer(&full_raw);
    if cleaned.is_empty() {
        return Err(RuntimeError::Inference("Model returned an empty response".to_string()));
    }
    Ok(cleaned)
}

pub(crate) fn is_embed_only_model(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.contains("embed") || l.contains("bge-") || l.contains("e5-") || l.contains("mmproj")
}

pub(crate) fn chat_model_priority(name: &str) -> usize {
    let l = name.to_ascii_lowercase();
    let prefs = [
        "llama3.2:3b",
        "llama3.2",
        "qwen2.5:3b",
        "qwen2.5-coder:3b",
        "qwen2.5",
        "founderos-chat",
        "smollm2",
        "llama",
        "qwen3",
        "qwen",
    ];
    prefs.iter().position(|p| l.contains(p)).unwrap_or(prefs.len())
}

pub(crate) fn strip_think_blocks(input: &str) -> String {
    let mut out = input.to_string();
    while let Some(start) = out.find("<think>") {
        if let Some(end_rel) = out[start..].find("</think>") {
            out.replace_range(start..start + end_rel + "</think>".len(), "");
        } else {
            out.truncate(start);
            break;
        }
    }
    out
}

fn process_stream_chunk<F>(
    chunk: &str,
    full_raw: &mut String,
    in_think: &mut bool,
    stop_emitting: &mut bool,
    on_token: &mut F,
) where
    F: FnMut(String),
{
    if *stop_emitting {
        return;
    }
    full_raw.push_str(chunk);
    if chunk.contains("<think>") {
        *in_think = true;
    }
    if *in_think {
        if let Some(end_idx) = chunk.find("</think>") {
            *in_think = false;
            let after = &chunk[end_idx + "</think>".len()..];
            if !after.trim().is_empty() {
                on_token(after.to_string());
            }
        }
        return;
    }
    if crate::chat_adapter::contains_stop_heading(full_raw) {
        *stop_emitting = true;
        return;
    }
    if !chunk.is_empty() {
        on_token(chunk.to_string());
    }
}
