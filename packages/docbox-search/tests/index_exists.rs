use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_search::TenantSearchIndex;
use docbox_search_test_supports::{
    database::database_search_test_harness, opensearch::opensearch_search_test_harness,
    test_create_search_index, typesense::typesense_search_test_harness,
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
    let (search, tenant, pool, _db_container, _s_c) = typesense_search_test_harness().await;
    test_assert_index_exists(&search, &tenant, &pool).await;
}

/// Tests that a opensearch search index can be created
#[tokio::test]
async fn test_opensearch_index_exists() {
    let (search, tenant, pool, _db_container, _s_c) = opensearch_search_test_harness().await;
    test_assert_index_exists(&search, &tenant, &pool).await;
}

/// Tests that a database search index can be created
#[tokio::test]
async fn test_database_index_exists() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    test_assert_index_exists(&search, &tenant, &pool).await;
}
