use aws_sdk_s3::{
    error::SdkError,
    operation::{
        delete_bucket::DeleteBucketError, delete_object::DeleteObjectError,
        head_bucket::HeadBucketError, put_bucket_cors::PutBucketCorsError,
    },
};
use std::error::Error;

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
