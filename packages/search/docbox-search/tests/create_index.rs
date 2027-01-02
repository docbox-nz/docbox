use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_search::SearchIndex;
use docbox_search_test_supports::{
    database::database_search_test_harness, opensearch::opensearch_search_test_harness,
    test_create_search_index, typesense::typesense_search_test_harness,
};

/// Tests a search index creation succeeds, after creation index_exists should
/// report true
async fn test_assert_create_search_index(
    search: &dyn SearchIndex,
    tenant: &Tenant,
    pool: &DatabasePoolCache,
) {
    // Create the index
    test_create_search_index(search, tenant, pool).await;

    // Index should exist after creation and migration
    let index_exists = search.index_exists().await.unwrap();
    assert!(index_exists);
}

/// Tests that a typesense search index can be created
#[tokio::test]
async fn test_create_typesense_index() {
    let (search, tenant, pool, _db_container, _s_c) = typesense_search_test_harness().await;
    test_assert_create_search_index(search.as_ref(), &tenant, &pool).await;
}

/// Tests that a opensearch search index can be created
#[tokio::test]
async fn test_create_opensearch_index() {
    let (search, tenant, pool, _db_container, _s_c) = opensearch_search_test_harness().await;
    test_assert_create_search_index(search.as_ref(), &tenant, &pool).await;
}

/// Tests that a database search index can be created
#[tokio::test]
async fn test_create_database_index() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    test_assert_create_search_index(search.as_ref(), &tenant, &pool).await;
}
