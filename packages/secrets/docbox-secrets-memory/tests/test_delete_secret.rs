use docbox_secrets::SecretsManager;
use docbox_secrets_memory::MemorySecretManager;

#[tokio::test]
async fn test_delete_secret_memory_success() {
    let secrets_manager: Box<dyn SecretsManager> = Box::new(MemorySecretManager::default());

    // Should report a Created outcome
    secrets_manager.set_secret("test", "test").await.unwrap();

    // Should have a secret
    assert!(secrets_manager.has_secret("test").await.unwrap());

    // Delete the secret
    secrets_manager.delete_secret("test", true).await.unwrap();

    // Should not have a secret
    assert!(!secrets_manager.has_secret("test").await.unwrap());
}
