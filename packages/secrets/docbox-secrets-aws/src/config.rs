use eyre::Context;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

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

/// Endpoint to use for secrets manager operations
#[derive(Debug, Default, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AwsSecretsEndpoint {
    /// AWS default endpoint
    #[default]
    Aws,
    /// Custom endpoint (Loker or other compatible)
    Custom(CustomSecretsEndpoint),
}

impl AwsSecretsEndpoint {
    /// Load a [SecretsEndpoint] from the current environment
    pub fn from_env() -> eyre::Result<Self> {
        let custom = CustomSecretsEndpoint::from_env()?;
        if let Some(custom) = custom {
            return Ok(Self::Custom(custom));
        }

        Ok(Self::Aws)
    }
}

/// Custom endpoint (Loker or other compatible)
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct CustomSecretsEndpoint {
    /// Endpoint URL
    pub endpoint: String,
    /// Access key ID to use
    pub access_key_id: String,
    /// Access key secret to use
    pub access_key_secret: String,
}

impl Debug for CustomSecretsEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CustomS3Endpoint")
            .field("endpoint", &self.endpoint)
            .finish()
    }
}

impl CustomSecretsEndpoint {
    /// Load a [CustomS3Endpoint] from the current environment
    pub fn from_env() -> eyre::Result<Option<Self>> {
        let endpoint_url = match std::env::var("DOCBOX_SECRETS_ENDPOINT").ok() {
            Some(value) => value,
            None => return Ok(None),
        };

        let access_key_id = std::env::var("DOCBOX_SECRETS_ACCESS_KEY_ID").wrap_err(
            "cannot use DOCBOX_SECRETS_ENDPOINT without specifying DOCBOX_SECRETS_ACCESS_KEY_ID",
        )?;
        let access_key_secret = std::env::var("DOCBOX_SECRETS_ACCESS_KEY_SECRET").wrap_err(
            "cannot use DOCBOX_SECRETS_ENDPOINT without specifying DOCBOX_SECRETS_ACCESS_KEY_SECRET",
        )?;

        Ok(Some(CustomSecretsEndpoint {
            endpoint: endpoint_url,
            access_key_id,
            access_key_secret,
        }))
    }
}
