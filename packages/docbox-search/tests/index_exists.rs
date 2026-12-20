use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_database_test_supports::{
    create_test_tenant_full, database_pool::test_database_prepare, test_tenant,
};
use docbox_search::TenantSearchIndex;
use docbox_search_test_supports::{
    database::test_database_search,
    opensearch::{test_opensearch_node_container, test_opensearch_search_factory},
    test_create_search_index,
    typesense::{
        test_typesense_container, test_typesense_search_factory, typesense_search_test_harness,
    },
};

async fn test_assert_index_exists(
    search: &TenantSearchIndex,
    tenant: &Tenant,
    pool: &DatabasePoolCache,
) {
    // Index should not exist before creation and migration
    let index_exists = search.index_exists().await.unwrap();
    assert!(!index_exists);

    // Create the index
    test_create_search_index(search, tenant, pool).await;

    // Index should exist after creation and migration
    let index_exists = search.index_exists().await.unwrap();
    assert!(index_exists);
}

/// Tests that a typesense search index can be created
#[tokio::test]
async fn test_typesense_index_exists() {
    let (pool, _db_container) = test_database_prepare().await;

    let tenant = test_tenant();
    let (tenant, _) = create_test_tenant_full(&pool, &tenant).await;

    let search_container = test_typesense_container().await;

    let search = test_typesense_search_factory(&search_container).await;
    let search = search.create_search_index(&tenant);

    test_assert_index_exists(&search, &tenant, &pool).await;
}

/// Tests that a opensearch search index can be created
#[tokio::test]
async fn test_opensearch_index_exists() {
    let (pool, _db_container) = test_database_prepare().await;

    let tenant = test_tenant();
    let (tenant, _) = create_test_tenant_full(&pool, &tenant).await;

    let search_container = test_opensearch_node_container().await;

    let search = test_opensearch_search_factory(&search_container).await;
    let search = search.create_search_index(&tenant);

    test_assert_index_exists(&search, &tenant, &pool).await;
}

/// Tests that a database search index can be created
#[tokio::test]
async fn test_database_index_exists() {
    // The database search cannot use the harness as that runs the create_index
    // and migrations which we don't want to happen for the test
    let (pool, _db_container) = test_database_prepare().await;

    let tenant = test_tenant();
    let (tenant, _) = create_test_tenant_full(&pool, &tenant).await;

    let search = test_database_search(pool.clone());
    let search = search.create_search_index(&tenant);

    test_assert_index_exists(&search, &tenant, &pool).await;
}
