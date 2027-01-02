use docbox_core::{
    document_box::create_document_box::{CreateDocumentBox, create_document_box},
    events::TenantEventPublisher,
    files::upload_file::{UploadFile, upload_file},
    tenant::tenant_options_ext::TenantOptionsExt,
};
use docbox_database_test_supports::{test_tenant, test_tenant_db};
use docbox_processing::ProcessingLayerConfig;
use docbox_processing_test_supports::{
    test_office_convert_server_container, test_processing_layer,
};
use docbox_search_test_supports::typesense::test_tenant_typesense_search;
use docbox_storage_test_supports::rustfs::test_tenant_storage;

/// Tests that a simple text file upload succeeds
#[tokio::test]
async fn test_file_create_success() {
    let tenant = test_tenant();

    let (db, _db_container) = test_tenant_db().await;
    let (search, _search_container) = test_tenant_typesense_search(&tenant).await;
    let (storage, _storage_container) = test_tenant_storage(tenant.storage_layer_options()).await;

    let converter_container = test_office_convert_server_container().await;
    let processing =
        test_processing_layer(&converter_container, ProcessingLayerConfig::default()).await;

    let events = TenantEventPublisher::Noop(Default::default());
    let (document_box, root) = create_document_box(
        &db,
        &events,
        CreateDocumentBox {
            scope: "test".to_string(),
            created_by: None,
        },
    )
    .await
    .unwrap();

    upload_file(
        &db,
        search.as_ref(),
        storage.as_ref(),
        &processing,
        &events,
        UploadFile {
            fixed_id: None,
            parent_id: None,
            folder_id: root.id,
            document_box: document_box.scope.clone(),
            name: "test.txt".to_string(),
            mime: mime::TEXT_PLAIN,
            file_bytes: "test".into(),
            created_by: None,
            file_key: None,
            processing_config: None,
        },
    )
    .await
    .unwrap();
}
