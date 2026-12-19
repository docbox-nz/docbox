use std::sync::Arc;

use docbox_database_test_supports::test_database_container;
use docbox_management::tenant::create_tenant::CreateTenantConfig;
use docbox_search_test_supports::typesense::{
    test_typesense_container, test_typesense_search_factory,
};
use docbox_secrets_test_supports::aws::{test_aws_secrets_manager_client, test_loker_container};
use docbox_storage_test_supports::rustfs::{test_rustfs_container, test_storage_factory};

use crate::tenant::TestRunnerTenant;

/// Testing docbox tenant:
/// Secrets: Loker
/// Storage: Rustfs
/// Database: Postgres
/// Search: Typesense
pub async fn create_docbox_typesense_search_tenant(config: CreateTenantConfig) -> TestRunnerTenant {
    let secrets_container = test_loker_container().await;
    let secrets = test_aws_secrets_manager_client(&secrets_container).await;

    let storage_container = test_rustfs_container().await;
    let storage = test_storage_factory(&storage_container).await;

    let db_container = Arc::new(test_database_container().await);

    let search_container = test_typesense_container().await;
    let search = test_typesense_search_factory(&search_container).await;

    let mut test_tenant =
        TestRunnerTenant::create(secrets, storage, search, db_container.clone(), config).await;

    test_tenant.add_container(secrets_container);
    test_tenant.add_container(storage_container);
    test_tenant.add_container(db_container);
    test_tenant.add_container(search_container);

    test_tenant
}
