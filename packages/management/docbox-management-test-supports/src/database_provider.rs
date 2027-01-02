use std::{collections::HashMap, sync::Arc};

use docbox_database_test_supports::{
    DatabaseContainer, TEST_DB_PASSWORD, TEST_DB_USER, test_database_named,
    test_database_pool_config,
};
use docbox_management::{
    core::secrets::SecretsManager,
    database::{DatabasePoolCache, DatabaseProvider, DbPool, DbResult},
};
use docbox_secrets_test_supports::aws::test_sdk_config;

/// Management [DatabaseProvider] using a database container
pub struct TestDatabaseProvider {
    container: Arc<DatabaseContainer>,
}

impl TestDatabaseProvider {
    pub fn new(container: Arc<DatabaseContainer>) -> Self {
        Self { container }
    }
}

impl DatabaseProvider for TestDatabaseProvider {
    async fn connect(&self, database: &str) -> DbResult<DbPool> {
        Ok(test_database_named(&self.container, database).await)
    }
}

/// Creates and stores a root database secret
pub async fn create_root_database_secret(
    secrets: &dyn SecretsManager,
    root_secret_name: &str,
    username: &str,
    password: &str,
) {
    let data: HashMap<&'static str, String> = [
        ("username", username.to_string()),
        ("password", password.to_string()),
    ]
    .into_iter()
    .collect();
    let secret: String = serde_json::to_string(&data).unwrap();
    secrets.set_secret(root_secret_name, &secret).await.unwrap();
}

pub async fn create_test_database_pool_cache(
    secrets: &dyn SecretsManager,
    db_container: &DatabaseContainer,
) -> Arc<DatabasePoolCache> {
    let root_secret_name = "test-docbox-root";

    // Setup the root secret for the pool to use
    create_root_database_secret(secrets, root_secret_name, TEST_DB_USER, TEST_DB_PASSWORD).await;

    let pool_config = test_database_pool_config(db_container, root_secret_name.to_string()).await;
    let aws_config = test_sdk_config();

    let pool = DatabasePoolCache::from_config(aws_config, pool_config, secrets.boxed_clone());
    Arc::new(pool)
}
