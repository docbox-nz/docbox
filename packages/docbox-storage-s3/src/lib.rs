#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! # S3 Storage Backend
//!
//! Storage backend backed by a [S3](https://docs.aws.amazon.com/s3/) compatible storage solution (AWS S3, RustFS, MinIO, ...etc)
//!
//! # Environment Variables
//!
//! * `DOCBOX_S3_ENDPOINT` - URL to use when using a custom S3 endpoint
//! * `DOCBOX_S3_EXTERNAL_ENDPOINT` - Alternative "external" user facing endpoint, useful when running the server in docker with a different endpoint
//! * `DOCBOX_S3_ACCESS_KEY_ID` - Access key ID when using a custom S3 endpoint
//! * `DOCBOX_S3_ACCESS_KEY_SECRET` - Access key secret when using a custom S3 endpoint

pub use aws_file_stream::AwsFileStream;
pub use config::{S3Endpoint, S3StorageLayerFactoryConfig};

pub use error::S3StorageError;
pub use factory::S3StorageLayerFactory;
pub use layer::S3StorageLayer;

type S3Client = aws_sdk_s3::Client;

mod aws_file_stream;
mod config;
mod error;
mod factory;
mod layer;
mod migrations;
