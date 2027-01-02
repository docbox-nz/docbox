use std::sync::Arc;

use docbox_database::{DatabasePoolCache, models::tenant::Tenant};
use docbox_database_test_supports::{
    DatabaseContainer, create_test_tenant_full, database_pool::test_database_prepare, test_tenant,
};
use docbox_search::{SearchIndex, SearchIndexFactory};
use docbox_search_typesense::{TypesenseApiKey, TypesenseIndexFactory, TypesenseSearchConfig};
use docbox_secrets::SecretsManager;
use docbox_secrets_memory::MemorySecretManager;
use testcontainers::{
    ContainerAsync, GenericImage, ImageExt,
    core::{IntoContainerPort, WaitFor, wait::HttpWaitStrategy},
    runners::AsyncRunner,
};

pub const TEST_API_KEY: &str = "typesensedev";

pub struct TypesenseContainer(ContainerAsync<GenericImage>);

/// Create a new [Typesense](https://typesense.org/) container for testing
pub async fn test_typesense_container() -> TypesenseContainer {
    TypesenseContainer(
        GenericImage::new("typesense/typesense", "28.0")
            .with_exposed_port(8108.tcp())
            .with_wait_for(WaitFor::seconds(5))
            .with_wait_for(WaitFor::http(
                HttpWaitStrategy::new("/health").with_expected_status_code(200u16),
            ))
            .with_env_var("TYPESENSE_API_KEY", TEST_API_KEY)
            .with_env_var("TYPESENSE_DATA_DIR", "/data")
            .with_mount(testcontainers::core::Mount::tmpfs_mount("/data"))
            .start()
            .await
            .unwrap(),
    )
}

/// Create a new search factory based on the provided Typesense container
pub async fn test_typesense_search_factory_with_secrets(
    container: &TypesenseContainer,
    secrets: Box<dyn SecretsManager>,
    api_key: Option<TypesenseApiKey>,
    api_key_secret_name: Option<String>,
) -> Box<dyn SearchIndexFactory> {
    let host = container.0.get_host().await.unwrap();
    let host_port = container.0.get_host_port_ipv4(8108).await.unwrap();
    let url = format!("http://{host}:{host_port}");

    let config = TypesenseSearchConfig {
        url,
        api_key,
        api_key_secret_name,
    };

    Box::new(TypesenseIndexFactory::from_config(secrets, config).unwrap())
}

/// Create a new search factory based on the provided Typesense container
pub async fn test_typesense_search_factory(
    container: &TypesenseContainer,
) -> Box<dyn SearchIndexFactory> {
    let secrets: Box<dyn SecretsManager> = Box::new(MemorySecretManager::default());
    test_typesense_search_factory_with_secrets(
        container,
        secrets,
        Some(TypesenseApiKey::new(TEST_API_KEY.to_string())),
        None,
    )
    .await
}

pub async fn test_tenant_typesense_search(
    tenant: &Tenant,
) -> (Box<dyn SearchIndex>, TypesenseContainer) {
    let search_container = test_typesense_container().await;
    let search = test_typesense_search_factory(&search_container).await;
    let search = search.create_search_index(tenant);
    search.create_index().await.unwrap();

    (search, search_container)
}

pub async fn typesense_search_test_harness() -> (
    Box<dyn SearchIndex>,
    Tenant,
    Arc<DatabasePoolCache>,
    DatabaseContainer,
    TypesenseContainer,
) {
    let (pool, db_container) = test_database_prepare().await;

    let tenant = test_tenant();
    let (tenant, _) = create_test_tenant_full(&pool, &tenant).await;

    let search_container = test_typesense_container().await;

    let search = test_typesense_search_factory(&search_container).await;
    let search = search.create_search_index(&tenant);

    (search, tenant, pool, db_container, search_container)
}
