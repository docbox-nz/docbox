use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_database_test_supports::{make_test_document_box, make_test_file};
use docbox_search::{
    TenantSearchIndex,
    models::{DocumentPage, FileSearchRequest},
};
use docbox_search_test_supports::{
    create_file_index, database::database_search_test_harness,
    opensearch::opensearch_search_test_harness, test_create_search_index,
    typesense::typesense_search_test_harness,
};

async fn test_assert_search_index_file(
    search: &TenantSearchIndex,
    tenant: &Tenant,
    pool: &DatabasePoolCache,
) {
    // Create the index
    test_create_search_index(search, tenant, pool).await;

    let db = pool.get_tenant_pool(tenant).await.unwrap();

    // Create the database backed data
    // (Database provider requires that the actual records exist)
    let (document_box, root) = make_test_document_box(&db, "test", None).await;
    let file = make_test_file(&db, &root, "test", None).await;
    let search_file_data = create_file_index(
        &file,
        &document_box.scope,
        Some(vec![
            DocumentPage {
                content: "content test page content".to_string(),
                page: 0,
            },
            DocumentPage {
                content: "second content test page second content".to_string(),
                page: 1,
            },
        ]),
    );
    search.add_data(vec![search_file_data]).await.unwrap();

    // Open search requires a refresh before we can see the new data
    // we force one immediately for the test so we can see the results
    if let TenantSearchIndex::OpenSearch(search) = &search {
        search.refresh_and_wait().await.unwrap();
    }

    // Search for the page content directly on the file
    let file_search_request = FileSearchRequest {
        query: Some("test".to_string()),
        ..Default::default()
    };
    let results = search
        .search_index_file(&document_box.scope, file.id, file_search_request)
        .await
        .unwrap();
    assert_eq!(results.total_hits, 2);

    // Search for a match that won't match
    let file_search_request = FileSearchRequest {
        query: Some("unknown content thats not present".to_string()),
        ..Default::default()
    };
    let results = search
        .search_index_file(&document_box.scope, file.id, file_search_request)
        .await
        .unwrap();
    assert_eq!(results.total_hits, 0);
}

#[tokio::test]
async fn test_typesense_search_index_file() {
    let (search, tenant, pool, _db_container, _s_c) = typesense_search_test_harness().await;
    test_assert_search_index_file(&search, &tenant, &pool).await;
}

#[tokio::test]
async fn test_opensearch_search_index_file() {
    let (search, tenant, pool, _db_container, _s_c) = opensearch_search_test_harness().await;
    test_assert_search_index_file(&search, &tenant, &pool).await;
}

#[tokio::test]
async fn test_database_search_index_file() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    test_assert_search_index_file(&search, &tenant, &pool).await;
}
