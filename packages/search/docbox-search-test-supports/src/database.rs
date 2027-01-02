use std::sync::Arc;

use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_database_test_supports::{
    DatabaseContainer, create_test_tenant_full,
    database_pool::{create_test_database_pool_cache, test_database_prepare},
    test_database_container, test_tenant,
};
use docbox_search::{SearchIndex, SearchIndexFactory};
use docbox_search_database::{DatabaseSearchConfig, DatabaseSearchIndexFactory};
use docbox_secrets::SecretsManager;
use docbox_secrets_memory::MemorySecretManager;

use crate::test_apply_search_index_migrations;

pub async fn test_tenant_database_prepare() -> (DatabaseContainer, Arc<DatabasePoolCache>) {
    let db_container: DatabaseContainer = test_database_container().await;
    let secrets: Box<dyn SecretsManager> = Box::new(MemorySecretManager::default());
    let pool: Arc<DatabasePoolCache> =
        create_test_database_pool_cache(secrets.as_ref(), &db_container).await;

    (db_container, pool)
}

pub fn test_database_search(pool: Arc<DatabasePoolCache>) -> Box<dyn SearchIndexFactory> {
    Box::new(
        DatabaseSearchIndexFactory::from_config(pool, DatabaseSearchConfig::default()).unwrap(),
    )
}

/// Ensure [`docbox_database_test_supports::create_test_tenant_full`] is used to construct a real tenant and
/// tenant database before using this
pub async fn test_tenant_database_search(
    pool: &DatabasePoolCache,
    search: &dyn SearchIndexFactory,
    tenant: &Tenant,
) -> Box<dyn SearchIndex> {
    let search = search.create_search_index(tenant);
    search.create_index().await.unwrap();
    test_apply_search_index_migrations(pool, tenant, search.as_ref()).await;
    search
}

pub async fn database_search_test_harness() -> (
    Box<dyn SearchIndex>,
    Tenant,
    Arc<DatabasePoolCache>,
    DatabaseContainer,
) {
    let (pool, db_container) = test_database_prepare().await;

    let tenant = test_tenant();
    let (tenant, _) = create_test_tenant_full(&pool, &tenant).await;

    let search = test_database_search(pool.clone());
    let search = test_tenant_database_search(&pool, search.as_ref(), &tenant).await;

    (search, tenant, pool, db_container)
}
