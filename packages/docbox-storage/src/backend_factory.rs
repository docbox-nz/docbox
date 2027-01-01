//! # Backend Factory
//!
//! Factory trait for any factory that can produce [StorageBackend] types

use crate::StorageBackend;

/// Options required to initialize a storage layer
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageLayerOptions {
    /// Name of the storage bucket
    pub bucket_name: String,
}

/// Core functionality that each storage backend factory must implement
pub trait StorageBackendFactory: Send + Sync + 'static {
    /// Create a new layer from the factory
    fn create_layer(&self, options: StorageLayerOptions) -> Box<dyn StorageBackend>;

    /// Create a simple layer for testing purposes
    #[cfg(debug_assertions)]
    fn create_test_layer(&self) -> Box<dyn StorageBackend> {
        self.create_layer(StorageLayerOptions {
            bucket_name: "test".to_string(),
        })
    }

    /// Create a clone of the factory
    fn clone_backend(&self) -> Box<dyn StorageBackendFactory>;
}
