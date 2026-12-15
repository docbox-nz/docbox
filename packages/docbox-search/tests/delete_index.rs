use docbox_database_test_supports::test_tenant;
use docbox_search_test_supports::typesense::{test_search_factory, test_typesense_container};

/// Tests that a typesense search index can be deleted
#[tokio::test]
async fn test_delete_typesense_index() {
    let container = test_typesense_container().await;
    let search = test_search_factory(&container).await;
    let index = search.create_search_index(&test_tenant());

    index.create_index().await.unwrap();
    index.delete_index().await.unwrap();
}
