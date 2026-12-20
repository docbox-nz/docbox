use std::slice;

use chrono::Utc;
use docbox_database::{
    DatabasePoolCache,
    models::{
        document_box::DocumentBox,
        file::{CreateFile, File},
        folder::{CreateFolder, Folder},
        tenant::Tenant,
    },
};
use docbox_search::{
    TenantSearchIndex,
    models::{DocumentPage, FileSearchRequest, SearchIndexData, SearchRequest},
};
use docbox_search_test_supports::{
    database::database_search_test_harness, opensearch::opensearch_search_test_harness,
    test_create_search_index, typesense::typesense_search_test_harness,
};
use uuid::Uuid;

async fn test_assert_add_search_data(
    search: &TenantSearchIndex,
    tenant: &Tenant,
    pool: &DatabasePoolCache,
) {
    // Create the index
    test_create_search_index(search, tenant, pool).await;

    let tenant_db = pool.get_tenant_pool(tenant).await.unwrap();

    // Create a scope, folder, and file
    let scope = "test".to_string();
    let _document_box = DocumentBox::create(&tenant_db, scope.clone())
        .await
        .unwrap();
    let root = Folder::create(
        &tenant_db,
        CreateFolder {
            name: "Root".to_string(),
            document_box: scope.clone(),
            folder_id: None,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    let file = File::create(
        &tenant_db,
        CreateFile {
            id: Uuid::new_v4(),
            name: "test".to_string(),
            folder_id: root.id,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    search
        .add_data(vec![SearchIndexData {
            ty: docbox_search::models::SearchIndexType::File,
            item_id: file.id,
            folder_id: file.folder_id,
            document_box: root.document_box.clone(),
            name: file.name.clone(),
            mime: Some(file.mime.clone()),
            content: None,
            created_at: Utc::now(),
            created_by: None,
            pages: Some(vec![DocumentPage {
                content: "test".to_string(),
                page: 0,
            }]),
        }])
        .await
        .unwrap();

    // Open search requires a refresh before we can see the new data
    // we force one immediately for the test so we can see the results
    if let TenantSearchIndex::OpenSearch(search) = &search {
        search.refresh_and_wait().await.unwrap();
    }

    let results = search
        .search_index(
            slice::from_ref(&scope),
            SearchRequest {
                query: Some(file.name),
                include_name: true,
                include_content: false,
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap();

    assert_eq!(results.total_hits, 1);

    // Index should exist after creation and migration
    let index_exists = search.index_exists().await.unwrap();
    assert!(index_exists);

    let results = search
        .search_index_file(
            &"test".to_string(),
            file.id,
            FileSearchRequest {
                query: Some("test".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(results.total_hits, 1);
}

/// Tests that a typesense search index can be created
#[tokio::test]
async fn test_create_typesense_index() {
    let (search, tenant, pool, _db_container, _s_c) = typesense_search_test_harness().await;
    test_assert_add_search_data(&search, &tenant, &pool).await;
}

/// Tests that a opensearch search index can be created
#[tokio::test]
async fn test_create_opensearch_index() {
    let (search, tenant, pool, _db_container, _s_c) = opensearch_search_test_harness().await;
    test_assert_add_search_data(&search, &tenant, &pool).await;
}

/// Tests that a database search index can be created
#[tokio::test]
async fn test_create_database_index() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    test_assert_add_search_data(&search, &tenant, &pool).await;
}
