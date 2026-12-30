#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! # Docbox Web Scraper
//!
//! Web-scraping client for getting website metadata, favicon, ...etc and
//! maintaining an internal cache
//!
//! ## Environment Variables
//!
//! * `DOCBOX_WEB_SCRAPE_HTTP_PROXY` - Proxy server address to use for HTTP requests
//! * `DOCBOX_WEB_SCRAPE_HTTPS_PROXY` - Proxy server address to use for HTTPS requests
//! * `DOCBOX_WEB_SCRAPE_METADATA_CACHE_DURATION` - Time before cached metadata is considered expired
//! * `DOCBOX_WEB_SCRAPE_METADATA_CACHE_CAPACITY` - Maximum amount of metadata to cache at once
//! * `DOCBOX_WEB_SCRAPE_METADATA_CONNECT_TIMEOUT` - Timeout when connecting while scraping
//! * `DOCBOX_WEB_SCRAPE_METADATA_READ_TIMEOUT` - Timeout when reading responses from scraping
//! * `DOCBOX_WEB_SCRAPE_DISABLE_IPV6` - Whether IPv6 support should be disabled for the scraper

use document::{determine_best_favicon, get_website_metadata};
use download_image::{download_image_href, resolve_full_url};
use mime::Mime;
use reqwest::{Proxy, redirect::Policy};
use serde::{Deserialize, Serialize};
use std::{
    str::{FromStr, ParseBoolError},
    time::Duration,
};
use thiserror::Error;
use url_validation::TokioDomainResolver;

mod data_uri;
mod document;
mod download_image;
mod request;
mod url_validation;

pub use document::Favicon;
pub use reqwest::Url;

use crate::{
    document::is_allowed_robots_txt, download_image::ImageStream, url_validation::ReqwestDnsAdapter,
};

/// Configuration for the website metadata service
#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct WebsiteMetaServiceConfig {
    /// HTTP proxy to use when making HTTP metadata requests
    pub http_proxy: Option<String>,
    /// HTTPS proxy to use when making HTTPS metadata requests
    pub https_proxy: Option<String>,
    /// Time to wait when attempting to fetch resource before timing out
    ///
    /// This option is ignored if you manually provide a [`reqwest::Client`]
    ///
    /// Default: 5s
    pub metadata_connect_timeout: Duration,
    /// Time to wait while downloading a resource before timing out (between each read of data)
    ///
    /// This option is ignored if you manually provide a [`reqwest::Client`]
    ///
    /// Default: 10s
    pub metadata_read_timeout: Duration,

    /// Whether to disallow scraping IPv6 addresses (Both user provided and resolved via DNS)
    ///
    /// Default: false
    pub disable_ipv6: bool,
}

/// Errors that could occur when loading the configuration
#[derive(Debug, Error)]
pub enum WebsiteMetaServiceConfigError {
    /// Provided connect timeout was an invalid number
    #[error("DOCBOX_WEB_SCRAPE_METADATA_CONNECT_TIMEOUT must be a number in seconds: {0}")]
    InvalidMetadataConnectTimeout(<u64 as FromStr>::Err),
    /// Provided read timeout was an invalid number
    #[error("DOCBOX_WEB_SCRAPE_METADATA_READ_TIMEOUT must be a number in seconds")]
    InvalidMetadataReadTimeout(<u64 as FromStr>::Err),
    /// Invalid bool provided
    #[error("failed to parse DOCBOX_WEB_SCRAPE_DISABLE_IPV6")]
    InvalidDisableIpv6(ParseBoolError),
}

impl Default for WebsiteMetaServiceConfig {
    fn default() -> Self {
        Self {
            http_proxy: None,
            https_proxy: None,
            metadata_connect_timeout: Duration::from_secs(5),
            metadata_read_timeout: Duration::from_secs(10),
            disable_ipv6: false,
        }
    }
}

impl WebsiteMetaServiceConfig {
    /// Load a website meta service config from its environment variables
    pub fn from_env() -> Result<WebsiteMetaServiceConfig, WebsiteMetaServiceConfigError> {
        let mut config = WebsiteMetaServiceConfig {
            http_proxy: std::env::var("DOCBOX_WEB_SCRAPE_HTTP_PROXY").ok(),
            https_proxy: std::env::var("DOCBOX_WEB_SCRAPE_HTTPS_PROXY").ok(),
            ..Default::default()
        };

        if let Ok(metadata_connect_timeout) =
            std::env::var("DOCBOX_WEB_SCRAPE_METADATA_CONNECT_TIMEOUT")
        {
            let metadata_connect_timeout = metadata_connect_timeout
                .parse::<u64>()
                .map_err(WebsiteMetaServiceConfigError::InvalidMetadataConnectTimeout)?;

            config.metadata_connect_timeout = Duration::from_secs(metadata_connect_timeout);
        }

        if let Ok(metadata_read_timeout) = std::env::var("DOCBOX_WEB_SCRAPE_METADATA_READ_TIMEOUT")
        {
            let metadata_read_timeout = metadata_read_timeout
                .parse::<u64>()
                .map_err(WebsiteMetaServiceConfigError::InvalidMetadataReadTimeout)?;

            config.metadata_read_timeout = Duration::from_secs(metadata_read_timeout);
        }

        let disable_ipv6 = std::env::var("DOCBOX_WEB_SCRAPE_DISABLE_IPV6")
            .ok()
            .map(|value| value.parse::<bool>())
            .transpose()
            .map_err(WebsiteMetaServiceConfigError::InvalidDisableIpv6)?
            .unwrap_or_default();

        config.disable_ipv6 = disable_ipv6;
        Ok(config)
    }
}

