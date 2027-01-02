use docbox_core::{
    database::{
        create::{check_database_exists, check_database_role_exists},
        sqlx::types::uuid::uuid,
    },
    tenant::tenant_options_ext::TenantOptionsExt,
};
use docbox_management::tenant::create_tenant::CreateTenantConfig;
use docbox_management_test_supports::tenant::{
    TestRunnerTenant, assert_tenant_db_user_secret_exists, assert_tenant_matches_config,
    database::create_docbox_postgres_search_tenant,
    typesense::create_docbox_typesense_search_tenant,
};

/// Tests creating a tenant using a opensearch search backend
#[tokio::test]
async fn test_create_tenant_opensearch() {
    // TODO:
}

/// Tests creating a tenant using a typesense search backend
#[tokio::test]
async fn test_create_tenant_typesense() {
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

    let test_tenant = create_docbox_typesense_search_tenant(config.clone()).await;
    test_tenant_creation(&test_tenant, &config, false).await;
}

/// Tests creating a tenant using a database search backend
#[tokio::test]
async fn test_create_tenant_database() {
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

    let test_tenant = create_docbox_postgres_search_tenant(config.clone()).await;
    test_tenant_creation(&test_tenant, &config, true).await;
}

/// Checks tenant creation succeeds and individual factories work
async fn test_tenant_creation(
    test_tenant: &TestRunnerTenant,
    config: &CreateTenantConfig,
    skip_search_exists: bool,
) {
    let tenant = &test_tenant.tenant;
    let root_db = test_tenant.database.get_root_pool().await.unwrap();

    // Check the created tenant matches
    assert_tenant_matches_config(tenant, config);

    // Check the tenant db exists
    let db_exists = check_database_exists(&root_db, &config.db_name)
        .await
        .unwrap();
    assert!(db_exists);

    // Check tenant db role exists
    let role_exists = check_database_role_exists(&root_db, &config.db_role_name)
        .await
        .unwrap();
    assert!(role_exists);

    // Check user secret exists
    assert_tenant_db_user_secret_exists(test_tenant.secrets.as_ref(), config).await;

    // Check storage bucket exists
    let bucket_exists = test_tenant
        .storage
        .create_storage(tenant.storage_layer_options())
        .bucket_exists()
        .await
        .unwrap();
    assert!(bucket_exists);

    // The database search implementation will always report that it does not exist
    if !skip_search_exists {
        // Check search index exists
        let search_exists = test_tenant
            .search
            .create_search_index(tenant)
            .index_exists()
            .await
            .unwrap();
        assert!(search_exists);
    }
}
