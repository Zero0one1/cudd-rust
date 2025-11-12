//! Error types for CUDD operations.

/// Result type for CUDD operations.
pub type Result<T> = std::result::Result<T, CuddError>;

/// Errors that can occur during CUDD operations.
#[derive(Debug, Clone, thiserror::Error)]
pub enum CuddError {
    /// Out of memory error
    #[error("out of memory")]
    OutOfMemory,

    /// Too many nodes in the diagram
    #[error("too many nodes: {0}")]
    TooManyNodes(usize),

    /// Maximum memory limit exceeded
    #[error("maximum memory exceeded: {current} > {max}")]
    MaxMemoryExceeded {
        /// Current memory usage
        current: usize,
        /// Maximum allowed memory
        max: usize,
    },

    /// Operation timeout
    #[error("operation timeout expired")]
    TimeoutExpired,

    /// Invalid argument provided
    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    /// Invalid variable index
    #[error("invalid variable index: {0}")]
    InvalidVariable(u32),

    /// Invalid node reference
    #[error("invalid node reference")]
    InvalidNode,

    /// Reordering failed
    #[error("variable reordering failed: {0}")]
    ReorderingFailed(String),

    /// Cache error
    #[error("cache error: {0}")]
    CacheError(String),

    /// Internal error (should not happen)
    #[error("internal error: {0}")]
    InternalError(String),

    /// I/O error (for serialization)
    #[error("I/O error: {0}")]
    Io(String),

    /// Feature not yet implemented
    #[error("not implemented: {0}")]
    NotImplemented(String),
}

impl CuddError {
    /// Create an internal error with a message
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::InternalError(msg.into())
    }

    /// Create an invalid argument error with a message
    pub fn invalid_arg(msg: impl Into<String>) -> Self {
        Self::InvalidArgument(msg.into())
    }
}
