use thiserror::Error;

#[derive(Debug, Error)]
pub enum FormatError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),

    #[error("unexpected end of data (wanted {wanted} bytes at offset {offset}, had {had})")]
    Truncated {
        offset: u64,
        wanted: usize,
        had: usize,
    },

    #[error("magic mismatch: expected {expected}, found {found}")]
    BadMagic { expected: String, found: String },

    #[error("invalid encoded mesh: {0}")]
    InvalidEncodedMesh(&'static str),

    #[error("invalid message table: {0}")]
    InvalidMessage(&'static str),

    #[error("invalid entity-name resource: {0}")]
    InvalidEntityNames(&'static str),

    #[error("invalid audio: {0}")]
    InvalidAudio(&'static str),

    #[error("invalid texture: {0}")]
    InvalidTexture(&'static str),

    #[error("invalid menu layout: {0}")]
    InvalidMenuLayout(&'static str),

    #[error("invalid area map: {0}")]
    InvalidMap(&'static str),

    #[error("invalid skeleton: {0}")]
    InvalidSkeleton(&'static str),

    #[error("invalid motion: {0}")]
    InvalidMotion(&'static str),

    #[error("invalid character mesh: {0}")]
    InvalidCharacterMesh(&'static str),

    #[error("invalid creation-preview (dancer) data: {0}")]
    InvalidDancer(&'static str),

    #[error("invalid effect program: {0}")]
    InvalidEffect(&'static str),

    #[error("invalid zone event data: {0}")]
    InvalidEvent(&'static str),

    #[error("unsupported version {0} — see docs/research/formats.md for the format matrix")]
    UnsupportedVersion(u32),

    #[error("feature not implemented yet: {0} (Phase 1 work item)")]
    NotImplemented(&'static str),

    #[error("chunk walk: bytes at {offset:#x} are not a 4CC record tag")]
    BadChunkTag { offset: usize },

    #[error("chunk walk: record at {offset:#x} declares unusable region ({declared:#x})")]
    BadChunkRegion { offset: usize, declared: u32 },

    #[error("chunk walk: region of record at {offset:#x} overruns file end by {overrun:#x}")]
    ChunkOverrun { offset: usize, overrun: usize },
}

pub type FormatResult<T> = Result<T, FormatError>;
