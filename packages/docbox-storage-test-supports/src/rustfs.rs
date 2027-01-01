use aws_config::{BehaviorVersion, Region, SdkConfig};
use docbox_storage::{StorageBackend, StorageBackendFactory, StorageLayerOptions};
use docbox_storage_s3::CustomS3Endpoint;
use docbox_storage_s3::S3StorageLayerFactory;
use docbox_storage_s3::S3StorageLayerFactoryConfig;
use testcontainers::{
    ContainerAsync, GenericImage, ImageExt,
    core::{IntoContainerPort, WaitFor, wait::HttpWaitStrategy},
    runners::AsyncRunner,
};

const TEST_ACCESS_KEY: &str = "rustfsadmin";
const TEST_ACCESS_SECRET: &str = "rustfsadmin";

pub struct RustFsContainer(ContainerAsync<GenericImage>);

/// Create a new [RustFS](https://rustfs.com) container for testing
pub async fn test_rustfs_container() -> RustFsContainer {
    RustFsContainer(
        GenericImage::new("rustfs/rustfs", "1.1.0")
            .with_exposed_port(9000.tcp())
            .with_wait_for(WaitFor::http(
                HttpWaitStrategy::new("/health/ready")
                    .with_response_matcher(|response| response.status().as_u16() == 200),
            ))
            .with_env_var("RUSTFS_ACCESS_KEY", TEST_ACCESS_KEY)
            .with_env_var("RUSTFS_SECRET_KEY", TEST_ACCESS_SECRET)
            .start()
            .await
            .unwrap(),
    )
}

/// Create an AWS sdk config for use in tests
fn test_sdk_config() -> SdkConfig {
    SdkConfig::builder()
        .behavior_version(BehaviorVersion::v2026_12_14())
        .region(Region::from_static("us-east-1"))
        .build()
}

/// Create a new storage factory based on the provided rustfs container
pub async fn test_storage_factory(container: &RustFsContainer) -> Box<dyn StorageBackendFactory> {
    let host = container.0.get_host().await.unwrap();
    let host_port = container.0.get_host_port_ipv4(9000).await.unwrap();
    let url = format!("http://{host}:{host_port}");

    // Setup storage factory
    let aws_config = test_sdk_config();

    let endpoint = docbox_storage_s3::S3Endpoint::Custom(CustomS3Endpoint {
        endpoint: url,
        external_endpoint: None,
        access_key_id: TEST_ACCESS_KEY.to_string(),
        access_key_secret: TEST_ACCESS_SECRET.to_string(),
    });

    let config = S3StorageLayerFactoryConfig { endpoint };
    Box::new(S3StorageLayerFactory::from_config(&aws_config, config))
}

pub async fn test_tenant_storage(
    options: StorageLayerOptions,
) -> (Box<dyn StorageBackend>, RustFsContainer) {
    let storage_container = test_rustfs_container().await;
    let storage = test_storage_factory(&storage_container).await;
    let storage = storage.create_layer(options);
    storage.create_bucket().await.unwrap();

    let migrations = storage.get_pending_migrations(vec![]).await.unwrap();
    for migration in migrations {
        storage.apply_migration(&migration).await.unwrap();
    }

    (storage, storage_container)
}
