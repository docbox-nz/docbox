use docbox_core::tenant::tenant_options_ext::TenantOptionsExt;
use docbox_database::models::tenant::Tenant;
use docbox_storage::StorageLayer;
use docbox_storage_test_supports::rustfs::{test_rustfs_container, test_storage_factory};
use testcontainers::{ContainerAsync, GenericImage};

#[allow(dead_code)]
pub async fn test_tenant_storage(tenant: &Tenant) -> (StorageLayer, ContainerAsync<GenericImage>) {
    let storage_container = test_rustfs_container().await;
    let storage = test_storage_factory(&storage_container).await;
    let storage = storage.create_layer(tenant.storage_layer_options());
    storage.create_bucket().await.unwrap();

    let migrations = storage.get_pending_migrations(vec![]).await.unwrap();
    for migration in migrations {
        storage.apply_migration(&migration).await.unwrap();
    }

    (storage, storage_container)
}
