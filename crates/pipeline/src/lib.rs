pub mod archive_export;
pub mod batch_ingest;
pub mod batch_prep;
pub mod batch_workers;
pub mod chunking;
pub mod document_parser;
pub mod embed_batch;
pub mod error;
pub mod file_discovery;
pub mod file_watcher;
pub mod indexing_queue;
pub mod ingest_media;
pub mod ingestion;
pub mod mail_parser;
pub mod media_processor;
pub mod meeting_claims;
pub mod meeting_compiler;
pub mod meeting_questions;
pub mod meeting_subtext;
pub mod notion_local;
pub mod ocria_hook;
pub mod pdf_flate;
pub mod pdf_parser;
pub mod pdf_text_clean;
pub mod pending_backfill;
pub mod progress;
pub mod rag;
pub mod rag_ask;
pub mod rag_context;
pub mod rag_formatter;
pub mod rag_grounding;
pub mod ranking;
pub mod retrieval;
pub mod retrieval_lexical;
pub mod retrieval_semantic;
pub mod snippet_extract;
pub mod structured_formats;
pub mod version_lineage;
pub mod watcher_debouncer;
pub mod watcher_filter;
pub mod watcher_ingest;
pub mod watcher_queue;
pub mod watcher_service;
pub mod zip_containers;
pub mod zip_office;
pub mod zip_xlsx;

pub use chunking::{AudioChunker, TextChunker};
pub use document_parser::{DocumentParser, ParsedDocument, ParsedPage};
pub use error::PipelineError;
pub use file_discovery::{detect_mime_type, is_sql_dump_or_backup, DiscoveredFile, FileScanner};
pub use file_watcher::{FsChangeEvent, WatchedFolderInfo, WatcherManager};
pub use indexing_queue::IndexingQueue;
pub use ingestion::IngestionPipeline;
pub use media_processor::MediaProcessor;
pub use pdf_parser::{
    count_pdf_pages_from_bytes, count_pdf_pages_from_file, is_raw_pdf_syntax, sanitize_pdf_excerpt,
};
pub use pdf_text_clean::clean_pdf_metadata_noise;
pub use pending_backfill::backfill_with_backoff;
pub use progress::{
    FileIssue, FileRef, IndexingProgress, IndexingStage, ProgressPublisher, RunState,
};
pub use rag::RAGService;
pub use rag_ask::GroundedAnswer;
pub use rag_formatter::{
    check_evidence_sufficiency, deduplicate_chunks, escape_injection, format_chunk_context,
    sanitize_snippet, EvidenceSufficiency,
};
pub use rag_grounding::{evaluate_ask_grounding, looks_like_refusal};
pub use retrieval::{HybridRetriever, SearchHit, SemanticOutcome};
pub use watcher_debouncer::{check_file_stability, is_ignored_path, PathDebouncer};
pub use watcher_filter::{
    discover_watch_tree, is_cloud_stub_metadata, is_cloud_stub_path, is_founderos_internal_path,
    is_macos_dataless_flags, is_windows_cloud_stub_attrs, MACOS_SF_DATALESS,
    WIN_FILE_ATTRIBUTE_OFFLINE, WIN_FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
    WIN_FILE_ATTRIBUTE_RECALL_ON_OPEN,
};
pub use watcher_queue::{
    classify_folder_priority, DebouncedWatchQueue, IndexActivityRecord, ReadyWatchEvent,
    WatchOpKind, WatchPriority, WatcherQueue,
};
pub use watcher_service::WatcherService;
