use std::sync::Arc;

use docbox_core::{
    database::{
        DatabasePoolCache,
        create::{check_database_exists, check_database_role_exists},
        models::tenant::Tenant,
        sqlx::types::uuid::uuid,
    },
    search::{DatabaseSearchConfig, DatabaseSearchIndexFactory},
    secrets::SecretManager,
    tenant::tenant_options_ext::TenantOptionsExt,
};
use docbox_database_test_supports::{
    test_database_container, test_database_pool_config, test_root_database,
};
use docbox_management::tenant::create_tenant::{CreateTenantConfig, create_tenant};
use docbox_search_test_supports::typesense::{test_search_factory, test_typesense_container};
use docbox_secrets_test_supports::aws::{
    test_aws_secrets_manager_client, test_loker_container, test_sdk_config,
};
use docbox_storage_test_supports::rustfs::{test_rustfs_container, test_storage_factory};

use crate::common::database_provider::TestDatabaseProvider;

mod common;

/// Asserts the tenant db record matches the config values
fn assert_tenant_matches_config(tenant: &Tenant, config: &CreateTenantConfig) {
    assert_eq!(tenant.id, config.id);
    assert_eq!(tenant.name, config.name);
    assert_eq!(tenant.env, config.env);
    assert_eq!(tenant.db_name, config.db_name);
    assert_eq!(tenant.db_secret_name, config.db_secret_name);
    assert_eq!(tenant.db_iam_user_name, None);
    assert_eq!(tenant.s3_name, config.storage_bucket_name);
    assert_eq!(tenant.os_index_name, config.search_index_name);
}

/// Asserts that the secret manager contains the secret for the tenant and that the value matches
async fn assert_tenant_db_user_secret_exists(secrets: &SecretManager, config: &CreateTenantConfig) {
    let secret = secrets
        .get_secret(config.db_secret_name.as_ref().unwrap())
        .await
        .unwrap()
        .unwrap();

    let value = match secret {
        docbox_core::secrets::Secret::String(value) => value,
        docbox_core::secrets::Secret::Binary(_) => panic!("unexpected binary db user secret"),
    };

    let parsed: serde_json::Value = serde_json::from_str(&value).unwrap();
    let obj = parsed.as_object().expect("user secret was not an object");
    let username = obj
        .get("username")
        .expect("username must be present")
        .as_str()
        .expect("username must be a string");
    let password = obj
        .get("password")
        .expect("password must be present")
        .as_str()
        .expect("password must be a string");

    assert_eq!(username, config.db_role_name);
    assert!(password.len() == 30);
}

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

    let secrets_container = test_loker_container().await;
    let secrets = test_aws_secrets_manager_client(&secrets_container).await;

    let storage = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&storage).await;

    let search_container = test_typesense_container().await;
    let search_factory = test_search_factory(&search_container).await;

    let db_container = test_database_container().await;
    let root_db = test_root_database(&db_container).await;

    let db_provider = TestDatabaseProvider {
        container: db_container,
    };

    let tenant = create_tenant(
        &db_provider,
        &search_factory,
        &storage_factory,
        &secrets,
        config.clone(),
    )
    .await
    .unwrap();

    // Check the created tenant matches
    assert_tenant_matches_config(&tenant, &config);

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
    assert_tenant_db_user_secret_exists(&secrets, &config).await;

    // Check storage bucket exists
    let bucket_exists = storage_factory
        .create_layer(tenant.storage_layer_options())
        .bucket_exists()
        .await
        .unwrap();
    assert!(bucket_exists);

    // Check search index exists
    let search_exists = search_factory
        .create_search_index(&tenant)
        .index_exists()
        .await
        .unwrap();
    assert!(search_exists);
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

    let root_secret_name = "test-root-password".to_string();

    let secrets_container = test_loker_container().await;
    let secrets = test_aws_secrets_manager_client(&secrets_container).await;

    secrets
        .set_secret(
            &root_secret_name,
            "{\"username\":\"docbox\",\"password\":\"docbox\"}",
        )
        .await
        .unwrap();

    let storage = test_rustfs_container().await;
    let storage_factory = test_storage_factory(&storage).await;

    let db_container = test_database_container().await;
    let root_db = test_root_database(&db_container).await;

    let aws_config = test_sdk_config();
    let pool = DatabasePoolCache::from_config(
        aws_config,
        test_database_pool_config(&db_container, root_secret_name).await,
        secrets.clone(),
    );

    let search_factory =
        DatabaseSearchIndexFactory::from_config(Arc::new(pool), DatabaseSearchConfig::default())
            .unwrap();
    let search_factory = docbox_core::search::SearchIndexFactory::Database(search_factory);

    let db_provider = TestDatabaseProvider {
        container: db_container,
    };

    let tenant = create_tenant(
        &db_provider,
        &search_factory,
        &storage_factory,
        &secrets,
        config.clone(),
    )
    .await
    .unwrap();

    // Check the created tenant matches
    assert_tenant_matches_config(&tenant, &config);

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
    assert_tenant_db_user_secret_exists(&secrets, &config).await;

    // Check storage bucket exists
    let bucket_exists = storage_factory
        .create_layer(tenant.storage_layer_options())
        .bucket_exists()
        .await
        .unwrap();
    assert!(bucket_exists);

    // Check search index exists
    // (Database search is a special case, this always returns false)
    let search_exists = search_factory
        .create_search_index(&tenant)
        .index_exists()
        .await
        .unwrap();
    assert!(!search_exists);
}
