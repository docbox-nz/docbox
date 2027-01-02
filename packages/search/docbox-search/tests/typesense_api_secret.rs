use docbox_database_test_supports::test_tenant;
use docbox_search_test_supports::typesense::{
    TEST_API_KEY, test_typesense_container, test_typesense_search_factory_with_secrets,
};
use docbox_secrets::{Secret, SecretsManager};
use docbox_secrets_memory::MemorySecretManager;
use std::collections::HashMap;

/// Tests that a typesense API key can be loaded from a secrets manager
/// secret and used with a request
#[tokio::test]
async fn test_typesense_api_secret() {
    let container = test_typesense_container().await;
    let secret_name = "typesense/test-secret";

    // Make a secret manager with the required secret
    let memory = MemorySecretManager::new(
        [(
            secret_name.to_string(),
            Secret::String(TEST_API_KEY.to_string()),
        )]
        .into_iter()
        .collect::<HashMap<_, _>>(),
        None,
    );
    let secrets: Box<dyn SecretsManager> = Box::new(memory);

    let search = test_typesense_search_factory_with_secrets(
        &container,
        secrets,
        None,
        Some(secret_name.to_string()),
    )
    .await;

    let index = search.create_search_index(&test_tenant());

    // Test that the client works (API key is lazily initialized)
    index.create_index().await.unwrap();
    index.delete_index().await.unwrap();
}
