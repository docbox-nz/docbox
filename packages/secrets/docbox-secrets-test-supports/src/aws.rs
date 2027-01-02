use aws_config::{BehaviorVersion, Region, SdkConfig};
use docbox_secrets::SecretsManager;
use docbox_secrets_aws::{
    AwsSecretManager, AwsSecretManagerConfig, AwsSecretsEndpoint, CustomSecretsEndpoint,
};
use testcontainers::{
    ContainerAsync, GenericImage, ImageExt,
    core::{IntoContainerPort, WaitFor},
    runners::AsyncRunner,
};

const TEST_ENCRYPTION_KEY: &str = "test";
const TEST_ACCESS_KEY_ID: &str = "test";
const TEST_ACCESS_KEY_SECRET: &str = "test";

pub struct LokerContainer(ContainerAsync<GenericImage>);

/// Create an AWS sdk config for use in tests
pub fn test_sdk_config() -> SdkConfig {
    SdkConfig::builder()
        .behavior_version(BehaviorVersion::v2026_12_14())
        .region(Region::from_static("us-east-1"))
        .build()
}

/// Create a new [Loker](https://github.com/jacobtread/loker) container for testing
pub async fn test_loker_container() -> LokerContainer {
    LokerContainer(
        GenericImage::new("jacobtread/loker", "0.2.3")
            .with_exposed_port(8080.tcp())
            .with_wait_for(WaitFor::seconds(5))
            .with_env_var("SM_ENCRYPTION_KEY", TEST_ENCRYPTION_KEY)
            .with_env_var("SM_ACCESS_KEY_ID", TEST_ACCESS_KEY_ID)
            .with_env_var("SM_ACCESS_KEY_SECRET", TEST_ACCESS_KEY_SECRET)
            .start()
            .await
            .unwrap(),
    )
}

/// Create a new AWS secrets manager test client from the provided Loker container
pub async fn test_aws_secrets_manager_client(
    container: &LokerContainer,
) -> Box<dyn SecretsManager> {
    let host = container.0.get_host().await.unwrap();
    let host_port = container.0.get_host_port_ipv4(8080).await.unwrap();
    let url = format!("http://{host}:{host_port}");
    let aws_config = test_sdk_config();
    Box::new(AwsSecretManager::from_config(
        &aws_config,
        AwsSecretManagerConfig {
            endpoint: AwsSecretsEndpoint::Custom(CustomSecretsEndpoint {
                endpoint: url,
                access_key_id: TEST_ACCESS_KEY_ID.to_string(),
                access_key_secret: TEST_ACCESS_KEY_SECRET.to_string(),
            }),
        },
    ))
}
