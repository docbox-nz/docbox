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

type S3Client = aws_sdk_s3::Client;

mod aws_file_stream;
mod config;
mod factory;
mod layer;
mod migrations;

pub use crate::{
    config::{CustomS3Endpoint, S3Endpoint, S3StorageLayerFactoryConfig},
    factory::S3StorageLayerFactory,
    layer::S3StorageLayer,
};

/// Internal helper trait for this crate to handle the fallible cases of errors
/// to transform Result<Success, Error> into Result<Result<Success, Okay Error>, Bad Error>
trait ResultExt<T, E> {
    fn accept_err_if(self, is_safe: impl FnOnce(&E) -> bool) -> Result<Result<T, E>, E>;
}

impl<T, E> ResultExt<T, E> for Result<T, E> {
    fn accept_err_if(self, is_safe: impl FnOnce(&E) -> bool) -> Result<Result<T, E>, E> {
        match self {
            Ok(value) => Ok(Ok(value)),
            Err(error) if is_safe(&error) => Ok(Err(error)),
            Err(error) => Err(error),
        }
    }
}
