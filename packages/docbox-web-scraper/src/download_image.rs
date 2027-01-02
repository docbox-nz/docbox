//! # Download Image
//!
//! Logic around downloading and resolving remote images

use std::{fmt::Debug, pin::Pin, task::Poll};

use crate::{
    data_uri::{DataUriError, parse_data_uri},
    request::{RequestError, get_request},
    url_validation::UrlValidation,
};
use bytes::Bytes;
use futures::{Stream, TryStreamExt};
use mime::Mime;
use reqwest::{Url, header::CONTENT_TYPE};
use thiserror::Error;
use tracing::debug;

/// Safe maximum allowed size of an image
const MAX_IMAGE_SIZE_BYTES: usize = 15 * 1024 * 1024;

/// Error's that can occur when downloading an image
#[derive(Debug, Error)]
pub enum DownloadImageError {
    /// Error performing the request
    #[error(transparent)]
    Request(#[from] RequestError),

    /// Error when downloading the response
    #[error(transparent)]
    ResponseDownload(reqwest::Error),

    /// Image response exceeded the maximum allowed size
    #[error("image exceeds the maximum size of 15 MiB")]
    SizeLimitExceeded,

    /// Mime type was missing or invalid
    #[error("content-type was missing or not an image mime type")]
    InvalidMimeType,

    /// Error related to a data uri
    #[error(transparent)]
    DataUri(DataUriError),
}

/// URI that has been resolved
pub enum ResolvedUri<'a> {
    /// Uri is a data URI
    Data(&'a str),

    /// Full absolute URL
    Absolute(Url),
}

/// Resolves a URL handling data URI's and ensuring the URLs are
/// absolute
pub fn resolve_full_url<'a>(
    base_url: &Url,
    href: &'a str,
) -> Result<ResolvedUri<'a>, url::ParseError> {
    if href.starts_with("data:") {
        return Ok(ResolvedUri::Data(href));
    }

    // Replace & encoding for query params
    let href = href.replace("&amp;", "&");

    // Resolve the full URL
    let url = if href.starts_with("http") {
        // If href is an absolute URL, use it directly
        Url::parse(&href)
    } else {
        // If href is a relative URL, resolve it against the base URL
        base_url.join(&href)
    }?;

    Ok(ResolvedUri::Absolute(url))
}

/// Image response stream types
pub enum ImageStream {
    /// Image is fully loaded in memory and being streamed directly
    Memory(Option<Bytes>),
    /// Image is being streamed from a response
    Response(LimitedImageStreamed),
}

/// Image response stream with a size limit
pub struct LimitedImageStreamed {
    inner: Pin<Box<dyn Stream<Item = Result<Bytes, DownloadImageError>> + Send>>,
    bytes_read: usize,
    terminated: bool,
}

impl LimitedImageStreamed {
    fn new(inner: Pin<Box<dyn Stream<Item = Result<Bytes, DownloadImageError>> + Send>>) -> Self {
        Self {
            inner,
            bytes_read: 0,
            terminated: false,
        }
    }
}

impl Stream for LimitedImageStreamed {
    type Item = Result<Bytes, DownloadImageError>;

