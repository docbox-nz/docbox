use docbox_database_test_supports::test_tenant;
use docbox_search_test_supports::typesense::{
    test_typesense_container, test_typesense_search_factory,
};

/// Tests that index_exists() reports the correct state for an index
#[tokio::test]
async fn test_typesense_index_exists() {
    let container = test_typesense_container().await;
    let search = test_typesense_search_factory(&container).await;
    let index = search.create_search_index(&test_tenant());

    index.create_index().await.unwrap();

    let exists = index.index_exists().await.unwrap();
    assert!(exists);

    index.delete_index().await.unwrap();

    let exists = index.index_exists().await.unwrap();
    assert!(!exists);
}
