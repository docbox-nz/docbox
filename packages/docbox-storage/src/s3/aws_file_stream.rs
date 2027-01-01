use std::{pin::Pin, task::Poll};

use aws_sdk_s3::primitives::ByteStream;
use bytes::Bytes;
use futures::Stream;

/// Futures [`Stream`] implementation of [`Bytes`] for streaming
/// [`ByteStream`] responses back from AWS
pub struct AwsFileStream(ByteStream);

impl AwsFileStream {
    /// Get the underlying stream
    pub fn into_inner(self) -> ByteStream {
        self.0
    }

    /// Turn a pin of self into a Pin of the underlying stream
    fn pin_stream(self: Pin<&mut Self>) -> Pin<&mut ByteStream> {
        let this = self.get_mut();
        Pin::new(&mut this.0)
    }
}

impl From<ByteStream> for AwsFileStream {
    fn from(value: ByteStream) -> Self {
        Self(value)
    }
}

impl Stream for AwsFileStream {
    type Item = std::io::Result<Bytes>;

    fn poll_next(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Option<Self::Item>> {
        self.pin_stream()
            .poll_next(cx)
            .map_err(std::io::Error::other)
    }
}