/// Service for looking up website metadata and storing a cached value
pub struct WebsiteMetaService {
    client: reqwest::Client,
    validation: TokioDomainResolver,
}

/// Metadata resolved from a scraped website
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedWebsiteMetadata {
    /// Title of the website from the `<title/>` element
    pub title: Option<String>,

    /// OGP title of the website
    pub og_title: Option<String>,

    /// OGP metadata description of the website
    pub og_description: Option<String>,

    /// Best determined image
    #[serde(skip)]
    pub og_image: Option<String>,

    /// Best determined favicon
    #[serde(skip)]
    pub best_favicon: Option<String>,
}

/// Represents an image that has been resolved where the
/// contents are now know and the content type as well
#[derive(Debug)]
pub struct ResolvedImage {
    /// Content type of the image
    pub content_type: Mime,
    /// Stream for the image bytes
    pub stream: ImageStream,
}

impl WebsiteMetaService {
    /// Creates a new instance of the service, this initializes the HTTP
    /// client and creates the cache
    pub fn new() -> reqwest::Result<Self> {
        Self::from_config(Default::default())
    }

    /// Create a web scraper from the provided client
    ///
    /// Using a custom client can cause security measures to not
    /// be fully applied leading to gaps in security its recommended
    /// you use [WebsiteMetaService::from_config] unless you have a
    /// specific use case which is prevented by it
    #[deprecated]
    pub fn from_client(client: reqwest::Client) -> Self {
        Self {
            client,
            validation: TokioDomainResolver {
                disable_ipv6: false,
            },
        }
    }

    /// Create a web scraper from the provided config
    pub fn from_config(config: WebsiteMetaServiceConfig) -> reqwest::Result<Self> {
        let mut builder = reqwest::Client::builder();

        if let Some(http_proxy) = config.http_proxy.clone() {
            builder = builder.proxy(Proxy::http(http_proxy)?);
        }

        if let Some(https_proxy) = config.https_proxy.clone() {
            builder = builder.proxy(Proxy::https(https_proxy)?);
        }

        let resolver = TokioDomainResolver {
            disable_ipv6: config.disable_ipv6,
        };

        let client = builder
            .user_agent("DocboxLinkBot")
            .connect_timeout(config.metadata_connect_timeout)
            .read_timeout(config.metadata_read_timeout)
            // Redirect logic is handled internally by the scraper for security
            .redirect(Policy::none())
            // Enforce our custom tokio lookup_host based resolver to ensure
            // consistency when blocking requests
            .dns_resolver(ReqwestDnsAdapter(resolver))
            .build()?;

        Ok(Self {
            client,
            validation: resolver,
        })
    }

    /// Resolves the metadata for the website at the provided URL
    pub async fn resolve_website(&self, url: &Url) -> Option<ResolvedWebsiteMetadata> {
        // Check that the site allows scraping based on its robots.txt
        let is_allowed_scraping = is_allowed_robots_txt(&self.validation, &self.client, url)
            .await
            .unwrap_or(false);

        if !is_allowed_scraping {
            return None;
        }

        // Get the website metadata
        let res = match get_website_metadata(&self.validation, &self.client, url).await {
            Ok(value) => value,
            Err(error) => {
                tracing::error!(?error, "failed to get website metadata");
                return None;
            }
        };

        let best_favicon = determine_best_favicon(&res.favicons).cloned();

        Some(ResolvedWebsiteMetadata {
            title: res.title,
            og_title: res.og_title,
            og_description: res.og_description,
            og_image: res.og_image,
            best_favicon: best_favicon.map(|value| value.href),
        })
    }

    /// Resolve the favicon image at the provided URL
    pub async fn resolve_website_favicon(&self, url: &Url) -> Option<ResolvedImage> {
        let website = self.resolve_website(url).await?;

        self.resolve_favicon(url, website.best_favicon).await
    }

    /// Resolve the OGP metadata image from the provided URL
    pub async fn resolve_website_image(&self, url: &Url) -> Option<ResolvedImage> {
        let website = self.resolve_website(url).await?;
        let og_image = website.og_image?;

        self.resolve_image(url, &og_image).await
    }

    /// Resolve the favicon using the best favicon. Used by wrapping services to provide
    /// the default favicon fallback URL for favicons and resolve favicon images without
    /// internally calling [`Self::resolve_website`]
    pub async fn resolve_favicon(
        &self,
        url: &Url,
        best_favicon: Option<String>,
    ) -> Option<ResolvedImage> {
        let favicon = match best_favicon {
            Some(best) => best,

            // No favicon from document? Fallback and try to use the default path
            None => {
                let mut url = url.clone();
                url.set_path("/favicon.ico");
                url.to_string()
            }
        };

        self.resolve_image(url, &favicon).await
    }

    /// Resolve an image content type and provide a stream to download the image
    pub async fn resolve_image(&self, url: &Url, image: &str) -> Option<ResolvedImage> {
        let image_url = resolve_full_url(url, image).ok()?;

        let (stream, content_type) = download_image_href(&self.validation, &self.client, image_url)
            .await
            .ok()?;

        Some(ResolvedImage {
            content_type,
            stream,
        })
    }
}
