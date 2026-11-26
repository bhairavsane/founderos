pub mod batch_ingest;
pub mod batch_prep;
pub mod chunking;
pub mod document_parser;
pub mod error;
pub mod file_discovery;
pub mod file_watcher;
pub mod indexing_queue;
pub mod ingestion;
pub mod media_processor;
pub mod progress;
pub mod rag;
pub mod rag_ask;
pub mod rag_formatter;
pub mod retrieval;
pub mod snippet_extract;
pub mod watcher_debouncer;
pub mod watcher_queue;

pub use chunking::{AudioChunker, TextChunker};
pub use document_parser::{DocumentParser, ParsedDocument, ParsedPage};
pub use error::PipelineError;
pub use file_discovery::{detect_mime_type, DiscoveredFile, FileScanner};
pub use file_watcher::{FsChangeEvent, WatchedFolderInfo, WatcherManager};
pub use indexing_queue::IndexingQueue;
pub use ingestion::IngestionPipeline;
pub use media_processor::MediaProcessor;
pub use progress::{
    FileIssue, FileRef, IndexingProgress, IndexingStage, ProgressPublisher, RunState,
};
pub use rag::RAGService;
pub use rag_ask::GroundedAnswer;
pub use rag_formatter::{
    check_evidence_sufficiency, deduplicate_chunks, escape_injection, format_chunk_context,
    sanitize_snippet, EvidenceSufficiency,
};
pub use retrieval::HybridRetriever;
pub use watcher_debouncer::{check_file_stability, is_ignored_path, PathDebouncer};
pub use watcher_queue::{IndexActivityRecord, WatcherQueue};
