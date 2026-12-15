use docbox_core::database::sqlx::types::uuid::uuid;
use docbox_database_test_supports::{test_database, test_database_container, test_root_database};
use docbox_management::tenant::create_tenant::{CreateTenantConfig, create_tenant};
use docbox_search_test_supports::typesense::{test_search_factory, test_typesense_container};
use docbox_secrets_test_supports::aws::{test_aws_secrets_manager_client, test_loker_container};
use docbox_storage_test_supports::rustfs::{test_rustfs_container, test_storage_factory};

use crate::common::database_provider::TestDatabaseProvider;

mod common;

/// Tests creating a tenant using a opensearch search backend
#[tokio::test]
async fn test_create_tenant_opensearch() {
    // TODO:
}

/// Tests creating a tenant using a typesense search backend
#[tokio::test]
async fn test_create_tenant_typesense() {
    // TODO:
    let config = CreateTenantConfig {
        id: uuid!("6b7f6889-324a-4f09-9450-f5d0cb3176a6"),
        name: "Test Tenant".to_string(),
        env: "Test".to_string(),
        db_name: "test_tenant_db".to_string(),
        db_role_name: "test_tenant_role".to_string(),
        db_secret_name: Some("test-db-secret".to_string()),
        db_iam_user: false,
        storage_bucket_name: "test-tenant-storage".to_string(),
        storage_cors_origins: vec![],
        storage_s3_queue_arn: None,
        search_index_name: "test-tenant-search".to_string(),
        event_queue_url: None,
    };

    let secrets_container = test_loker_container().await;
    let secrets = test_aws_secrets_manager_client(&secrets_container).await;

    let storage = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&storage).await;

    let search_container = test_typesense_container().await;
    let search_factory = test_search_factory(&search_container).await;

    let db_container = test_database_container().await;
    test_root_database(&db_container).await;

    let db_provider = TestDatabaseProvider {
        container: db_container,
    };

    let tenant = create_tenant(
        &db_provider,
        &search_factory,
        &storage_factory,
        &secrets,
        config,
    )
    .await
    .unwrap();
}

/// Tests creating a tenant using a database search backend
#[tokio::test]
async fn test_create_tenant_database() {
    // TODO:
}
