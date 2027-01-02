use std::sync::Arc;

use docbox_database_test_supports::test_database_container;
use docbox_management::{
    core::search::SearchIndexFactory, tenant::create_tenant::CreateTenantConfig,
};
use docbox_search_database::{DatabaseSearchConfig, DatabaseSearchIndexFactory};
use docbox_secrets_test_supports::aws::{test_aws_secrets_manager_client, test_loker_container};
use docbox_storage_test_supports::rustfs::{test_rustfs_container, test_storage_factory};

use crate::{database_provider::create_test_database_pool_cache, tenant::TestRunnerTenant};

/// Testing docbox tenant:
/// Secrets: Loker
/// Storage: Rustfs
/// Database: Postgres
/// Search: Postgres
pub async fn create_docbox_postgres_search_tenant(config: CreateTenantConfig) -> TestRunnerTenant {
    let secrets_container = test_loker_container().await;
    let secrets = test_aws_secrets_manager_client(&secrets_container).await;

    let storage_container = test_rustfs_container().await;
    let storage = test_storage_factory(&storage_container).await;

    let db_container = Arc::new(test_database_container().await);
    let db_pool = create_test_database_pool_cache(secrets.as_ref(), &db_container).await;

    let search =
        DatabaseSearchIndexFactory::from_config(db_pool, DatabaseSearchConfig::default()).unwrap();
    let search: Box<dyn SearchIndexFactory> = Box::new(search);

    let mut test_tenant =
        TestRunnerTenant::create(secrets, storage, search, db_container.clone(), config).await;

    test_tenant.add_container(secrets_container);
    test_tenant.add_container(storage_container);
    test_tenant.add_container(db_container);

    test_tenant
}
