//! Errors raised by the educational brute-force search.

use thiserror::Error;

/// Anything that can go wrong while loading targets or running the search.
#[derive(Debug, Error)]
pub enum SearchError {
    /// The target CSV could not be read.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// The target CSV could not be parsed.
    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),

    /// The target CSV is missing the required `address` column.
    #[error("{0}")]
    Usage(String),

    /// The Ctrl+C signal handler could not be installed.
    #[error("failed to install Ctrl+C handler: {0}")]
    Signal(String),
}

/// Convenience alias used throughout the crate.
pub type Result<T> = std::result::Result<T, SearchError>;
