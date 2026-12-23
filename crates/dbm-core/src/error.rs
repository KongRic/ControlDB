use thiserror::Error;

/// Unified error type across all DBM drivers and storage layers.
#[derive(Debug, Error)]
pub enum DbmError {
    #[error("Connection failed: {0}")]
    Connection(String),

    #[error("Query execution failed: {0}")]
    Query(String),

    #[error("Configuration storage error: {0}")]
    Storage(String),

    #[error("Unsupported feature: {0}")]
    Unsupported(String),
}

pub type DbmResult<T> = Result<T, DbmError>;
