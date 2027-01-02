use docbox_secrets::{Secret, SecretsManager, SetSecretOutcome};
use docbox_secrets_memory::MemorySecretManager;

#[tokio::test]
async fn test_create_secret_memory_success() {
    let secrets_manager: Box<dyn SecretsManager> = Box::new(MemorySecretManager::default());

    // Should not have a secret
    assert!(!secrets_manager.has_secret("test").await.unwrap());

    // Should report a Created outcome
    let outcome = secrets_manager.set_secret("test", "test").await.unwrap();
    assert_eq!(outcome, SetSecretOutcome::Created);

    // Should retrieve the same value
    let value = secrets_manager.get_secret("test").await.unwrap();
    assert_eq!(value, Some(Secret::String("test".to_string())));
}
