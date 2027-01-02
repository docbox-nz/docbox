use docbox_storage_test_supports::rustfs::{test_rustfs_container, test_storage_factory};

/// Tests that a bucket can be deleted after being created
#[tokio::test]
async fn test_delete_bucket_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.create_bucket().await.unwrap();
    storage.delete_bucket().await.unwrap();

    // Bucket should not exist
    assert!(!storage.bucket_exists().await.unwrap());
}

/// Tests that a bucket can be "deleted" safely twice without throwing
/// an error if it did not exist
#[tokio::test]
async fn test_delete_bucket_docker_safe_double_delete() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.create_bucket().await.unwrap();
    storage.delete_bucket().await.unwrap();
    storage.delete_bucket().await.unwrap();

    // Bucket should not exist
    assert!(!storage.bucket_exists().await.unwrap());
}

/// Tests that a bucket can be "deleted" even if it
/// did not exist yet (For graceful deletion if something was partially deleted)
#[tokio::test]
async fn test_delete_bucket_docker_safe_delete_missing() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    storage.delete_bucket().await.unwrap();

    // Bucket should not exist
    assert!(!storage.bucket_exists().await.unwrap());
}
