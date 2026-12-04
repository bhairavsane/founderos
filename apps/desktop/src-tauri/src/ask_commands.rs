use crate::dto::{ActiveAskStreams, SelectedChatModel};
use nodra_domain::AskStreamEvent;
use nodra_pipeline::{HybridRetriever, RAGService};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{ipc::Channel, Manager};

#[tauri::command]
pub async fn ask_stream(
    app: tauri::AppHandle,
    request_id: String,
    question: String,
    model_name: Option<String>,
    history: Option<Vec<(String, String)>>,
    on_event: Channel<AskStreamEvent>,
) -> Result<(), String> {
    let retriever = app.state::<Arc<HybridRetriever>>();
    let active_streams = app.state::<ActiveAskStreams>();
    let selected_chat_model = app.state::<SelectedChatModel>();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut map = active_streams.0.lock().map_err(|e| e.to_string())?;
        map.insert(request_id.clone(), cancel_flag.clone());
    }

    let chosen_model = model_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| selected_chat_model.0.read().ok().and_then(|g| g.clone()))
        .unwrap_or_else(|| "auto".to_string());

    let shared_cfg = app.state::<nodra_runtime::SharedInferenceConfig>();
    let adapter = Arc::new(nodra_runtime::UnifiedChatAdapter::new(
        shared_cfg.inner().clone(),
        crate::OLLAMA_BASE_URL.to_string(),
    ));
    let rag = RAGService::with_chat_adapter(retriever.inner().clone(), adapter);
    let req_id = request_id.clone();
    let streams = active_streams.inner().clone();

    let hist = history.unwrap_or_default();
    tokio::spawn(async move {
        let started = std::time::Instant::now();
        crate::app_logger::log_event("INFO", "ask", &format!("Ask stream started (model={chosen_model})"));
        let res = rag
            .ask_stream_with_context(&question, &chosen_model, &hist, cancel_flag, |event| {
                on_event
                    .send(event)
                    .map_err(|e| nodra_pipeline::PipelineError::Search(e.to_string()))
            })
            .await;

        match res {
            Ok(()) => crate::app_logger::log_event("INFO", "ask", &format!("Ask stream finished in {:.2}s", started.elapsed().as_secs_f32())),
            Err(e) => {
                crate::app_logger::log_event("ERROR", "ask", &format!("Ask stream failed: {e}"));
                let _ = on_event.send(AskStreamEvent::Error {
                    code: "INTERNAL_ERROR".to_string(),
                    message: e.to_string(),
                });
            }
        }

        if let Ok(mut map) = streams.0.lock() {
            map.remove(&req_id);
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn cancel_ask(
    request_id: String,
    active_streams: tauri::State<'_, ActiveAskStreams>,
) -> Result<(), String> {
    let map = active_streams.0.lock().map_err(|e| e.to_string())?;
    if let Some(flag) = map.get(&request_id) {
        flag.store(true, Ordering::SeqCst);
    }
    Ok(())
}
