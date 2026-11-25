pub mod error;
pub mod fts;
pub mod repository;
pub mod sqlite;
pub mod sqlite_batch;
pub mod sqlite_vectors;
pub mod storage_budget;
pub mod vector_store;

pub use error::StorageError;
pub use repository::{VectorRepository, VectorSearchResult};
pub use sqlite::{ChunkLocation, SqliteStorage};
pub use sqlite_batch::IndexedAssetState;
pub use storage_budget::{StorageBudgetManager, StorageUsage, DEFAULT_STORAGE_BUDGET_BYTES};
pub use vector_store::InMemoryVectorStore;
