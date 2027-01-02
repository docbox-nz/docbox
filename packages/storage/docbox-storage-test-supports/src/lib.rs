use docbox_storage::{Storage, StorageFactory, StorageOptions};

pub mod rustfs;

/// Extension for [StorageFactory] to create a simple default configuration
/// for testing purposes
pub trait StorageFactoryTestExt {
    /// Create a simple layer for testing purposes
    fn create_test_storage(&self) -> Box<dyn Storage>;
}

impl StorageFactoryTestExt for Box<dyn StorageFactory> {
    /// Create a simple layer for testing purposes
    fn create_test_storage(&self) -> Box<dyn Storage> {
        self.create_storage(StorageOptions {
            bucket_name: "test".to_string(),
        })
    }
}
