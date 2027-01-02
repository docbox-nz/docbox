use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_search::SearchIndex;
use docbox_search_test_supports::{
    database::database_search_test_harness, opensearch::opensearch_search_test_harness,
    test_create_search_index, typesense::typesense_search_test_harness,
};

/// Tests a search index creation succeeds, after creation index_exists should
/// report true
async fn test_assert_delete_search_index(
    search: &dyn SearchIndex,
    tenant: &Tenant,
    pool: &DatabasePoolCache,
    skip_exists_check: bool,
) {
    // Create the index
    test_create_search_index(search, tenant, pool).await;

    // Index should exist after creation and migration
    let index_exists = search.index_exists().await.unwrap();
    assert!(index_exists);

    // Delete the search index
    search.delete_index().await.unwrap();

    // Exists check is skipped for the database since after creation it exists
    // as long as the tenant database exists
    if !skip_exists_check {
        let index_exists = search.index_exists().await.unwrap();
        assert!(!index_exists);
    }
}

/// Tests that a typesense search index can be deleted
#[tokio::test]
async fn test_delete_typesense_index() {
    let (search, tenant, pool, _db_container, _s_c) = typesense_search_test_harness().await;
    test_assert_delete_search_index(search.as_ref(), &tenant, &pool, false).await;
}

/// Tests that a opensearch search index can be deleted
#[tokio::test]
async fn test_delete_opensearch_index() {
    let (search, tenant, pool, _db_container, _s_c) = opensearch_search_test_harness().await;
    test_assert_delete_search_index(search.as_ref(), &tenant, &pool, false).await;
}

/// Tests that a opensearch search index can be deleted
#[tokio::test]
async fn test_delete_database_index() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    test_assert_delete_search_index(search.as_ref(), &tenant, &pool, true).await;
}
