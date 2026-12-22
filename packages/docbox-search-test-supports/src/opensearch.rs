use std::{sync::Arc, time::Duration};

use aws_config::{BehaviorVersion, Region, SdkConfig};
use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_database_test_supports::{
    DatabaseContainer, create_test_tenant_full, database_pool::test_database_prepare, test_tenant,
};
use docbox_search::{
    OpenSearchAuthentication, OpenSearchConfig, OpenSearchIndexFactory, SearchIndexFactory,
    TenantSearchIndex,
};
use testcontainers::{
    ContainerAsync, GenericImage, ImageExt,
    core::{IntoContainerPort, WaitFor, wait::HttpWaitStrategy},
    runners::AsyncRunner,
};

pub struct OpenSearchNodeContainer(ContainerAsync<GenericImage>);

/// Create a new [Typesense](https://typesense.org/) container for testing
pub async fn test_opensearch_node_container() -> OpenSearchNodeContainer {
    OpenSearchNodeContainer(
        GenericImage::new("opensearchproject/opensearch", "3.0.0")
            .with_exposed_port(9200.tcp())
            .with_wait_for(WaitFor::http(
                HttpWaitStrategy::new("/_cluster/health?wait_for_status=green")
                    // Explicit port selection is required otherwise testcontainers
                    // can use the 9600 performance analyzer port by mistake
                    .with_port(9200.tcp())
                    .with_expected_status_code(200u16)
                    .with_poll_interval(Duration::from_millis(100)),
            ))
            .with_env_var("discovery.type", "single-node")
            .with_env_var("DISABLE_SECURITY_PLUGIN", "true")
            .start()
            .await
            .unwrap(),
    )
}

/// Create an AWS sdk config for use in tests
pub fn test_sdk_config() -> SdkConfig {
    SdkConfig::builder()
        .behavior_version(BehaviorVersion::v2026_12_14())
        .region(Region::from_static("us-east-1"))
        .build()
}

/// Create a new search factory based on the provided Typesense container
pub async fn test_opensearch_search_factory(
    container: &OpenSearchNodeContainer,
) -> SearchIndexFactory {
    let host = container.0.get_host().await.unwrap();
    let host_port = container.0.get_host_port_ipv4(9200).await.unwrap();
    let url = format!("http://{host}:{host_port}");

    let config = OpenSearchConfig {
        url,
        disable_certificate_validation: true,
        authentication: OpenSearchAuthentication::None,
        ..Default::default()
    };

    let sdk_config = test_sdk_config();
    OpenSearchIndexFactory::from_config(&sdk_config, config)
        .map(SearchIndexFactory::OpenSearch)
        .unwrap()
}

pub async fn test_tenant_opensearch_search(
    tenant: &Tenant,
) -> (TenantSearchIndex, OpenSearchNodeContainer) {
    let search_container = test_opensearch_node_container().await;
    let search = test_opensearch_search_factory(&search_container).await;
    let search = search.create_search_index(tenant);
    search.create_index().await.unwrap();

    (search, search_container)
}

pub async fn opensearch_search_test_harness() -> (
    TenantSearchIndex,
    Tenant,
    Arc<DatabasePoolCache>,
    DatabaseContainer,
    OpenSearchNodeContainer,
) {
    let (pool, db_container) = test_database_prepare().await;

    let tenant = test_tenant();
    let (tenant, _) = create_test_tenant_full(&pool, &tenant).await;

    let search_container = test_opensearch_node_container().await;

    let search = test_opensearch_search_factory(&search_container).await;
    let search = search.create_search_index(&tenant);

    (search, tenant, pool, db_container, search_container)
}
