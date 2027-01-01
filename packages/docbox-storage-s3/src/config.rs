use crate::error::S3StorageLayerFactoryConfigError;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

/// Configuration for the S3 storage layer
#[derive(Debug, Default, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct S3StorageLayerFactoryConfig {
    /// Endpoint to use for requests
    pub endpoint: S3Endpoint,
}

impl S3StorageLayerFactoryConfig {
    /// Load a [S3StorageLayerFactoryConfig] from the current environment
    pub fn from_env() -> Result<Self, S3StorageLayerFactoryConfigError> {
        let endpoint = S3Endpoint::from_env()?;
        Ok(Self { endpoint })
    }
}

/// Endpoint to use for S3 operations
#[derive(Debug, Default, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum S3Endpoint {
    /// AWS default endpoint
    #[default]
    Aws,
    /// Custom endpoint (RustFS, Minio, or other compatible)
    Custom(CustomS3Endpoint),
}

impl S3Endpoint {
    /// Load a [S3Endpoint] from the current environment
    pub fn from_env() -> Result<Self, S3StorageLayerFactoryConfigError> {
        let custom = CustomS3Endpoint::from_env()?;
        if let Some(custom) = custom {
            return Ok(Self::Custom(custom));
        }

        Ok(Self::Aws)
    }
}

/// Custom endpoint (RustFS, Minio, or other compatible)
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct CustomS3Endpoint {
    /// Endpoint URL
    pub endpoint: String,
    /// Endpoint to use for external requests (Presigned requests)
    pub external_endpoint: Option<String>,
    /// Access key ID to use
    pub access_key_id: String,
    /// Access key secret to use
    pub access_key_secret: String,
}

impl Debug for CustomS3Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CustomS3Endpoint")
            .field("endpoint", &self.endpoint)
            .field("external_endpoint", &self.external_endpoint)
            .finish()
    }
}

impl CustomS3Endpoint {
    /// Load a [S3Endpoint] from the current environment
    pub fn from_env() -> Result<Option<Self>, S3StorageLayerFactoryConfigError> {
        let endpoint_url = match std::env::var("DOCBOX_S3_ENDPOINT").ok() {
            Some(value) => value,
            None => return Ok(None),
        };

        let access_key_id = std::env::var("DOCBOX_S3_ACCESS_KEY_ID")
            .map_err(|_| S3StorageLayerFactoryConfigError::MissingAccessKeyId)?;
        let access_key_secret = std::env::var("DOCBOX_S3_ACCESS_KEY_SECRET")
            .map_err(|_| S3StorageLayerFactoryConfigError::MissingAccessKeySecret)?;

        let external_endpoint = std::env::var("DOCBOX_S3_EXTERNAL_ENDPOINT").ok();

        Ok(Some(CustomS3Endpoint {
            endpoint: endpoint_url,
            external_endpoint,
            access_key_id,
            access_key_secret,
        }))
    }
}