    fn poll_next(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        if this.terminated {
            return Poll::Ready(None);
        }

        match this.inner.as_mut().poll_next(cx) {
            Poll::Ready(Some(Ok(bytes))) => {
                if bytes.len() > MAX_IMAGE_SIZE_BYTES - this.bytes_read {
                    this.terminated = true;
                    Poll::Ready(Some(Err(DownloadImageError::SizeLimitExceeded)))
                } else {
                    this.bytes_read += bytes.len();
                    Poll::Ready(Some(Ok(bytes)))
                }
            }
            Poll::Ready(Some(Err(error))) => {
                this.terminated = true;
                Poll::Ready(Some(Err(error)))
            }
            Poll::Ready(None) => {
                this.terminated = true;
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Debug for ImageStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageStream").finish()
    }
}

impl Stream for ImageStream {
    type Item = Result<Bytes, DownloadImageError>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        match self.get_mut() {
            ImageStream::Memory(bytes) => {
                let value = bytes.take();
                Poll::Ready(value.map(Ok))
            }
            ImageStream::Response(stream) => Pin::new(stream).poll_next(cx),
        }
    }
}

/// Downloads an image file from a href relative to the `base_url`
pub async fn download_image_href<D: UrlValidation>(
    validation: &D,
    client: &reqwest::Client,
    url: ResolvedUri<'_>,
) -> Result<(ImageStream, Mime), DownloadImageError> {
    match url {
        // Handle data URIs
        ResolvedUri::Data(data_uri) => parse_data_uri(data_uri, MAX_IMAGE_SIZE_BYTES)
            .map_err(DownloadImageError::DataUri)
            .and_then(|(bytes, mime)| {
                // Ensure a valid mime type is present
                if mime.type_() != mime::IMAGE {
                    return Err(DownloadImageError::InvalidMimeType);
                }

                Ok((ImageStream::Memory(Some(bytes)), mime))
            }),

        ResolvedUri::Absolute(url) => {
            debug!(%url, "requesting remote image");
            download_image(validation, client, url).await
        }
    }
}

/// Downloads an image from a `url` ensures the returned content-type
/// is an image before attempting to stream the download bytes. Will
/// error if the content-type is missing or not an image/* type
async fn download_image<D: UrlValidation>(
    validation: &D,
    client: &reqwest::Client,
    url: Url,
) -> Result<(ImageStream, Mime), DownloadImageError> {
    // Request page at URL
    let (response, _redirects) = get_request(validation, client, url).await?;

    let headers = response.headers();
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<Mime>().ok())
        .ok_or(DownloadImageError::InvalidMimeType)?;

    if content_type.type_() != mime::IMAGE {
        return Err(DownloadImageError::InvalidMimeType);
    }

    let stream = response
        .bytes_stream()
        .map_err(DownloadImageError::ResponseDownload);
    let stream = ImageStream::Response(LimitedImageStreamed::new(Box::pin(stream)));

    Ok((stream, content_type))
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use futures::{StreamExt, stream};

    use super::{DownloadImageError, LimitedImageStreamed, MAX_IMAGE_SIZE_BYTES};

    #[test]
    fn response_stream_errors_after_exceeding_limit_and_then_terminates() {
        futures::executor::block_on(async {
            let inner = stream::iter([
                Ok(Bytes::from(vec![0; MAX_IMAGE_SIZE_BYTES])),
                Ok(Bytes::from_static(b"x")),
            ]);
            let mut stream = LimitedImageStreamed::new(Box::pin(inner));

            assert_eq!(
                stream.next().await.unwrap().unwrap().len(),
                MAX_IMAGE_SIZE_BYTES
            );
            assert!(matches!(
                stream.next().await,
                Some(Err(DownloadImageError::SizeLimitExceeded))
            ));
            assert!(stream.next().await.is_none());
        });
    }

    #[test]
    fn response_stream_counts_bytes_across_repeated_chunks() {
        futures::executor::block_on(async {
            let inner = stream::iter((0..=4).map(|_| {
                Ok::<Bytes, DownloadImageError>(Bytes::from(vec![0; MAX_IMAGE_SIZE_BYTES / 2]))
            }));
            let mut stream = LimitedImageStreamed::new(Box::pin(inner));

            assert_eq!(
                stream.next().await.unwrap().unwrap().len(),
                MAX_IMAGE_SIZE_BYTES / 2
            );
            assert_eq!(
                stream.next().await.unwrap().unwrap().len(),
                MAX_IMAGE_SIZE_BYTES / 2
            );
            assert!(matches!(
                stream.next().await,
                Some(Err(DownloadImageError::SizeLimitExceeded))
            ));
            assert!(stream.next().await.is_none());
        });
    }
}
