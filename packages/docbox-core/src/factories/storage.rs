use aws_config::SdkConfig;
use docbox_storage::{StorageBackendError, StorageBackendFactory, error::map_box_error};
use docbox_storage_s3::{S3StorageLayerFactory, S3StorageLayerFactoryConfig};
use serde::{Deserialize, Serialize};

/// Configuration for a storage layer factory
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum StorageLayerFactoryConfig {
    /// Config for a S3 backend
    S3(S3StorageLayerFactoryConfig),
}

impl Default for StorageLayerFactoryConfig {
    fn default() -> Self {
        Self::S3(Default::default())
    }
}

impl StorageLayerFactoryConfig {
    /// Load the configuration from the current environment variables
    pub fn from_env() -> Result<Self, Box<dyn StorageBackendError>> {
        S3StorageLayerFactoryConfig::from_env()
            .map(Self::S3)
            .map_err(map_box_error)
    }
}

/// Creates a new [StorageBackendFactory] from the provided config
pub fn create_storage_backend_factory_from_config(
    aws_config: &SdkConfig,
    config: StorageLayerFactoryConfig,
) -> Box<dyn StorageBackendFactory> {
    match config {
        StorageLayerFactoryConfig::S3(config) => {
            Box::new(S3StorageLayerFactory::from_config(aws_config, config))
        }
    }
}
