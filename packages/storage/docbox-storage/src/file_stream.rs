//! # File Stream
//!
//! Stream of bytes type for file responses

use crate::StorageLayerError;
use bytes::{Buf, Bytes};
use bytes_utils::SegmentedBuf;
use futures::{Stream, StreamExt};
use std::{fmt::Debug, pin::Pin};

/// Stream of bytes from a file
pub struct FileStream {
    /// Underlying stream
    pub stream: Pin<Box<dyn Stream<Item = std::io::Result<Bytes>> + Send + 'static>>,
}

impl FileStream {
    /// Create a new dynamic file stream from the underlying stream
    pub fn new<S: Stream<Item = std::io::Result<Bytes>> + Send + 'static>(stream: S) -> Self {
        Self {
            stream: Box::pin(stream),
        }
    }
}

impl Debug for FileStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileStream").finish()
    }
}

impl Stream for FileStream {
    type Item = std::io::Result<Bytes>;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        self.stream.as_mut().poll_next(cx)
    }
}

impl FileStream {
    /// Collect the stream to completion as a single [Bytes] buffer
    pub async fn collect_bytes(mut self) -> Result<Bytes, StorageLayerError> {
        let mut output = SegmentedBuf::new();

        while let Some(result) = self.next().await {
            let chunk = result.map_err(|error| {
                tracing::error!(?error, "failed to collect file stream bytes");
                StorageLayerError::CollectBytes
            })?;

            output.push(chunk);
        }

        Ok(output.copy_to_bytes(output.remaining()))
    }
}
