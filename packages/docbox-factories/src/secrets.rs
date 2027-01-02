use aws_config::SdkConfig;
use docbox_secrets::{Secret, SecretsManager};
use docbox_secrets_aws::{AwsSecretManager, AwsSecretManagerConfig};
use docbox_secrets_memory::{MemorySecretManager, MemorySecretManagerConfig};
use serde::{Deserialize, Serialize};

/// Configuration for a secrets manager
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum SecretsManagerConfig {
    /// AWS secret manager
    Aws(AwsSecretManagerConfig),

    /// In-memory secret manager
    Memory(MemorySecretManagerConfig),
}

impl Default for SecretsManagerConfig {
    fn default() -> Self {
        Self::Aws(Default::default())
    }
}

impl SecretsManagerConfig {
    /// Get the current secret manager config from environment variables
    pub fn from_env() -> eyre::Result<Self> {
        let variant = match std::env::var("DOCBOX_SECRET_MANAGER") {
            Ok(value) => value,
            Err(std::env::VarError::NotPresent) => "aws".to_string(),
            Err(error) => return Err(error.into()),
        };

        match variant.as_str() {
            "memory" => MemorySecretManagerConfig::from_env().map(Self::Memory),
            "aws" => AwsSecretManagerConfig::from_env().map(Self::Aws),
            _ => eyre::bail!("DOCBOX_SECRET_MANAGER must be either 'aws' or 'memory'"),
        }
    }
}

/// Create the [SecretsManager] from the provided `config`
///
/// The `aws_config` is required to provide aws specific settings when the AWS secret
/// manager is used
pub fn create_secrets_manager_from_config(
    aws_config: &SdkConfig,
    config: SecretsManagerConfig,
) -> Box<dyn SecretsManager> {
    match config {
        SecretsManagerConfig::Memory(config) => {
            tracing::debug!("using in memory secret manager");
            Box::new(MemorySecretManager::new(
                config
                    .secrets
                    .into_iter()
                    .map(|(key, value)| (key, Secret::String(value)))
                    .collect(),
                config.default.map(Secret::String),
            )) as Box<dyn SecretsManager>
        }

        SecretsManagerConfig::Aws(config) => {
            tracing::debug!("using aws secret manager");
            Box::new(AwsSecretManager::from_config(aws_config, config)) as Box<dyn SecretsManager>
        }
    }
}
