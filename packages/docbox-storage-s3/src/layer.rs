use async_trait::async_trait;
use aws_sdk_s3::{
    presigning::PresigningConfig,
    types::{
        BucketLifecycleConfiguration, BucketLocationConstraint, CorsConfiguration, CorsRule,
        CreateBucketConfiguration, LifecycleExpiration, LifecycleRule, LifecycleRuleFilter,
        NotificationConfiguration, QueueConfiguration, Tag,
    },
};
use bytes::Bytes;
use chrono::{DateTime, TimeDelta, Utc};
use docbox_storage::{
    CreateBucketOutcome, FileStream, PresignedRequest, StorageBackend, StorageLayerError,
    UploadFileOptions, UploadFileTag,
};
use itertools::Itertools;
use std::{error::Error, time::Duration};

use super::S3Client;
use super::aws_file_stream::AwsFileStream;
use super::error::S3StorageError;

const MIGRATION_NAMES: &[&str] = &["m1_storage_lifecycle_rules"];

fn map_presigned_request(req: aws_sdk_s3::presigning::PresignedRequest) -> PresignedRequest {
    PresignedRequest {
        method: req.method().to_string(),
        uri: req.uri().to_string(),
        headers: req
            .headers()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
    }
}

/// Storage layer backend by a S3 compatible service
#[derive(Clone)]
pub struct S3StorageLayer {
    /// Name of the bucket to use
    bucket_name: String,

    /// Client to access S3
    client: S3Client,

    /// Optional different client for creating presigned external requests
    external_client: Option<S3Client>,
}

impl S3StorageLayer {
    /// Create a new S3 storage layer from the client and bucket name
    pub(super) fn new(
        client: S3Client,
        external_client: Option<S3Client>,
        bucket_name: String,
    ) -> Self {
        Self {
            bucket_name,
            client,
            external_client,
        }
    }

    /// Migration to add storage lifecycle rules tags to the storage bucket
    /// to allow expiring objects
    async fn m1_storage_lifecycle_rules(&self) -> Result<(), StorageLayerError> {
        let existing_lifecycle_configuration_rules = match self
            .client
            .get_bucket_lifecycle_configuration()
            .bucket(&self.bucket_name)
            .send()
            .await
            .inspect_err(|error| {
                tracing::error!(
                    ?error,
                    "failed to get existing bucket lifecycle configuration"
                )
            }) {
            Ok(value) => value.rules,
            Err(error) => match error.as_service_error() {
                // Tolerate NoSuchLifecycleConfiguration error for buckets that have no rules yet
                Some(error)
                    if error
                        .meta()
                        .code()
                        .is_some_and(|code| code == "NoSuchLifecycleConfiguration") =>
                {
                    None
                }

                _ => return Err(S3StorageError::GetBucketLifecycleConfiguration(error).into()),
            },
        };

        self.client
            .put_bucket_lifecycle_configuration()
            .bucket(&self.bucket_name)
            .lifecycle_configuration(
                BucketLifecycleConfiguration::builder()
                    // Copy existing lifecycle rules
                    .set_rules(existing_lifecycle_configuration_rules)
                    // expire: 1d (1 day file expiry rule)
                    .rules(
                        LifecycleRule::builder()
                            .id("expire-1d")
                            .status(aws_sdk_s3::types::ExpirationStatus::Enabled)
                            .filter(
                                LifecycleRuleFilter::builder()
                                    .tag(
                                        Tag::builder()
                                            .key("expire")
                                            .value("1d")
                                            .build()
                                            .expect("invalid tag"),
                                    )
                                    .build(),
                            )
                            .expiration(LifecycleExpiration::builder().days(1).build())
                            .build()
                            .expect("invalid lifecycle rule configuration"),
                    )
                    // expire: 30d (30 day file expiry rule)
                    .rules(
                        LifecycleRule::builder()
                            .id("expire-30d")
                            .status(aws_sdk_s3::types::ExpirationStatus::Enabled)
                            .filter(
                                LifecycleRuleFilter::builder()
                                    .tag(
                                        Tag::builder()
                                            .key("expire")
                                            .value("30d")
                                            .build()
                                            .expect("invalid tag"),
                                    )
                                    .build(),
                            )
                            .expiration(LifecycleExpiration::builder().days(30).build())
                            .build()
                            .expect("invalid lifecycle rule configuration"),
                    )
                    .build()
                    .expect("invalid lifecycle configuration"),
            )
            .send()
            .await
            .inspect_err(|error| {
                tracing::error!(?error, "failed to put bucket lifecycle configuration")
            })
            .map_err(S3StorageError::PutBucketLifecycleConfiguration)?;

        Ok(())
    }
}

#[async_trait]
impl StorageBackend for S3StorageLayer {
    fn bucket_name(&self) -> String {
        self.bucket_name.clone()
    }

