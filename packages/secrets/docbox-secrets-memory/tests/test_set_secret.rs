use docbox_secrets::{Secret, SecretsManager, SetSecretOutcome};
use docbox_secrets_memory::MemorySecretManager;

#[tokio::test]
async fn test_set_secret_memory_success() {
    let secrets_manager: Box<dyn SecretsManager> = Box::new(MemorySecretManager::default());

    // Should not have a secret
    assert!(!secrets_manager.has_secret("test").await.unwrap());

    // Create secret
    secrets_manager.set_secret("test", "test").await.unwrap();

    // Should retrieve the same value
    let value = secrets_manager.get_secret("test").await.unwrap();
    assert_eq!(value, Some(Secret::String("test".to_string())));

    // Should report a Updated outcome
    let outcome = secrets_manager.set_secret("test", "test-2").await.unwrap();
    assert_eq!(outcome, SetSecretOutcome::Updated);

    // Should retrieve the new value
    let value = secrets_manager.get_secret("test").await.unwrap();
    assert_eq!(value, Some(Secret::String("test-2".to_string())));
}
