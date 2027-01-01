use docbox_storage::StorageLayerError;

use crate::S3StorageLayer;

#[async_trait::async_trait]
trait StorageMigration {
    async fn migrate(&self, layer: &S3StorageLayer) -> Result<(), StorageLayerError>;
}

mod m1_storage_lifecycle_rules;

const MIGRATIONS: &[(&str, &'static dyn StorageMigration)] = &[(
    "m1_storage_lifecycle_rules",
    &m1_storage_lifecycle_rules::Migration,
)];

pub fn get_pending_migrations(applied_names: &[String]) -> Vec<String> {
    MIGRATIONS
        .iter()
        .map(|(name, _migration)| name.to_string())
        .filter(|name| !applied_names.contains(name))
        .collect()
}

pub async fn apply_migration(layer: &S3StorageLayer, name: &str) -> Result<(), StorageLayerError> {
    let migration = MIGRATIONS
        .iter()
        .find(|(migration_name, _migration)| *migration_name == name);

    if let Some((_migration_name, migration)) = migration {
        migration.migrate(layer).await?;
    }

    Ok(())
}