    #[tracing::instrument(skip(self))]
    async fn create_bucket(&self) -> Result<CreateBucketOutcome, StorageLayerError> {
        let bucket_region = self
            .client
            .config()
            .region()
            .ok_or(S3StorageError::MissingRegion)?
            .to_string();

        let mut builder = self.client.create_bucket().bucket(&self.bucket_name);

        // For some silly reason AWS will chuck you back a InvalidLocationConstraint error if you try
        // using the default region (us-east-1) as the bucket constraint location when creating a bucket
        //
        // The only way around this is to just simply exclude that region when creating buckets :facepalm:
        if bucket_region != "us-east-1" {
            let constraint = BucketLocationConstraint::from(bucket_region.as_str());
            let cfg = CreateBucketConfiguration::builder()
                .location_constraint(constraint)
                .build();
            builder = builder.create_bucket_configuration(cfg)
        }

        if let Err(error) = builder.send().await {
            let already_exists = error
                .as_service_error()
                .is_some_and(|value| value.is_bucket_already_owned_by_you());

            // Bucket has already been created
            if already_exists {
                tracing::debug!("bucket already exists");
                return Ok(CreateBucketOutcome::Existing);
            }

            tracing::error!(?error, "failed to create bucket");
            return Err(S3StorageError::CreateBucket(error).into());
        }

        Ok(CreateBucketOutcome::New)
    }

    #[tracing::instrument(skip(self))]
    async fn bucket_exists(&self) -> Result<bool, StorageLayerError> {
        if let Err(error) = self
            .client
            .head_bucket()
            .bucket(&self.bucket_name)
            .send()
            .await
        {
            // Handle not found error (In this case its an indicator and not an error)
            if error
                .as_service_error()
                .is_some_and(|error| error.is_not_found())
            {
                return Ok(false);
            }

            return Err(S3StorageError::HeadBucket(error).into());
        }

        Ok(true)
    }

    #[tracing::instrument(skip(self))]
    async fn delete_bucket(&self) -> Result<(), StorageLayerError> {
        if let Err(error) = self
            .client
            .delete_bucket()
            .bucket(&self.bucket_name)
            .send()
            .await
        {
            // Handle the bucket not existing
            // (This is not a failure and indicates the bucket is already deleted)
            if error
                .as_service_error()
                .and_then(|err| err.meta().code())
                .is_some_and(|code| code == "NoSuchBucket")
            {
                tracing::debug!("bucket did not exist");
                return Ok(());
            }

            tracing::error!(?error, "failed to delete bucket");

            return Err(S3StorageError::DeleteBucket(error).into());
        }

        Ok(())
    }

    #[tracing::instrument(skip(self, body), fields(body_length = body.len()))]
    async fn upload_file(
        &self,
        key: &str,
        body: Bytes,
        options: UploadFileOptions,
    ) -> Result<(), StorageLayerError> {
        let tagging = options.tags.map(|tags| {
            tags.into_iter()
                .map(|tag| match tag {
                    UploadFileTag::ExpireDays1 => "expire=1d",
                    UploadFileTag::ExpireDays30 => "expire=30d",
                })
                .join("&")
        });

        self.client
            .put_object()
            .bucket(&self.bucket_name)
            .content_type(options.content_type)
            .key(key)
            .set_tagging(tagging)
            .body(body.into())
            .send()
            .await
            .map_err(|error| {
                tracing::error!(?error, "failed to store file object");
                S3StorageError::PutObject(error)
            })?;

        Ok(())
    }

    #[tracing::instrument(skip(self))]
    async fn create_presigned(
        &self,
        key: &str,
        size: i64,
    ) -> Result<(PresignedRequest, DateTime<Utc>), StorageLayerError> {
        let expiry_time_minutes = 30;
        let expires_at = Utc::now()
            .checked_add_signed(TimeDelta::minutes(expiry_time_minutes))
            .ok_or(S3StorageError::UnixTimeCalculation)?;

        let client = match self.external_client.as_ref() {
            Some(external_client) => external_client,
            None => &self.client,
        };

        let result = client
            .put_object()
            .bucket(&self.bucket_name)
            .key(key)
            .content_length(size)
            .presigned(
                PresigningConfig::builder()
                    .expires_in(Duration::from_secs(60 * expiry_time_minutes as u64))
                    .build()
                    .map_err(|error| {
                        tracing::error!(?error, "Failed to create presigned store config");
                        S3StorageError::PresignedConfig
                    })?,
            )
            .await
            .map_err(|error| {
                tracing::error!(?error, "failed to create presigned store file object");
                S3StorageError::PutObjectPresigned(error)
            })?;

        Ok((map_presigned_request(result), expires_at))
    }

