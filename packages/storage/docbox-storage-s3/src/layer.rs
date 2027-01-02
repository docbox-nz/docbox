use crate::{
    ResultExt, S3Client,
    aws_file_stream::AwsFileStream,
    migrations::{apply_migration, get_pending_migrations},
};
use async_trait::async_trait;
use aws_sdk_s3::{
    error::SdkError,
    operation::{
        delete_bucket::DeleteBucketError, delete_object::DeleteObjectError,
        head_bucket::HeadBucketError, put_bucket_cors::PutBucketCorsError,
    },
    presigning::PresigningConfig,
    types::{
        BucketLocationConstraint, CorsConfiguration, CorsRule, CreateBucketConfiguration,
        NotificationConfiguration, QueueConfiguration,
    },
};
use bytes::Bytes;
use chrono::{DateTime, TimeDelta, Utc};
use docbox_storage::{
    CreateBucketOutcome, FileStream, PresignedRequest, Storage, UpdateStorageConfiguration,
    UploadFileOptions, UploadFileTag,
};
use eyre::{Context, ContextCompat};
use itertools::Itertools;
use std::{error::Error, time::Duration};

/// Storage layer backend by a S3 compatible service
#[derive(Clone)]
pub struct S3StorageLayer {
    /// Name of the bucket to use
    pub(crate) bucket_name: String,

    /// Client to access S3
    pub(crate) client: S3Client,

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

    /// Get the external client if one is available otherwise get the
    /// regular client
    fn external_client(&self) -> &S3Client {
        self.external_client.as_ref().unwrap_or(&self.client)
    }

    /// Get the region from the client configuration
    fn bucket_region(&self) -> eyre::Result<String> {
        self.client
            .config()
            .region()
            .wrap_err("invalid server configuration (missing region)")
            .map(|value| value.to_string())
    }

    #[tracing::instrument(skip(self))]
    async fn add_bucket_notifications(&self, sqs_arn: String) -> eyre::Result<()> {
        let notify_config = sqs_notification_configuration(sqs_arn)?;

        // Connect the S3 bucket for file upload notifications
        self.client
            .put_bucket_notification_configuration()
            .bucket(&self.bucket_name)
            .notification_configuration(notify_config)
            .send()
            .await
            //
            .inspect_err(|error| tracing::error!(?error, "failed to add bucket notification queue"))
            .map_err(eyre::Report::new)?;

        Ok(())
    }

    #[tracing::instrument(skip(self))]
    async fn set_bucket_cors_origins(&self, origins: Vec<String>) -> eyre::Result<()> {
        let cors_config = cors_configuration(origins)?;

        fn is_not_implemented(error: &SdkError<PutBucketCorsError>) -> bool {
            error
                .raw_response()
                // (501 Not Implemented)
                .is_some_and(|response| response.status().as_u16() == 501)
        }

        let result = self
            .client
            .put_bucket_cors()
            .bucket(&self.bucket_name)
            .cors_configuration(cors_config)
            .send()
            .await
            // Handle "NotImplemented" errors (some s3 compatible servers don't have CORS support)
            .accept_err_if(is_not_implemented)
            //
            .inspect_err(|error| tracing::error!(?error, "failed to add bucket cors"))
            .map_err(eyre::Report::new)?;

        if result.is_err() {
            tracing::warn!("storage s3 backend does not support PutBucketCors.. skipping..");
            return Ok(());
        }

        Ok(())
    }
}

/// Maps a AWS presigned request to the docbox-storage presigned request object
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

const PRESIGNED_DEFAULT_EXPIRY_TIME_MINUTES: i64 = 30;
const DEFAULT_BUCKET_REGION: &str = "us-east-1";

fn is_default_region(bucket_region: &str) -> bool {
    bucket_region == DEFAULT_BUCKET_REGION
}

fn create_expires_at(expires_in: Duration) -> eyre::Result<DateTime<Utc>> {
    let time_delta =
        TimeDelta::from_std(expires_in).wrap_err("failed to calculate expiry timestamp")?;
    let expires_at = Utc::now()
        .checked_add_signed(time_delta)
        .wrap_err("failed to calculate expiry timestamp")?;
    Ok(expires_at)
}

fn map_upload_file_tag(tag: UploadFileTag) -> &'static str {
    match tag {
        UploadFileTag::ExpireDays1 => "expire=1d",
        UploadFileTag::ExpireDays30 => "expire=30d",
    }
}

