use docbox_database::{
    DatabasePoolCache,
    models::{document_box::DocumentBoxScopeRaw, file::File, tenant::Tenant},
};
use docbox_search::{
    TenantSearchIndex,
    models::{DocumentPage, SearchIndexData, SearchIndexType},
};

pub mod database;
pub mod opensearch;
pub mod typesense;

/// Tests a search index creation succeeds, after creation index_exists should
/// report true
pub async fn test_create_search_index(
    search: &TenantSearchIndex,
    tenant: &Tenant,
    pool: &DatabasePoolCache,
) {
    // Create the index
    search.create_index().await.unwrap();

    // Migrations must always be applied after index creation
    test_apply_search_index_migrations(pool, tenant, search).await;
}

/// Applies the search index migrations for a tenant
pub async fn test_apply_search_index_migrations(
    pool: &DatabasePoolCache,
    tenant: &Tenant,
    search: &TenantSearchIndex,
) {
    let root_db = pool.get_root_pool().await.unwrap();
    let tenant_db = pool.get_tenant_pool(tenant).await.unwrap();

    let mut root_trans = root_db.begin().await.unwrap();
    let mut trans = tenant_db.begin().await.unwrap();

    search
        .apply_migrations(tenant, &mut root_trans, &mut trans, None)
        .await
        .unwrap();

    trans.commit().await.unwrap();
    root_trans.commit().await.unwrap();
}

pub fn create_file_index(
    file: &File,
    document_box: impl Into<DocumentBoxScopeRaw>,
    pages: Option<Vec<DocumentPage>>,
) -> SearchIndexData {
    SearchIndexData {
        ty: SearchIndexType::File,
        item_id: file.id,
        folder_id: file.folder_id,
        name: file.name.to_string(),
        mime: Some(file.mime.clone()),
        content: None,
        created_at: file.created_at,
        created_by: file.created_by.clone(),
        document_box: document_box.into(),
        pages,
    }
}
