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

async fn test_assert_delete_data(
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
    let search_file_data_2 = create_file_index(
        &file_2,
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
    search
        .add_data(vec![search_file_data, search_file_data_2])
        .await
        .unwrap();

    // Open search requires a refresh before we can see the new data
    // we force one immediately for the test so we can see the results
    if let TenantSearchIndex::OpenSearch(search) = &search {
        search.refresh_and_wait().await.unwrap();
    }

    search.delete_data(file.id).await.unwrap();
    search.delete_data(file_2.id).await.unwrap();

    // Have to delete the backing resource otherwise the database provider backend
    // will still see the files
    file.delete(&db).await.unwrap();
    file_2.delete(&db).await.unwrap();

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

#[tokio::test]
async fn test_typesense_delete_data() {
    let (search, tenant, pool, _db_container, _s_c) = typesense_search_test_harness().await;
    test_assert_delete_data(&search, &tenant, &pool).await;
}

#[tokio::test]
async fn test_opensearch_delete_data() {
    let (search, tenant, pool, _db_container, _s_c) = opensearch_search_test_harness().await;
    test_assert_delete_data(&search, &tenant, &pool).await;
}

#[tokio::test]
async fn test_database_delete_data() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    test_assert_delete_data(&search, &tenant, &pool).await;
}
