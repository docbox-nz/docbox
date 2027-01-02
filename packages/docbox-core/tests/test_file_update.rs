use docbox_core::{
    document_box::create_document_box::{CreateDocumentBox, create_document_box},
    events::TenantEventPublisher,
    files::{
        update_file::{UpdateFile, UpdateFileError, update_file},
        upload_file::{UploadFile, upload_file},
    },
    folders::create_folder::{CreateFolderData, safe_create_folder},
    tenant::tenant_options_ext::TenantOptionsExt,
};
use docbox_database::models::file::File;
use docbox_database_test_supports::{test_tenant, test_tenant_db};
use docbox_processing::ProcessingLayerConfig;
use docbox_processing_test_supports::{
    test_office_convert_server_container, test_processing_layer,
};
use docbox_search::models::{SearchIndexType, SearchRequest};
use docbox_search_test_supports::typesense::test_tenant_typesense_search;
use docbox_storage_test_supports::rustfs::test_tenant_storage;
use std::slice;
use uuid::Uuid;

/// Tests that a file can be renamed
#[tokio::test]
async fn test_update_file_name_success() {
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

    let file = upload_file(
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

    let file = file.file;

    update_file(
        &db,
        search.as_ref(),
        &document_box.scope,
        file.clone(),
        None,
        UpdateFile {
            folder_id: None,
            name: Some("Other Name Which Should Never Match.txt".to_string()),
            pinned: None,
        },
    )
    .await
    .unwrap();

    // Ensure the file name is updated in the database
    {
        let updated_file = File::find(&db, &document_box.scope, file.id)
            .await
            .unwrap()
            .expect("missing uploaded file");

        assert_eq!(
            updated_file.name.as_str(),
            "Other Name Which Should Never Match.txt"
        );
    }

    // Ensure the name is correctly removed from the index and is not searchable
    {
        let request = SearchRequest {
            query: Some("test.txt".to_string()),
            include_name: true,
            ..Default::default()
        };

        let result = search
            .search_index(slice::from_ref(&document_box.scope), request, None)
            .await
            .unwrap();

        assert_eq!(result.total_hits, 0);
        assert!(result.results.is_empty());
    }

    // Ensure the new name is correctly indexed and searchable
    {
        let request = SearchRequest {
            query: Some("Other Name Which Should Never Match.txt".to_string()),
            include_name: true,
            ..Default::default()
        };

        let result = search
            .search_index(slice::from_ref(&document_box.scope), request, None)
            .await
            .unwrap();

        assert_eq!(result.total_hits, 1);
        assert_eq!(result.results.len(), 1);
        let first = result.results.first().unwrap();

        assert_eq!(first.item_id, file.id);
        assert!(
            matches!(first.item_ty, SearchIndexType::File),
            "expecting file search index type"
        );
        assert_eq!(first.document_box, document_box.scope);
        assert!(first.page_matches.is_empty());
        assert_eq!(first.total_hits, 2);
        assert!(first.name_match);
        assert!(!first.content_match);
    }
}

/// Tests that a file can be moved to another folder
#[tokio::test]
async fn test_update_file_folder_success() {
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

    let test_folder = safe_create_folder(
        &db,
        search.boxed_clone(),
        &events,
        CreateFolderData {
            folder: root.clone(),
            name: "Test Folder".to_string(),
            created_by: None,
        },
    )
    .await
    .unwrap();

    let file = upload_file(
        &db,
        search.as_ref(),
        storage.as_ref(),
        &processing,
        &events,
        UploadFile {
            fixed_id: None,
            parent_id: None,
            folder_id: test_folder.id,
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

    let new_folder = safe_create_folder(
        &db,
        search.boxed_clone(),
        &events,
        CreateFolderData {
            folder: root.clone(),
            name: "New Folder".to_string(),
            created_by: None,
        },
    )
    .await
    .unwrap();

    let file = file.file;

    update_file(
        &db,
        search.as_ref(),
        &document_box.scope,
        file.clone(),
        None,
        UpdateFile {
            folder_id: Some(new_folder.id),
            name: None,
            pinned: None,
        },
    )
    .await
    .unwrap();

    // Ensure the file folder is updated in the database
    {
        let updated_file = File::find(&db, &document_box.scope, file.id)
            .await
            .unwrap()
            .expect("missing uploaded file");

        assert_eq!(updated_file.folder_id, new_folder.id);
    }

    // Ensure the name is correctly removed from the index and is not searchable
    {
        let request = SearchRequest {
            folder_id: Some(test_folder.id),
            ..Default::default()
        };

        let result = search
            .search_index(slice::from_ref(&document_box.scope), request, None)
            .await
            .unwrap();

        assert_eq!(result.total_hits, 0);
        assert!(result.results.is_empty());
    }

    // Ensure the new name is correctly indexed and searchable
    {
        let request = SearchRequest {
            folder_id: Some(new_folder.id),
            ..Default::default()
        };

        let result = search
            .search_index(slice::from_ref(&document_box.scope), request, None)
            .await
            .unwrap();

        assert_eq!(result.total_hits, 1);
        assert_eq!(result.results.len(), 1);
        let first = result.results.first().unwrap();

        assert_eq!(first.item_id, file.id);
        assert!(
            matches!(first.item_ty, SearchIndexType::File),
            "expecting file search index type"
        );
        assert_eq!(first.document_box, document_box.scope);
        assert!(first.page_matches.is_empty());
        assert_eq!(first.total_hits, 2);
        assert!(!first.name_match);
        assert!(!first.content_match);
    }
}

/// Tests that a file can be pinned
#[tokio::test]
async fn test_update_file_pinned_success() {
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

    let file = upload_file(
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

    let file = file.file;

    update_file(
        &db,
        search.as_ref(),
        &document_box.scope,
        file.clone(),
        None,
        UpdateFile {
            folder_id: None,
            name: None,
            pinned: Some(true),
        },
    )
    .await
    .unwrap();

    // Ensure the file folder is updated in the database
    {
        let updated_file = File::find(&db, &document_box.scope, file.id)
            .await
            .unwrap()
            .expect("missing uploaded file");

        assert!(updated_file.pinned);
    }
}

/// Tests that a file cannot be moved to an unknown folder
#[tokio::test]
async fn test_update_file_folder_unknown_error() {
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

    let file = upload_file(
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

    let err = update_file(
        &db,
        search.as_ref(),
        &document_box.scope,
        file.file,
        None,
        UpdateFile {
            folder_id: Some(Uuid::nil()),
            name: None,
            pinned: None,
        },
    )
    .await
    .unwrap_err();

    assert!(
        matches!(err, UpdateFileError::UnknownTargetFolder),
        "unknown folder should result in a failure"
    );
}
