use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_database_test_supports::{make_test_document_box, make_test_file};
use docbox_search::{
    TenantSearchIndex,
    models::{DocumentPage, SearchRequest},
};
use docbox_search_test_supports::{
    create_file_index, database::database_search_test_harness,
    opensearch::opensearch_search_test_harness, test_create_search_index,
    typesense::typesense_search_test_harness,
};
use std::slice;

async fn test_assert_delete_by_scope(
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
    let file_2 = make_test_file(&db, &root, "test.2", None).await;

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
    let search_file_data_2 = create_file_index(&file_2, &document_box.scope, None);
    search
        .add_data(vec![search_file_data, search_file_data_2])
        .await
        .unwrap();

    // Open search requires a refresh before we can see the new data
    // we force one immediately for the test so we can see the results
    if let TenantSearchIndex::OpenSearch(search) = &search {
        search.refresh_and_wait().await.unwrap();
    }

    // Delete the all the results within the provided scope
    search.delete_by_scope(&document_box.scope).await.unwrap();

    // Open search requires a refresh before we can see the new data
    // we force one immediately for the test so we can see the results
    if let TenantSearchIndex::OpenSearch(search) = &search {
        search.refresh_and_wait().await.unwrap();
    }

    // Search for the file by name
    let search_request = SearchRequest {
        query: Some(file.name),
        include_name: true,
        include_content: true,
        ..Default::default()
    };
    let results = search
        .search_index(slice::from_ref(&document_box.scope), search_request, None)
        .await
        .unwrap();
    assert_eq!(results.total_hits, 0);
}

/// Tests that a typesense search index can be created
#[tokio::test]
async fn test_typesense_delete_by_scope() {
    let (search, tenant, pool, _db_container, _s_c) = typesense_search_test_harness().await;
    test_assert_delete_by_scope(&search, &tenant, &pool).await;
}

/// Tests that a opensearch search index can be created
#[tokio::test]
async fn test_opensearch_delete_by_scope() {
    let (search, tenant, pool, _db_container, _s_c) = opensearch_search_test_harness().await;
    test_assert_delete_by_scope(&search, &tenant, &pool).await;
}

/// Tests that a database search index can be created
#[tokio::test]
async fn test_database_delete_by_scope() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    test_assert_delete_by_scope(&search, &tenant, &pool).await;
}
