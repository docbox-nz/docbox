use docbox_storage_test_supports::{
    StorageFactoryTestExt,
    rustfs::{test_rustfs_container, test_storage_factory},
};

/// Tests creating a bucket succeeds
#[tokio::test]
async fn test_create_bucket_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.create().await.unwrap();
}

/// Tests that creating a duplicate bucket is silently handled
#[tokio::test]
async fn test_create_duplicate_bucket_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.create().await.unwrap();
    storage.create().await.unwrap();
}
