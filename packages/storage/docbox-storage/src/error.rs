//! # Error
//!
//! Error handling related traits

use std::error::Error;

/// Trait implemented by errors from storage backends
pub trait StorageBackendError: Send + Sync + Error + 'static {}

/// Map from a concrete error type impl to the boxed dynamic type erased version
pub fn map_box_error<E: StorageBackendError>(error: E) -> Box<dyn StorageBackendError> {
    Box::new(error)
}

/// Errors that can occur when using a storage layer
#[derive(Debug, thiserror::Error)]
pub enum StorageLayerError {
    /// Error from an underlying layer
    #[error("{0}")]
    Layer(Box<dyn StorageBackendError>),

    /// Error collecting streamed response bytes
    #[error("failed to collect file contents")]
    CollectBytes,
}

impl<E: StorageBackendError> From<E> for StorageLayerError {
    fn from(value: E) -> Self {
        StorageLayerError::Layer(Box::new(value))
    }
}