fn cors_origins_rule(origins: Vec<String>) -> eyre::Result<CorsRule> {
    CorsRule::builder()
        .allowed_headers("*")
        .allowed_methods("PUT")
        .set_allowed_origins(Some(origins))
        .set_expose_headers(Some(Vec::new()))
        .build()
        .inspect_err(|error| tracing::error!(?error, "failed to create cors rule"))
        .map_err(eyre::Report::new)
}

fn cors_configuration(origins: Vec<String>) -> eyre::Result<CorsConfiguration> {
    let origins_rule = cors_origins_rule(origins)?;
    CorsConfiguration::builder()
        .cors_rules(origins_rule)
        .build()
        .inspect_err(|error| tracing::error!(?error, "failed to create cors config"))
        .map_err(eyre::Report::new)
}

fn sqs_notification_configuration(sqs_arn: String) -> eyre::Result<NotificationConfiguration> {
    let queue_config = QueueConfiguration::builder()
        .queue_arn(sqs_arn)
        .events(aws_sdk_s3::types::Event::S3ObjectCreated)
        .build()
        .inspect_err(|error| {
            tracing::error!(?error, "failed to create bucket notification queue config")
        })
        .map_err(eyre::Report::new)?;

    Ok(NotificationConfiguration::builder()
        .queue_configurations(queue_config)
        .build())
}

#[async_trait]
impl Storage for S3StorageLayer {
    fn name(&self) -> String {
        self.bucket_name.clone()
    }

    #[tracing::instrument(skip(self))]
    async fn create(&self) -> eyre::Result<CreateBucketOutcome> {
        let bucket_region = self.bucket_region()?;
        let mut builder = self.client.create_bucket().bucket(&self.bucket_name);

        // For some silly reason AWS will chuck you back a InvalidLocationConstraint error if you try
        // using the default region (us-east-1) as the bucket constraint location when creating a bucket
        //
        // The only way around this is to just simply exclude that region when creating buckets :facepalm:
        if !is_default_region(&bucket_region) {
            let constraint = BucketLocationConstraint::from(bucket_region.as_str());
            let cfg = CreateBucketConfiguration::builder()
                .location_constraint(constraint)
                .build();
            builder = builder.create_bucket_configuration(cfg)
        }

        let result = builder
            .send()
            .await
            .accept_err_if(|error| {
                error
                    .as_service_error()
                    .is_some_and(|value| value.is_bucket_already_owned_by_you())
            })
            .inspect_err(|error| tracing::error!(?error, "failed to create bucket"))
            .map_err(eyre::Report::new)?;

        // Bucket has already been created (Safe error)
        if result.is_err() {
            tracing::debug!("bucket already exists");
            return Ok(CreateBucketOutcome::Existing);
        }

        Ok(CreateBucketOutcome::New)
    }

    #[tracing::instrument(skip(self))]
    async fn exists(&self) -> eyre::Result<bool> {
        fn is_no_such_bucket(error: &SdkError<HeadBucketError>) -> bool {
            error
                .as_service_error()
                .is_some_and(|error| error.is_not_found())
        }

        let result = self
            .client
            .head_bucket()
            .bucket(&self.bucket_name)
            .send()
            .await
            // Handle not found error (In this case its an indicator and not an error)
            .accept_err_if(is_no_such_bucket)
            .map_err(eyre::Report::new)?;

        Ok(result.is_ok())
    }

    #[tracing::instrument(skip(self))]
    async fn delete(&self) -> eyre::Result<()> {
        fn is_no_such_bucket(error: &SdkError<DeleteBucketError>) -> bool {
            error
                .as_service_error()
                .and_then(|err| err.meta().code())
                .is_some_and(|code| code == "NoSuchBucket")
        }

        let result = self
            .client
            .delete_bucket()
            .bucket(&self.bucket_name)
            .send()
            .await
            // Handle the bucket not existing
            // (This is not a failure and indicates the bucket is already deleted)
            .accept_err_if(is_no_such_bucket)
            .inspect_err(|error| tracing::error!(?error, "failed to delete bucket"))
            .map_err(eyre::Report::new)?;

        // Bucket doesn't exist
        if result.is_err() {
            tracing::debug!("bucket did not exist");
            return Ok(());
        }

        Ok(())
    }

    #[tracing::instrument(skip(self, body), fields(body_length = body.len()))]
    async fn upload_file(
        &self,
        key: &str,
        body: Bytes,
        options: UploadFileOptions,
    ) -> eyre::Result<()> {
        let tagging = options
            .tags
            .map(|tags| tags.into_iter().map(map_upload_file_tag).join("&"));

        self.client
            .put_object()
            .bucket(&self.bucket_name)
            .content_type(options.content_type)
            .key(key)
            .set_tagging(tagging)
            .body(body.into())
            .send()
            .await
            //
            .inspect_err(|error| tracing::error!(?error, "failed to store file object"))
            .map_err(eyre::Report::new)?;

        Ok(())
    }

