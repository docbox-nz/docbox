//! # Backend Factory
//!
//! Factory trait for any factory that can produce [StorageBackend] types

use crate::Storage;

/// Options required to initialize a storage layer
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageOptions {
    /// Name of the storage bucket
    pub bucket_name: String,
}

/// Core functionality that each storage backend factory must implement
pub trait StorageFactory: Send + Sync + 'static {
    /// Create a new layer from the factory
    fn create_storage(&self, options: StorageOptions) -> Box<dyn Storage>;

    /// Create a simple layer for testing purposes
    #[cfg(debug_assertions)]
    fn create_test_storage(&self) -> Box<dyn Storage> {
        self.create_storage(StorageOptions {
            bucket_name: "test".to_string(),
        })
    }

    /// Create a clone of the factory
    fn boxed_clone(&self) -> Box<dyn StorageFactory>;
}
