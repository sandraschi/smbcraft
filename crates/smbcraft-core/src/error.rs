use thiserror::Error;

/// Typed domain errors for SMBCraft L1 core operations.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SmbError {
    #[error("Entity not found: '{0}'")]
    NotFound(String),

    #[error("Invalid input: {0}")]
    Validation(String),

    #[error("Serialization failed: {0}")]
    Serialization(String),

    #[error("IO error: {0}")]
    Io(String),

    #[error("Database error: {0}")]
    Database(String),

    /// The database holds changes this program has not loaded; writing now
    /// would erase them.
    #[error("Not saved, another program changed the data: {0}")]
    Stale(String),

    #[error("Access denied: {0}")]
    Forbidden(String),
}

impl From<rusqlite::Error> for SmbError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Database(err.to_string())
    }
}
