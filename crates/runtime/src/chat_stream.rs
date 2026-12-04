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

#[derive(Debug, Deserialize)]
struct OpenAiStreamLine {
    choices: Option<Vec<OpenAiStreamChoice>>,
}

#[derive(Debug, Deserialize)]
struct OpenAiStreamChoice {
    delta: Option<OpenAiStreamDelta>,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAiStreamDelta {
    content: Option<String>,
}

pub(crate) async fn stream_openai_chat<F>(
    client: &reqwest::Client,
    url: &str,
    api_key: &str,
    body: &serde_json::Value,
    is_cancelled: &AtomicBool,
    mut on_token: F,
) -> Result<String, RuntimeError>
where
    F: FnMut(String),
{
    let mut req = client.post(url).json(body);
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }
    let mut res = req
        .send()
        .await
        .map_err(|e| RuntimeError::OllamaConnection(e.to_string()))?;

    if !res.status().is_success() {
        let status = res.status();
        let err_txt = res.text().await.unwrap_or_default();
        return Err(RuntimeError::Inference(format!("Sidecar chat error {status}: {err_txt}")));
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
            if line.is_empty() || line.starts_with(':') {
                continue;
            }
            let data = line.strip_prefix("data:").map(str::trim).unwrap_or(&line);
            if data == "[DONE]" {
                let cleaned = crate::chat_adapter::clean_model_answer(&full_raw);
                if cleaned.is_empty() && !is_cancelled.load(Ordering::Relaxed) {
                    return Err(RuntimeError::Inference("Model returned an empty response".to_string()));
                }
                return Ok(cleaned);
            }
            if let Ok(parsed) = serde_json::from_str::<OpenAiStreamLine>(data) {
                if let Some(choice) = parsed.choices.and_then(|mut c| c.drain(..).next()) {
                    if let Some(chunk) = choice.delta.and_then(|d| d.content) {
                        process_stream_chunk(
                            &chunk,
                            &mut full_raw,
                            &mut in_think,
                            &mut stop_emitting,
                            &mut on_token,
                        );
                    }
                    if choice.finish_reason.is_some() {
                        break;
                    }
                }
            }
        }
    }

    let cleaned = crate::chat_adapter::clean_model_answer(&full_raw);
    if cleaned.is_empty() && !is_cancelled.load(Ordering::Relaxed) {
        return Err(RuntimeError::Inference("Model returned an empty response".to_string()));
    }
    Ok(cleaned)
}

pub fn is_embed_only_model(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.contains("embed") || l.contains("bge-") || l.contains("e5-") || l.contains("mmproj")
}

pub fn chat_model_priority(name: &str) -> (usize, i32) {
    let l = name.to_ascii_lowercase();
    let tier = if l.contains("nodra-chat") || l.contains("smollm2") {
        99
    } else if l.contains("qwen3") {
        0
    } else if l.contains("qwen2.5") {
        1
    } else if l.contains("gemma3") || l.contains("gemma2") {
        2
    } else if l.contains("llama3") || l.contains("llama-3") || l.contains("llama") {
        3
    } else if l.contains("mistral") || l.contains("deepseek") || l.contains("phi4") || l.contains("qwen") {
        4
    } else {
        5
    };
    (tier, -extract_param_tenths(&l))
}

fn extract_param_tenths(lower_name: &str) -> i32 {
    for part in lower_name.split([':', '-', '_']) {
        if let Some(num) = part.strip_suffix('b') {
            if let Ok(val) = num.parse::<f32>() {
                return (val * 10.0).round() as i32;
            }
        }
    }
    0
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

#[cfg(test)]
mod tests {
    use super::chat_model_priority;

    #[test]
    fn capable_instruct_models_rank_ahead_of_tiny_fallbacks() {
        let mut models = [
            "nodra-chat:latest",
            "smollm2:1.7b",
            "llama3.2:3b",
            "qwen3:4b",
            "qwen3:8b",
            "gemma3:4b",
        ];
        models.sort_by_key(|m| chat_model_priority(m));
        assert_eq!(models[0], "qwen3:8b");
        assert_eq!(models[1], "qwen3:4b");
        assert!(
            models.iter().position(|m| *m == "llama3.2:3b").unwrap()
                < models.iter().position(|m| *m == "nodra-chat:latest").unwrap()
        );
        assert_eq!(models[4], "smollm2:1.7b");
        assert_eq!(models[5], "nodra-chat:latest");
    }
}
