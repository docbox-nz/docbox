//! # AWS secret manager
//!
//! Secret manager backed by [AWS secrets manager](https://docs.aws.amazon.com/secretsmanager/).
//! Inherits the loaded [SdkConfig] and all configuration provided to it.
//!
//! # Environment Variables
//!
//! * `DOCBOX_SECRETS_ENDPOINT` - URL to use when using a custom secrets manager endpoint
//! * `DOCBOX_SECRETS_ACCESS_KEY_ID` - Access key ID when using a custom secrets manager endpoint
//! * `DOCBOX_SECRETS_ACCESS_KEY_SECRET` - Access key secret when using a custom secrets manager endpoint
//!

use async_trait::async_trait;
use aws_config::SdkConfig;
use aws_sdk_secretsmanager::config::{Credentials, SharedCredentialsProvider};
use docbox_secrets::{Secret, SecretsManager, SetSecretOutcome};
use eyre::Context;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

type SecretsManagerClient = aws_sdk_secretsmanager::Client;

/// Config for the JSON secret manager
#[derive(Debug, Default, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AwsSecretManagerConfig {
    /// Endpoint to use for requests
    pub endpoint: AwsSecretsEndpoint,
}

impl AwsSecretManagerConfig {
    /// Load a [AwsSecretManagerConfig] from the current environment
    pub fn from_env() -> eyre::Result<Self> {
        let endpoint = AwsSecretsEndpoint::from_env()?;
        Ok(Self { endpoint })
    }
}

/// AWS secrets manager backed secrets
#[derive(Clone)]
pub struct AwsSecretManager {
    client: SecretsManagerClient,
}

/// Endpoint to use for secrets manager operations
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AwsSecretsEndpoint {
    /// AWS default endpoint
    #[default]
    Aws,
    /// Custom endpoint (Loker or other compatible)
    Custom {
        /// Endpoint URL
        endpoint: String,
        /// Access key ID to use
        access_key_id: String,
        /// Access key secret to use
        access_key_secret: String,
    },
}

impl Debug for AwsSecretsEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Aws => write!(f, "Aws"),
            Self::Custom { endpoint, .. } => f
                .debug_struct("Custom")
                .field("endpoint", endpoint)
                .finish(),
        }
    }
}

impl AwsSecretsEndpoint {
    /// Load a [SecretsEndpoint] from the current environment
    pub fn from_env() -> eyre::Result<Self> {
        match std::env::var("DOCBOX_SECRETS_ENDPOINT") {
            // Using a custom secrets endpoint
            Ok(endpoint_url) => {
                let access_key_id = std::env::var("DOCBOX_SECRETS_ACCESS_KEY_ID")
                    .wrap_err("cannot use DOCBOX_SECRETS_ACCESS_KEY_ID without specifying DOCBOX_SECRETS_ACCESS_KEY_ID")?;
                let access_key_secret = std::env::var("DOCBOX_SECRETS_ACCESS_KEY_SECRET")
                    .wrap_err("cannot use DOCBOX_SECRETS_ACCESS_KEY_SECRET without specifying DOCBOX_SECRETS_ACCESS_KEY_SECRET")?;

                Ok(AwsSecretsEndpoint::Custom {
                    endpoint: endpoint_url,
                    access_key_id,
                    access_key_secret,
                })
            }
            Err(_) => Ok(AwsSecretsEndpoint::Aws),
        }
    }
}

impl AwsSecretManager {
    /// Create a [AwsSecretManager] from a [SdkConfig]
    pub fn from_config(aws_config: &SdkConfig, config: AwsSecretManagerConfig) -> Self {
        let client = match config.endpoint {
            AwsSecretsEndpoint::Aws => SecretsManagerClient::new(aws_config),
            AwsSecretsEndpoint::Custom {
                endpoint,
                access_key_id,
                access_key_secret,
            } => {
                // Apply custom credentials and endpoint
                let credentials =
                    Credentials::new(access_key_id, access_key_secret, None, None, "docbox");
                let aws_config = aws_config
                    .to_builder()
                    .endpoint_url(endpoint)
                    .credentials_provider(SharedCredentialsProvider::new(credentials))
                    .build();
                SecretsManagerClient::new(&aws_config)
            }
        };

        Self::new(client)
    }

    /// Create a [AwsSecretManager] from a [SecretsManagerClient]
    pub fn new(client: SecretsManagerClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl SecretsManager for AwsSecretManager {
    #[tracing::instrument(skip(self))]
    async fn get_secret(&self, name: &str) -> eyre::Result<Option<Secret>> {
        let result = match self.client.get_secret_value().secret_id(name).send().await {
            Ok(value) => value,
            Err(error) => {
                if error
                    .as_service_error()
                    .is_some_and(|value| value.is_resource_not_found_exception())
                {
                    return Ok(None);
                }

                tracing::error!(?error, "failed to get secret value");
                return Err(eyre::Report::new(error));
            }
        };

        if let Some(value) = result.secret_string {
            return Ok(Some(Secret::String(value)));
        }

        if let Some(value) = result.secret_binary {
            return Ok(Some(Secret::Binary(value.into_inner())));
        }

        Ok(None)
    }

    #[tracing::instrument(skip(self))]
    async fn has_secret(&self, name: &str) -> eyre::Result<bool> {
        self.get_secret(name).await.map(|value| value.is_some())
    }

    #[tracing::instrument(skip(self, value))]
    async fn set_secret(&self, name: &str, value: &str) -> eyre::Result<SetSecretOutcome> {
        let error = match self
            .client
            .create_secret()
            .secret_string(value)
            .name(name)
            .send()
            .await
        {
            Ok(_) => return Ok(SetSecretOutcome::Created),
            Err(err) => err,
        };

        // Handle secret already existing
        if error
            .as_service_error()
            .is_some_and(|value| value.is_resource_exists_exception())
        {
            tracing::debug!("secret already exists, updating secret");

            self.client
                .update_secret()
                .secret_string(value)
                .secret_id(name)
                .send()
                .await
                .inspect_err(|error| tracing::error!(?error, "failed to update secret"))
                .wrap_err("failed to update secret")?;

            return Ok(SetSecretOutcome::Updated);
        }

        tracing::error!(?error, "failed to create secret");
        Err(eyre::Report::new(error))
    }

    #[tracing::instrument(skip(self))]
    async fn delete_secret(&self, name: &str, force: bool) -> eyre::Result<()> {
        let error = match self
            .client
            .delete_secret()
            .secret_id(name)
            .force_delete_without_recovery(force)
            .send()
            .await
        {
            Ok(_) => return Ok(()),
            Err(error) => error,
        };

        // Handle secret doesn't exist
        if error
            .as_service_error()
            .is_some_and(|value| value.is_resource_not_found_exception())
        {
            tracing::debug!("secret does not exist");
            return Ok(());
        }

        tracing::error!(?error, "failed to create secret");
        Err(eyre::Report::new(error))
    }

    fn boxed_clone(&self) -> Box<dyn SecretsManager> {
        Box::new(self.clone())
    }
}