    #[tracing::instrument(skip(self))]
    async fn create_presigned(
        &self,
        key: &str,
        size: i64,
    ) -> eyre::Result<(PresignedRequest, DateTime<Utc>)> {
        let expiry_time_minutes = PRESIGNED_DEFAULT_EXPIRY_TIME_MINUTES;

        let expires_in_seconds = 60u64
            .checked_mul(expiry_time_minutes as u64)
            .wrap_err("failed to calculate expiry timestamp")?;
        let expires_in = Duration::from_secs(expires_in_seconds);
        let expires_at = create_expires_at(expires_in)?;

        let config = PresigningConfig::builder()
            .expires_in(expires_in)
            .build()
            //
            .inspect_err(|error| tracing::error!(?error, "Failed to create presigned store config"))
            .map_err(eyre::Report::new)?;

        let result = self
            .external_client()
            .put_object()
            .bucket(&self.bucket_name)
            .key(key)
            .content_length(size)
            .presigned(config)
            .await
            //
            .inspect_err(|error| {
                tracing::error!(?error, "failed to create presigned store file object")
            })
            .map_err(eyre::Report::new)?;

        Ok((map_presigned_request(result), expires_at))
    }

    #[tracing::instrument(skip(self))]
    async fn create_presigned_download(
        &self,
        key: &str,
        expires_in: Duration,
    ) -> eyre::Result<(PresignedRequest, DateTime<Utc>)> {
        let expires_at = create_expires_at(expires_in)?;
        let config = PresigningConfig::expires_in(expires_in)
            .inspect_err(|error| {
                tracing::error!(?error, "failed to create presigned download config")
            })
            .map_err(eyre::Report::new)?;

        let result = self
            .external_client()
            .get_object()
            .bucket(&self.bucket_name)
            .key(key)
            .presigned(config)
            .await
            //
            .inspect_err(|error| tracing::error!(?error, "failed to create presigned download"))
            .map_err(eyre::Report::new)?;

        Ok((map_presigned_request(result), expires_at))
    }

    #[tracing::instrument(skip(self))]
    async fn delete_file(&self, key: &str) -> eyre::Result<()> {
        fn is_no_such_key(error: &SdkError<DeleteObjectError>) -> bool {
            error
                .as_service_error()
                .and_then(|err| err.source())
                .and_then(|source| source.downcast_ref::<aws_sdk_s3::Error>())
                .is_some_and(|err| matches!(err, aws_sdk_s3::Error::NoSuchKey(_)))
        }

        let _result = self
            .client
            .delete_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
            // Handle keys that don't exist in the bucket
            // (This is not a failure and indicates the file is already deleted)
            .accept_err_if(is_no_such_key)
            //
            .inspect_err(|error| tracing::error!(?error, "failed to delete file object"))
            .map_err(eyre::Report::new)?;

        Ok(())
    }

    #[tracing::instrument(skip(self))]
    async fn get_file(&self, key: &str) -> eyre::Result<FileStream> {
        let object = self
            .client
            .get_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
            .inspect_err(|error| tracing::error!(?error, "failed to get file storage object"))
            .map_err(eyre::Report::new)?;

        let stream = FileStream::new(AwsFileStream::from(object.body));
        Ok(stream)
    }

    #[tracing::instrument(skip(self))]
    async fn get_pending_migrations(
        &self,
        applied_names: Vec<String>,
    ) -> eyre::Result<Vec<String>> {
        Ok(get_pending_migrations(&applied_names))
    }

    #[tracing::instrument(skip(self))]
    async fn apply_migration(&self, name: &str) -> eyre::Result<()> {
        apply_migration(self, name).await?;
        Ok(())
    }

    #[tracing::instrument(skip(self))]
    async fn update_configuration(&self, update: UpdateStorageConfiguration) -> eyre::Result<()> {
        if let Some(sns_arn) = update.sns_arn {
            self.add_bucket_notifications(sns_arn).await?;
        }

        if let Some(origins) = update.origins {
            self.set_bucket_cors_origins(origins).await?;
        }

        Ok(())
    }

    fn boxed_clone(&self) -> Box<dyn Storage> {
        Box::new(self.clone())
    }
}
