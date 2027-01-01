use crate::{
    S3Client, S3Endpoint, S3StorageLayerFactoryConfig, config::CustomS3Endpoint,
    layer::S3StorageLayer,
};
use aws_config::SdkConfig;
use aws_sdk_s3::config::Credentials;
use docbox_storage::{StorageBackend, StorageBackendFactory, StorageLayerOptions};

/// Storage layer factory backend by a S3 compatible service
#[derive(Clone)]
pub struct S3StorageLayerFactory {
    /// Client to access S3
    client: S3Client,
    /// Optional different client for creating presigned external requests
    external_client: Option<S3Client>,
}

impl S3StorageLayerFactory {
    fn aws(aws_config: &SdkConfig) -> Self {
        let client = S3Client::new(aws_config);

        Self {
            client,
            external_client: None,
        }
    }

    fn custom_endpoint(aws_config: &SdkConfig, endpoint: CustomS3Endpoint) -> Self {
        let CustomS3Endpoint {
            endpoint,
            external_endpoint,
            access_key_id,
            access_key_secret,
        } = endpoint;

        let credentials = Credentials::new(
            access_key_id,
            access_key_secret,
            None,
            None,
            "docbox_key_provider",
        );

        // Enforces the "path" style for S3 bucket access
        let config_builder = aws_sdk_s3::config::Builder::from(aws_config)
            .force_path_style(true)
            .endpoint_url(endpoint)
            .credentials_provider(credentials);

        // Create an external client for external s3 requests if needed
        let external_client = match external_endpoint {
            Some(external_endpoint) => {
                let config = config_builder
                    .clone()
                    .endpoint_url(external_endpoint)
                    .build();
                let client = S3Client::from_conf(config);
                Some(client)
            }
            None => None,
        };

        let config = config_builder.build();
        let client = S3Client::from_conf(config);

        Self {
            client,
            external_client,
        }
    }

    /// Create a [S3StorageLayerFactory] from a config
    pub fn from_config(aws_config: &SdkConfig, config: S3StorageLayerFactoryConfig) -> Self {
        match config.endpoint {
            S3Endpoint::Aws => {
                tracing::debug!("using aws s3 storage layer");
                Self::aws(aws_config)
            }
            S3Endpoint::Custom(custom) => {
                tracing::debug!("using custom s3 storage layer");
                Self::custom_endpoint(aws_config, custom)
            }
        }
    }
}

impl StorageBackendFactory for S3StorageLayerFactory {
    fn create_layer(&self, options: StorageLayerOptions) -> Box<dyn StorageBackend> {
        Box::new(S3StorageLayer::new(
            self.client.clone(),
            self.external_client.clone(),
            options.bucket_name,
        ))
    }

    fn clone_backend(&self) -> Box<dyn StorageBackendFactory> {
        Box::new(self.clone())
    }
}
