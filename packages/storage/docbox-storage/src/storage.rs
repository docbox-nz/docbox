//! # Backend
//!
//! Storage backend trait that is implemented by all storage backends for all required
//! storage core behavior

use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use chrono::{DateTime, Utc};

use crate::{
    CreateBucketOutcome, FileStream, PresignedRequest, UpdateStorageConfiguration,
    UploadFileOptions,
};

/// Core functionality that each storage backend must implement
#[async_trait]
pub trait Storage: Send + Sync + 'static {
    /// Get the name of the storage instance
    fn name(&self) -> String;

    /// Creates the storage instance
    ///
    /// If the instance already exists [`CreateBucketOutcome::Existing`] is returned
    /// rather than an error
    async fn create(&self) -> eyre::Result<CreateBucketOutcome>;

    /// Checks if the storage has been created
    async fn exists(&self) -> eyre::Result<bool>;

    /// Deletes the storage instance
    ///
    /// If the storage instance does not exist this is treated as an [`Ok`]
    /// result rather than an error
    async fn delete(&self) -> eyre::Result<()>;

    /// Create a presigned file upload request
    async fn create_presigned(
        &self,
        key: &str,
        size: i64,
    ) -> eyre::Result<(PresignedRequest, DateTime<Utc>)>;

    /// Create a presigned file download request
    ///
    /// Presigned download creation will succeed even if the requested key
    /// is not present
    async fn create_presigned_download(
        &self,
        key: &str,
        expires_in: Duration,
    ) -> eyre::Result<(PresignedRequest, DateTime<Utc>)>;

    /// Uploads a file to the storage instance
    async fn upload_file(
        &self,
        key: &str,
        body: Bytes,
        options: UploadFileOptions,
    ) -> eyre::Result<()>;

    /// Update configuration for the storage instance
    async fn update_configuration(&self, update: UpdateStorageConfiguration) -> eyre::Result<()>;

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
    fn boxed_clone(&self) -> Box<dyn Storage>;
}
