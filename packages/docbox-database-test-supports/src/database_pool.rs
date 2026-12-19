use std::{collections::HashMap, sync::Arc};

use docbox_database::DatabasePoolCache;
use docbox_secrets::SecretManager;
use docbox_secrets_test_supports::aws::test_sdk_config;

use crate::{DatabaseContainer, TEST_DB_PASSWORD, TEST_DB_USER, test_database_pool_config};

/// Creates and stores a root database secret
pub async fn create_database_secret(
    secrets: &SecretManager,
    secret_name: &str,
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
    secrets.set_secret(secret_name, &secret).await.unwrap();
}

/// Creates a database pool cache for within tests
pub async fn create_test_database_pool_cache(
    secrets: &SecretManager,
    db_container: &DatabaseContainer,
) -> Arc<DatabasePoolCache> {
    let root_secret_name = "test-docbox-root";

    // Setup the root secret for the pool to use
    create_database_secret(secrets, root_secret_name, TEST_DB_USER, TEST_DB_PASSWORD).await;

    let pool_config = test_database_pool_config(db_container, root_secret_name.to_string()).await;
    let aws_config = test_sdk_config();

    let pool = DatabasePoolCache::from_config(aws_config, pool_config, secrets.clone());
    Arc::new(pool)
}
