use crate::dto::ActiveAskStreams;
use founderos_domain::AskStreamEvent;
use founderos_pipeline::{HybridRetriever, RAGService};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::ipc::Channel;

#[tauri::command]
pub async fn ask_stream(
    request_id: String,
    question: String,
    on_event: Channel<AskStreamEvent>,
    retriever: tauri::State<'_, Arc<HybridRetriever>>,
    active_streams: tauri::State<'_, ActiveAskStreams>,
) -> Result<(), String> {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut map = active_streams.0.lock().map_err(|e| e.to_string())?;
        map.insert(request_id.clone(), cancel_flag.clone());
    }

    let adapter = Arc::new(founderos_runtime::OllamaChatAdapter::new(
        "http://127.0.0.1:11434".to_string(),
    ));
    let rag = RAGService::with_chat_adapter(retriever.inner().clone(), adapter);
    let req_id = request_id.clone();
    let streams = active_streams.inner().clone();

    tokio::spawn(async move {
        let res = rag
            .ask_stream(&question, cancel_flag, |event| {
                on_event.send(event).map_err(|e| {
                    founderos_pipeline::PipelineError::Search(e.to_string())
                })
            })
            .await;

        if let Err(e) = res {
            let _ = on_event.send(AskStreamEvent::Error {
                code: "INTERNAL_ERROR".to_string(),
                message: e.to_string(),
            });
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
