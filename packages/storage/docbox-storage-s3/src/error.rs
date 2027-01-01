use aws_sdk_s3::{
    error::SdkError,
    operation::{
        delete_bucket::DeleteBucketError, delete_object::DeleteObjectError,
        head_bucket::HeadBucketError, put_bucket_cors::PutBucketCorsError,
    },
};
use docbox_storage::{StorageBackendError, StorageLayerError};
use std::{error::Error, fmt::Display};
use thiserror::Error;

/// Errors that could occur when loading the S3 storage layer configuration
#[derive(Debug, Error)]
pub enum S3StorageLayerFactoryConfigError {
    /// Using a custom endpoint but didn't specify the access key ID
    #[error("cannot use DOCBOX_S3_ENDPOINT without specifying DOCBOX_S3_ACCESS_KEY_ID")]
    MissingAccessKeyId,

    /// Using a custom endpoint but didn't specify the access key secret
    #[error("cannot use DOCBOX_S3_ENDPOINT without specifying DOCBOX_S3_ACCESS_KEY_SECRET")]
    MissingAccessKeySecret,
}

impl StorageBackendError for S3StorageLayerFactoryConfigError {}

pub trait S3Error: Error + Send + Sync + 'static {
    /// Get a error message describing the error that is generic enough to be
    /// safely reported over the APIs
    fn safe_message(&self) -> &str;
}

pub fn dyn_error(error: impl S3Error) -> StorageLayerError {
    StorageLayerError::Layer(Box::new(DynS3Error::from(error)))
}

/// Dynamic error type for S3 sdk errors that have been specially erased to
/// prevent showing unwanted messages
#[derive(Debug)]
pub struct DynS3Error {
    inner: Box<dyn S3Error>,
}

impl DynS3Error {
    /// Get a error message describing the error that is generic enough to be
    /// safely reported over the APIs
    pub fn safe_message(&self) -> &str {
        self.inner.safe_message()
    }
}

impl<E: S3Error> From<E> for DynS3Error {
    fn from(value: E) -> Self {
        Self {
            inner: Box::new(value),
        }
    }
}

impl Display for DynS3Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.inner.safe_message())
    }
}

impl Error for DynS3Error {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.inner.as_ref())
    }

    fn description(&self) -> &str {
        self.inner.safe_message()
    }
}

impl StorageBackendError for DynS3Error {}

#[derive(Debug, Error)]
#[error("invalid server configuration (region)")]
pub struct MissingS3RegionError;

impl S3Error for MissingS3RegionError {
    fn safe_message(&self) -> &str {
        "invalid server configuration (region)"
    }
}

#[derive(Debug, Error)]
#[error("failed to calculate expiry timestamp")]
pub struct UnixTimeCalculationS3Error;

impl S3Error for UnixTimeCalculationS3Error {
    fn safe_message(&self) -> &str {
        "failed to calculate expiry timestamp"
    }
}

pub trait PutBucketCorsErrorExt {
    fn is_not_implemented(&self) -> bool;
}

impl PutBucketCorsErrorExt for SdkError<PutBucketCorsError> {
    fn is_not_implemented(&self) -> bool {
        self.raw_response()
            // (501 Not Implemented)
            .is_some_and(|response| response.status().as_u16() == 501)
    }
}

pub trait DeleteObjectErrorExt {
    fn is_no_such_key(&self) -> bool;
}

impl DeleteObjectErrorExt for SdkError<DeleteObjectError> {
    fn is_no_such_key(&self) -> bool {
        self.as_service_error()
            .and_then(|err| err.source())
            .and_then(|source| source.downcast_ref::<aws_sdk_s3::Error>())
            .is_some_and(|err| matches!(err, aws_sdk_s3::Error::NoSuchKey(_)))
    }
}

pub trait DeleteBucketErrorExt {
    fn is_no_such_bucket(&self) -> bool;
}

impl DeleteBucketErrorExt for SdkError<DeleteBucketError> {
    fn is_no_such_bucket(&self) -> bool {
        self.as_service_error()
            .and_then(|err| err.meta().code())
            .is_some_and(|code| code == "NoSuchBucket")
    }
}
pub trait HeadBucketErrorExt {
    fn is_no_such_bucket(&self) -> bool;
}

impl HeadBucketErrorExt for SdkError<HeadBucketError> {
    fn is_no_such_bucket(&self) -> bool {
        self.as_service_error()
            .is_some_and(|error| error.is_not_found())
    }
}

pub trait ResultExt<T, E> {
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

mod sdk_errors {
    use aws_sdk_s3::{
        error::{BuildError, SdkError},
        operation::{
            create_bucket::CreateBucketError, delete_bucket::DeleteBucketError,
            delete_object::DeleteObjectError,
            get_bucket_lifecycle_configuration::GetBucketLifecycleConfigurationError,
            get_object::GetObjectError, head_bucket::HeadBucketError,
            put_bucket_cors::PutBucketCorsError,
            put_bucket_lifecycle_configuration::PutBucketLifecycleConfigurationError,
            put_bucket_notification_configuration::PutBucketNotificationConfigurationError,
            put_object::PutObjectError,
        },
        presigning::PresigningConfigError,
    };

    use crate::error::S3Error;

    impl S3Error for SdkError<CreateBucketError> {
        fn safe_message(&self) -> &str {
            "failed to create storage bucket"
        }
    }

    impl S3Error for SdkError<DeleteBucketError> {
        fn safe_message(&self) -> &str {
            "failed to delete storage bucket"
        }
    }

    impl S3Error for SdkError<HeadBucketError> {
        fn safe_message(&self) -> &str {
            "failed to get storage bucket"
        }
    }

    impl S3Error for SdkError<PutObjectError> {
        fn safe_message(&self) -> &str {
            "failed to store file"
        }
    }

    impl S3Error for SdkError<GetObjectError> {
        fn safe_message(&self) -> &str {
            "failed to get stored file object"
        }
    }

    impl S3Error for SdkError<PutBucketCorsError> {
        fn safe_message(&self) -> &str {
            "failed to set bucket cors rules"
        }
    }

    impl S3Error for SdkError<DeleteObjectError> {
        fn safe_message(&self) -> &str {
            "failed to delete file object"
        }
    }

    impl S3Error for SdkError<GetBucketLifecycleConfigurationError> {
        fn safe_message(&self) -> &str {
            "failed to get bucket lifecycle configuration"
        }
    }

    impl S3Error for SdkError<PutBucketLifecycleConfigurationError> {
        fn safe_message(&self) -> &str {
            "failed to put bucket lifecycle configuration"
        }
    }

    impl S3Error for SdkError<PutBucketNotificationConfigurationError> {
        fn safe_message(&self) -> &str {
            "failed to put bucket lifecycle configuration"
        }
    }

    impl S3Error for BuildError {
        fn safe_message(&self) -> &str {
            "failed to build config"
        }
    }

    impl S3Error for PresigningConfigError {
        fn safe_message(&self) -> &str {
            "failed to build presigning config"
        }
    }
}
