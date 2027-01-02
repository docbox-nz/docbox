use docbox_storage_test_supports::{
    StorageFactoryTestExt,
    rustfs::{test_rustfs_container, test_storage_factory},
};

/// Tests that bucket_exists() reports the correct state for a bucket
#[tokio::test]
async fn test_bucket_exists_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.create().await.unwrap();

    let exists = storage.exists().await.unwrap();
    assert!(exists);

    storage.delete().await.unwrap();

    let exists = storage.exists().await.unwrap();
    assert!(!exists);
}

/// Tests that on a fresh instance the bucket should not exist
#[tokio::test]
async fn test_bucket_exists_initial_non_existing_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    assert!(!storage.exists().await.unwrap());
}
