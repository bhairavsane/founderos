pub mod bench_fixture;
pub mod clipboard_store;
pub mod error;
pub mod fts;
pub mod meeting_queries;
pub mod meeting_store;
pub mod mmap_vector_store;
pub mod repository;
pub mod rss_probe;
pub mod sqlite;
pub mod sqlite_batch;
pub mod sqlite_cleanup;
pub mod sqlite_embed_cache;
pub mod sqlite_folders;
pub mod sqlite_hydrate;
pub mod sqlite_library;
pub mod sqlite_pdf_cleanup;
pub mod sqlite_pending;
pub mod sqlite_vectors;
pub mod storage_budget;
pub mod vector_ann;
pub mod vector_index;
pub mod vector_quant;
pub mod vector_rebuild;
pub mod vector_rescore;
pub mod vector_store;

pub use bench_fixture::{build_seeded_slab_pair, generate_mrl_vector, generate_query_vector};
pub use clipboard_store::{
    compute_content_hash, harden_sqlite_permissions, truncate_utf8_bytes, MemoryItem,
    MAX_CLIPBOARD_TEXT_BYTES, MEMORY_ID_NAMESPACE_BIT,
};
pub use error::StorageError;
pub use mmap_vector_store::MmapVectorStore;
pub use repository::{VectorRepository, VectorSearchResult};
pub use rss_probe::current_rss_bytes;
pub use sqlite::{ChunkLocation, SqliteStorage};
pub use sqlite_batch::IndexedAssetState;
pub use sqlite_embed_cache::hash_chunk_text;
pub use sqlite_folders::{FolderSummary, LibrarySummary};
pub use sqlite_hydrate::ChunkHydrationMap;
pub use sqlite_library::{AssetPage, CleanupReport};
pub use sqlite_pending::PendingEmbedChunk;
pub use storage_budget::{StorageBudgetManager, StorageUsage, DEFAULT_STORAGE_BUDGET_BYTES};
pub use vector_ann::MmapFlatIndex;
pub use vector_index::{hash_model_id, IndexError, IndexHeader, SearchHit, VectorIndex};
pub use vector_rebuild::chunk_uuid_to_u64;
pub use vector_store::InMemoryVectorStore;
