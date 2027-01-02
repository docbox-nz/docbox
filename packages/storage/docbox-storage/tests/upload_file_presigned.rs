use docbox_storage::PresignedRequest;
use docbox_storage_test_supports::{
    StorageFactoryTestExt,
    rustfs::{test_rustfs_container, test_storage_factory},
};
use reqwest::header::{HeaderName, HeaderValue};
use std::str::FromStr;

/// Test helper to perform presigned uploads
async fn presigned_upload(request: PresignedRequest, data: &'static [u8]) {
    let client = reqwest::Client::default();
    client
        .request(request.method.parse().unwrap(), request.uri)
        .body(data)
        .headers(
            request
                .headers
                .iter()
                .map(|(key, value)| {
                    (
                        HeaderName::from_str(key).unwrap(),
                        HeaderValue::from_str(value).unwrap(),
                    )
                })
                .collect(),
        )
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
}

/// Tests uploading a file using presigned uploads succeeds
#[tokio::test]
async fn test_upload_file_presigned_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    let data = b"test";

    storage.create().await.unwrap();
    let (request, _date) = storage
        .create_presigned("test.txt", data.len() as i64)
        .await
        .unwrap();

    presigned_upload(request, data).await;

    let contents = storage
        .get_file("test.txt")
        .await
        .unwrap()
        .collect_bytes()
        .await
        .unwrap();

    assert_eq!(contents.as_ref(), b"test");
}

/// Tests uploading a file using presigned uploads with a duplicate key will override the existing content
#[tokio::test]
async fn test_upload_file_duplicate_key_override_docker() {
    let container = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&container).await;
    let storage = storage_factory.create_test_storage();

    // First write
    {
        let data = b"test";

        storage.create().await.unwrap();
        let (request, _date) = storage
            .create_presigned("test.txt", data.len() as i64)
            .await
            .unwrap();

        presigned_upload(request, data).await;

        let contents = storage
            .get_file("test.txt")
            .await
            .unwrap()
            .collect_bytes()
            .await
            .unwrap();

        assert_eq!(contents.as_ref(), b"test");
    }

    // Second write
    {
        let data2 = b"test2";

        let (request, _date) = storage
            .create_presigned("test.txt", data2.len() as i64)
            .await
            .unwrap();

        presigned_upload(request, data2).await;

        let contents = storage
            .get_file("test.txt")
            .await
            .unwrap()
            .collect_bytes()
            .await
            .unwrap();

        assert_eq!(contents.as_ref(), b"test2");
    }
}
