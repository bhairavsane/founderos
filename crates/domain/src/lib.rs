pub mod ask;
pub mod asset;
pub mod chunk;
pub mod citation;
pub mod error;
pub mod meeting;
pub mod meeting_proof;
pub mod modality;
pub mod search;
pub mod vector;

pub use ask::{AskStreamEvent, SourceChunk};
pub use asset::{Asset, AssetStatus};
pub use chunk::Chunk;
pub use citation::{Citation, CitationType};
pub use error::DomainError;
pub use meeting::{
    BrainLoadFlashcard, MeetingDossier, MeetingPlatform, MeetingSegment, MeetingStatus,
    MeetingSummaryRow, SpeakerChannel,
};
pub use meeting_proof::{
    ActionProofBundle, CommitmentDirection, CommitmentStatus, ContradictionAlert,
    CurveballRecallCard, QuestionStatus, SubtextAdvisory, TrackedQuestion,
};
pub use modality::Modality;
pub use search::{calculate_rrf_score, MatchType, SearchQuery, SearchResult};
pub use vector::{VectorRecord, VectorSignature};
