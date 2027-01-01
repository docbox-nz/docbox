use docbox_storage::StorageLayerError;

use crate::S3StorageLayer;

#[async_trait::async_trait]
pub trait StorageMigration {
    async fn migrate(&self, layer: &S3StorageLayer) -> Result<(), StorageLayerError>;
}

pub mod m1_storage_lifecycle_rules;

pub const MIGRATIONS: &[(&str, &'static dyn StorageMigration)] = &[(
    "m1_storage_lifecycle_rules",
    &m1_storage_lifecycle_rules::Migration,
)];
