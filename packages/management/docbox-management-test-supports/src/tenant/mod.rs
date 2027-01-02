use std::{any::Any, sync::Arc};

use docbox_database_test_supports::{DatabaseContainer, test_root_database};
use docbox_management::{
    core::{
        search::SearchIndexFactory,
        secrets::{Secret, SecretsManager},
        storage::StorageBackendFactory,
    },
    database::{DatabasePoolCache, models::tenant::Tenant},
    tenant::create_tenant::{CreateTenantConfig, create_tenant},
};

use crate::database_provider::{TestDatabaseProvider, create_test_database_pool_cache};

pub mod database;
pub mod typesense;

pub struct TestRunnerTenant {
    /// Containers that need to be kept alive for the tests to run
    containers: Vec<Box<dyn Any>>,

    pub secrets: Box<dyn SecretsManager>,
    pub storage: Box<dyn StorageBackendFactory>,
    pub search: Box<dyn SearchIndexFactory>,
    pub database: Arc<DatabasePoolCache>,
    pub db_provider: TestDatabaseProvider,

    pub tenant: Tenant,
}

impl TestRunnerTenant {
    fn new(
        secrets: Box<dyn SecretsManager>,
        storage: Box<dyn StorageBackendFactory>,
        search: Box<dyn SearchIndexFactory>,
        database: Arc<DatabasePoolCache>,
        db_provider: TestDatabaseProvider,

        tenant: Tenant,
    ) -> Self {
        Self {
            containers: Vec::new(),
            secrets,
            storage,
            search,
            database,
            db_provider,
            tenant,
        }
    }

    fn add_container<T: Any>(&mut self, container: T) {
        self.containers.push(Box::new(container));
    }

    async fn create(
        secrets: Box<dyn SecretsManager>,
        storage: Box<dyn StorageBackendFactory>,
        search: Box<dyn SearchIndexFactory>,
        db_container: Arc<DatabaseContainer>,
        config: CreateTenantConfig,
    ) -> Self {
        let pool = create_test_database_pool_cache(secrets.as_ref(), &db_container).await;
        let db_provider = TestDatabaseProvider::new(db_container.clone());

        // Root database must be initialized before creating
        _ = test_root_database(&db_container).await;

        let tenant = create_tenant(
            &db_provider,
            search.as_ref(),
            storage.as_ref(),
            secrets.as_ref(),
            config,
        )
        .await
        .unwrap();

        Self::new(secrets, storage, search, pool, db_provider, tenant)
    }
}

/// Asserts the tenant db record matches the config values
pub fn assert_tenant_matches_config(tenant: &Tenant, config: &CreateTenantConfig) {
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
pub async fn assert_tenant_db_user_secret_exists(
    secrets: &dyn SecretsManager,
    config: &CreateTenantConfig,
) {
    let secret = secrets
        .get_secret(config.db_secret_name.as_ref().unwrap())
        .await
        .unwrap()
        .unwrap();

    let value = match secret {
        Secret::String(value) => value,
        Secret::Binary(_) => panic!("unexpected binary db user secret"),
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