    #[tracing::instrument(skip(self))]
    async fn create_presigned_download(
        &self,
        key: &str,
        expires_in: Duration,
    ) -> Result<(PresignedRequest, DateTime<Utc>), StorageLayerError> {
        let expires_at = Utc::now()
            .checked_add_signed(TimeDelta::seconds(expires_in.as_secs() as i64))
            .ok_or(S3StorageError::UnixTimeCalculation)?;

        let client = match self.external_client.as_ref() {
            Some(external_client) => external_client,
            None => &self.client,
        };

        let result = client
            .get_object()
            .bucket(&self.bucket_name)
            .key(key)
            .presigned(PresigningConfig::expires_in(expires_in).map_err(|error| {
                tracing::error!(?error, "failed to create presigned download config");
                S3StorageError::PresignedConfig
            })?)
            .await
            .map_err(|error| {
                tracing::error!(?error, "failed to create presigned download");
                S3StorageError::GetObjectPresigned(error)
            })?;

        Ok((map_presigned_request(result), expires_at))
    }

    #[tracing::instrument(skip(self))]
    async fn add_bucket_notifications(&self, sqs_arn: &str) -> Result<(), StorageLayerError> {
        // Connect the S3 bucket for file upload notifications
        self.client
            .put_bucket_notification_configuration()
            .bucket(&self.bucket_name)
            .notification_configuration(
                NotificationConfiguration::builder()
                    .set_queue_configurations(Some(vec![
                        QueueConfiguration::builder()
                            .queue_arn(sqs_arn)
                            .events(aws_sdk_s3::types::Event::S3ObjectCreated)
                            .build()
                            .map_err(|error| {
                                tracing::error!(
                                    ?error,
                                    "failed to create bucket notification queue config"
                                );
                                S3StorageError::QueueConfig
                            })?,
                    ]))
                    .build(),
            )
            .send()
            .await
            .map_err(|error| {
                tracing::error!(?error, "failed to add bucket notification queue");
                S3StorageError::PutBucketNotification(error)
            })?;

        Ok(())
    }

    #[tracing::instrument(skip(self))]
    async fn set_bucket_cors_origins(&self, origins: Vec<String>) -> Result<(), StorageLayerError> {
        if let Err(error) = self
            .client
            .put_bucket_cors()
            .bucket(&self.bucket_name)
            .cors_configuration(
                CorsConfiguration::builder()
                    .cors_rules(
                        CorsRule::builder()
                            .allowed_headers("*")
                            .allowed_methods("PUT")
                            .set_allowed_origins(Some(origins))
                            .set_expose_headers(Some(Vec::new()))
                            .build()
                            .map_err(|error| {
                                tracing::error!(?error, "failed to create cors rule");
                                S3StorageError::CreateCorsConfig
                            })?,
                    )
                    .build()
                    .map_err(|error| {
                        tracing::error!(?error, "failed to create cors config");
                        S3StorageError::CreateCorsConfig
                    })?,
            )
            .send()
            .await
        {
            // Handle "NotImplemented" errors (some s3 compatible servers don't have CORS support)
            if error
                .raw_response()
                // (501 Not Implemented)
                .is_some_and(|response| response.status().as_u16() == 501)
            {
                tracing::warn!("storage s3 backend does not support PutBucketCors.. skipping..");
                return Ok(());
            }

            tracing::error!(?error, "failed to add bucket cors");
            return Err(S3StorageError::PutBucketCors(error).into());
        };

        Ok(())
    }

    #[tracing::instrument(skip(self))]
    async fn delete_file(&self, key: &str) -> Result<(), StorageLayerError> {
        if let Err(error) = self
            .client
            .delete_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
        {
            // Handle keys that don't exist in the bucket
            // (This is not a failure and indicates the file is already deleted)
            if error
                .as_service_error()
                .and_then(|err| err.source())
                .and_then(|source| source.downcast_ref::<aws_sdk_s3::Error>())
                .is_some_and(|err| matches!(err, aws_sdk_s3::Error::NoSuchKey(_)))
            {
                return Ok(());
            }

            tracing::error!(?error, "failed to delete file object");
            return Err(S3StorageError::DeleteObject(error).into());
        }

        Ok(())
    }

    #[tracing::instrument(skip(self))]
    async fn get_file(&self, key: &str) -> Result<FileStream, StorageLayerError> {
        let object = self
            .client
            .get_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
            .map_err(|error| {
                tracing::error!(?error, "failed to get file storage object");
                S3StorageError::GetObject(error)
            })?;

        let stream = FileStream {
            stream: Box::pin(AwsFileStream::from(object.body)),
        };

        Ok(stream)
    }

    #[tracing::instrument(skip(self))]
    async fn get_pending_migrations(
        &self,
        applied_names: Vec<String>,
    ) -> Result<Vec<String>, StorageLayerError> {
        Ok(MIGRATION_NAMES
            .iter()
            .map(|name| name.to_string())
            .filter(|name| !applied_names.contains(name))
            .collect())
    }

    #[tracing::instrument(skip(self))]
    async fn apply_migration(&self, name: &str) -> Result<(), StorageLayerError> {
        #[allow(clippy::single_match)]
        match name {
            "m1_storage_lifecycle_rules" => self.m1_storage_lifecycle_rules().await,
            _ => Ok(()),
        }
    }

    fn clone_backend(&self) -> Box<dyn StorageBackend> {
        Box::new(self.clone())
    }
}
