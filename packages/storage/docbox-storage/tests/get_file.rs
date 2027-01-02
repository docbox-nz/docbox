use docbox_storage::UploadFileOptions;
use docbox_storage_test_supports::{
    StorageFactoryTestExt,
    rustfs::{test_rustfs_container, test_storage_factory},
};

/// Tests getting a file's content succeeds and matches the uploaded content
#[tokio::test]
async fn test_get_file_docker() {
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

    let contents = storage
        .get_file("test.txt")
        .await
        .unwrap()
        .collect_bytes()
        .await
        .unwrap();

    assert_eq!(contents.as_ref(), b"test");
}

/// Tests getting the contents of an unknown file fails
#[tokio::test]
async fn test_get_unknown_file_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.create().await.unwrap();
    _ = storage.get_file("test.txt").await.unwrap_err();
}
