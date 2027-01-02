use docbox_storage::UploadFileOptions;
use docbox_storage_test_supports::{
    StorageFactoryTestExt,
    rustfs::{test_rustfs_container, test_storage_factory},
};

/// Tests deleting a file succeeds
#[tokio::test]
async fn test_delete_file_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.create().await.unwrap();
    storage
        .upload_file(
            "test.txt",
            "test".into(),
            UploadFileOptions {
                content_type: "text/plain".to_string(),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    storage.delete_file("test.txt").await.unwrap();
}

/// Tests deleting a unknown file succeeds
#[tokio::test]
async fn test_delete_file_unknown_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.create().await.unwrap();

    storage.delete_file("test.txt").await.unwrap();
    storage.delete_file("test.txt").await.unwrap();
}
