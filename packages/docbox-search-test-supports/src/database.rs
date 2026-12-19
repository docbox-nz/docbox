use std::sync::Arc;

use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_database_test_supports::{
    DatabaseContainer, create_test_tenant_full, database_pool::create_test_database_pool_cache,
    init_test_root_database, test_database_container,
};
use docbox_search::{
    DatabaseSearchConfig, DatabaseSearchIndexFactory, SearchIndexFactory, TenantSearchIndex,
};
use docbox_secrets::memory::MemorySecretManager;

pub async fn test_tenant_database_prepare() -> (DatabaseContainer, Arc<DatabasePoolCache>) {
    let db_container: DatabaseContainer = test_database_container().await;
    let secrets = docbox_secrets::SecretManager::Memory(MemorySecretManager::default());
    let pool: Arc<DatabasePoolCache> =
        create_test_database_pool_cache(&secrets, &db_container).await;

    (db_container, pool)
}

pub async fn test_database_search() -> (
    SearchIndexFactory,
    Arc<DatabasePoolCache>,
    DatabaseContainer,
) {
    let (db_container, pool) = test_tenant_database_prepare().await;

    let root_db = pool.get_root_pool().await.unwrap();
    init_test_root_database(&root_db).await;

    let search =
        DatabaseSearchIndexFactory::from_config(pool.clone(), DatabaseSearchConfig::default())
            .map(SearchIndexFactory::Database)
            .unwrap();

    (search, pool, db_container)
}
pub async fn test_tenant_database_search(
    tenant: &Tenant,
) -> (TenantSearchIndex, Arc<DatabasePoolCache>, DatabaseContainer) {
    let (search, pool, db_container) = test_database_search().await;
    let (tenant, tenant_db) = create_test_tenant_full(&pool, tenant).await;
    let search = search.create_search_index(&tenant);

    {
        let root_db = pool.get_root_pool().await.unwrap();
        let mut root_trans = root_db.begin().await.unwrap();
        let mut trans = tenant_db.begin().await.unwrap();

        search
            .apply_migrations(&tenant, &mut root_trans, &mut trans, None)
            .await
            .unwrap();

        trans.commit().await.unwrap();
        root_trans.commit().await.unwrap();
    }

    (search, pool, db_container)
}
