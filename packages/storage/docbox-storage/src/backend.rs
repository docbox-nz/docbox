//! # Backend
//!
//! Storage backend trait that is implemented by all storage backends for all required
//! storage core behavior

use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use chrono::{DateTime, Utc};

use crate::{CreateBucketOutcome, FileStream, PresignedRequest, UploadFileOptions};

/// Core functionality that each storage backend must implement
#[async_trait]
pub trait StorageBackend: Send + Sync + 'static {
    /// Get the name of the bucket
    fn bucket_name(&self) -> String;

    /// Creates the tenant storage bucket
    ///
    /// In the event that the bucket already exists, this is treated as a
    /// [`Ok`] result rather than an error
    async fn create_bucket(&self) -> eyre::Result<CreateBucketOutcome>;

    /// Checks if the bucket exists
    async fn bucket_exists(&self) -> eyre::Result<bool>;

    /// Deletes the tenant storage bucket
    ///
    /// In the event that the bucket did not exist before calling this
    /// function this is treated as an [`Ok`] result
    async fn delete_bucket(&self) -> eyre::Result<()>;

    /// Create a presigned file upload URL
    async fn create_presigned(
        &self,
        key: &str,
        size: i64,
    ) -> eyre::Result<(PresignedRequest, DateTime<Utc>)>;

    /// Create a presigned file download URL
    ///
    /// Presigned download creation will succeed even if the requested key
    /// is not present
    async fn create_presigned_download(
        &self,
        key: &str,
        expires_in: Duration,
    ) -> eyre::Result<(PresignedRequest, DateTime<Utc>)>;

    /// Uploads a file
    async fn upload_file(
        &self,
        key: &str,
        body: Bytes,
        options: UploadFileOptions,
    ) -> eyre::Result<()>;

    /// Add the SNS notification to a bucket
    async fn add_bucket_notifications(&self, sns_arn: &str) -> eyre::Result<()>;

    /// Sets the allowed CORS origins for accessing the storage from the frontend
    async fn set_bucket_cors_origins(&self, origins: Vec<String>) -> eyre::Result<()>;

    /// Deletes the file with the provided `key`
    ///
    /// In the event that the file did not exist before calling this
    /// function this is treated as an [`Ok`] result
    async fn delete_file(&self, key: &str) -> eyre::Result<()>;

    /// Gets a byte stream for a file
    async fn get_file(&self, key: &str) -> eyre::Result<FileStream>;

    /// Get pending migrations for the storage layer based on the list of already applied
    /// migration names
    async fn get_pending_migrations(&self, applied_names: Vec<String>)
    -> eyre::Result<Vec<String>>;

    /// Apply a migration by name
    async fn apply_migration(&self, name: &str) -> eyre::Result<()>;

    /// Create a clone of the backend
    fn clone_backend(&self) -> Box<dyn StorageBackend>;
}
