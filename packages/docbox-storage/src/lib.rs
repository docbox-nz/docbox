#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! # Storage
//!
//! Docbox storage backend abstraction, handles abstracting the task of working with file
//! storage to allow for multiple backends and easier testing.

use std::{collections::HashMap, fmt::Debug};

pub use backend::StorageBackend;
pub use backend_factory::{StorageBackendFactory, StorageLayerOptions};
pub use error::{StorageBackendError, StorageLayerError};
pub use file_stream::FileStream;

pub mod backend;
pub mod backend_factory;

pub mod file_stream;

pub mod error;

/// Outcome from creating a bucket
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateBucketOutcome {
    /// Fresh bucket was created
    New,
    /// Bucket with the same name already exists
    Existing,
}

/// Options for properties of an uploaded file
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct UploadFileOptions {
    /// Content type of the uploaded file
    pub content_type: String,
    /// Tags to append to the file
    pub tags: Option<Vec<UploadFileTag>>,
}

/// Additional behavioral tags to use when uploading the file
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadFileTag {
    /// Tag that the file should expire after 1 day
    ExpireDays1,
    /// Tag that the file should expire after 30 days
    ExpireDays30,
}

/// Represents a presigned request (Whether that be a download or an upload)
#[derive(Debug, Clone)]
pub struct PresignedRequest {
    /// The HTTP request method
    pub method: String,
    /// The HTTP request URI
    pub uri: String,
    /// The HTTP request headers
    pub headers: HashMap<String, String>,
}
