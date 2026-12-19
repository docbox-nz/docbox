use docbox_database_test_supports::test_tenant;
use docbox_search_test_supports::{
    database::test_tenant_database_search,
    opensearch::{test_opensearch_node_container, test_opensearch_search_factory},
    typesense::{test_typesense_container, test_typesense_search_factory},
};

/// Tests that a typesense search index can be created
#[tokio::test]
async fn test_create_typesense_index() {
    let tenant = test_tenant();
    let search_container = test_typesense_container().await;
    let search = test_typesense_search_factory(&search_container).await;
    let search = search.create_search_index(&tenant);
    search.create_index().await.unwrap();

    let index_exists = search.index_exists().await.unwrap();
    assert!(index_exists);
}

/// Tests that a opensearch search index can be created
#[tokio::test]
async fn test_create_opensearch_index() {
    let tenant = test_tenant();
    let search_container = test_opensearch_node_container().await;
    let search = test_opensearch_search_factory(&search_container).await;
    let search = search.create_search_index(&tenant);
    search.create_index().await.unwrap();

    let index_exists = search.index_exists().await.unwrap();
    assert!(index_exists);
}

/// Tests that a opensearch search index can be created
#[tokio::test]
async fn test_create_database_index() {
    let tenant = test_tenant();

    let (search, _pool, _db_container) = test_tenant_database_search(&tenant).await;
    search.create_index().await.unwrap();

    let index_exists = search.index_exists().await.unwrap();
    assert!(index_exists);
}
