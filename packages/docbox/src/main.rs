#![forbid(unsafe_code)]
#![recursion_limit = "256"]

use crate::{
    background::{BackgroundTaskData, perform_background_tasks},
    logging::config::LoggingConfig,
};
use aws_config::SdkConfig;
use axum::{Extension, extract::DefaultBodyLimit};
use axum_server::tls_rustls::RustlsConfig;
use docbox_factories::{
    search::{SearchIndexFactoryConfig, create_search_index_factory_from_config},
    secrets::{SecretsManagerConfig, create_secrets_manager_from_config},
    storage::{StorageLayerFactoryConfig, create_storage_backend_factory_from_config},
};
use docbox_http::{
    core::{
        aws::{SqsClient, aws_config},
        database::{DatabasePoolCache, DatabasePoolCacheConfig},
        events::{EventPublisherFactory, sqs::SqsEventPublisherFactory},
        links::resolve_website::{ResolveWebsiteConfig, ResolveWebsiteService},
        notifications::{
            AppNotificationQueue, NotificationConfig,
            process::{NotificationQueueData, process_notification_queue},
        },
        processing::{
            ProcessingLayer, ProcessingLayerConfig,
            office::{OfficeConverter, OfficeConverterConfig, OfficeProcessingLayer},
        },
        search::SearchIndexFactory,
        storage::StorageFactory,
        tenant::tenant_cache::TenantCache,
        web_scraper::{WebsiteMetaService, WebsiteMetaServiceConfig},
    },
    extensions::{max_file_size::MaxFileSizeBytes, server_version::ServerVersion},
    middleware::api_key::ApiKeyLayer,
    routes::router,
};
use logging::init_logging;
use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::Arc,
};
use tower_http::{limit::RequestBodyLimitLayer, trace::TraceLayer};
use tracing::debug;

mod background;
mod logging;

/// The server version extracted from the Cargo.toml
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Default server address when not specified (HTTP)
const DEFAULT_SERVER_ADDRESS_HTTP: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 8080));

/// Default server address when not specified (HTTPS)
const DEFAULT_SERVER_ADDRESS_HTTPS: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 8443));

fn main() -> eyre::Result<()> {
    _ = dotenvy::dotenv();

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed building the Runtime")
        .block_on(async move {
            // Load AWS configuration
            let aws_config = aws_config().await;

            let logging_config = LoggingConfig::from_env()?;
            let logging_guards = init_logging(&aws_config, logging_config)?;

            if let Err(error) = server(aws_config).await {
                tracing::error!(?error, message = %error, "error running server");
                return Err(error);
            }

            logging_guards.shutdown().await;

            Ok(())
        })
}

async fn server(aws_config: SdkConfig) -> eyre::Result<()> {
    const DEFAULT_MAX_FILE_SIZE_BYTES: i32 = 100 * 1000 * 1024;

    let max_file_size_bytes = match std::env::var("DOCBOX_MAX_FILE_SIZE_BYTES") {
        Ok(value) => {
            let size = value.parse::<i32>()?;
            eyre::ensure!(
                (1..=DEFAULT_MAX_FILE_SIZE_BYTES).contains(&size),
                "DOCBOX_MAX_FILE_SIZE_BYTES must be between 1 and {DEFAULT_MAX_FILE_SIZE_BYTES}"
            );
            size
        }
        // Default max file size in bytes (100MB)
        Err(std::env::VarError::NotPresent) => DEFAULT_MAX_FILE_SIZE_BYTES,
        Err(error) => return Err(error.into()),
    };

    // Create website scraping service
    let website_meta_service_config = WebsiteMetaServiceConfig::from_env()?;
    let website_meta_service = WebsiteMetaService::from_config(website_meta_service_config)?;
    let resolve_website_config = ResolveWebsiteConfig::from_env()?;

    let caching_website_meta_service = Arc::new(ResolveWebsiteService::from_client_with_config(
        website_meta_service,
        resolve_website_config,
    ));

    // Create secrets manager
    let secrets_config = SecretsManagerConfig::from_env()?;
    let secrets = create_secrets_manager_from_config(&aws_config, secrets_config);

    // Load database credentials
    let db_pool_config = DatabasePoolCacheConfig::from_env()?;

    // API key
    let api_key = std::env::var("DOCBOX_API_KEY").ok();

    // Setup database cache / connector
    let db_cache = Arc::new(DatabasePoolCache::from_config(
        aws_config.clone(),
        db_pool_config,
        secrets.boxed_clone(),
    ));

    // Create the SQS client
    // Warning: Will panic if the configuration provided is invalid
    let sqs_client = SqsClient::new(&aws_config);

    // Setup event publisher factories
    let sqs_publisher_factory = SqsEventPublisherFactory::new(sqs_client.clone());
    let event_publisher_factory = EventPublisherFactory::new(sqs_publisher_factory);

    // Setup search index factory
    let search_config = SearchIndexFactoryConfig::from_env()?;
    let search_index_factory: Arc<dyn SearchIndexFactory> =
        Arc::from(create_search_index_factory_from_config(
            &aws_config,
            secrets,
            db_cache.clone(),
            search_config,
        )?);

    // Setup storage factory
    let storage_factory_config = StorageLayerFactoryConfig::from_env()?;
    let storage_factory: Arc<dyn StorageFactory> = Arc::from(
        create_storage_backend_factory_from_config(&aws_config, storage_factory_config),
    );

    // Create the converter
    let converter_config = OfficeConverterConfig::from_env()?;
    let converter =
        OfficeConverter::from_config(&aws_config, storage_factory.as_ref(), converter_config)?;

    // Load the config for the processing layer
    let processing_layer_config = ProcessingLayerConfig::from_env()?;

    // Setup processing layer
    let processing = ProcessingLayer {
        office: OfficeProcessingLayer { converter },
        config: processing_layer_config,
    };

    // Create tenant cache
    let tenant_cache = Arc::new(TenantCache::new());

    // Setup notification queue
    let notification_config = NotificationConfig::from_env();
    let mut notification_queue = AppNotificationQueue::from_config(sqs_client, notification_config);

    // Setup router
    let mut app = router::<true, true, true>();

    if let AppNotificationQueue::Mpsc(queue) = &mut notification_queue {
        let sender = queue.take_sender().ok_or_else(|| {
            std::io::Error::other("missing sender for in memory notification queue")
        })?;

        // Append the webhook handling endpoint and sender extension
        app = app.layer(Extension(sender));
    }

    // Spawn background task to process notification queue messages
    tokio::spawn(process_notification_queue(
        notification_queue,
        NotificationQueueData {
            db_cache: db_cache.clone(),
            search: search_index_factory.clone(),
            storage: storage_factory.clone(),
            events: event_publisher_factory.clone(),
            processing: processing.clone(),
        },
    ));

    // When operating in an environment where multiple servers are running we may want to
    // disable automated background tasks that could run concurrently and interfere with
    // each other
    let disable_background_tasks = match std::env::var("DOCBOX_DISABLE_BACKGROUND_TASKS") {
        Ok(value) => value.parse::<bool>()?,
        // Default max file size in bytes (100MB)
        Err(_) => false,
    };

    if disable_background_tasks {
        tracing::debug!("background tasks are disabled, skipping schedule");
    } else {
        tracing::debug!("scheduling background tasks");

        // Spawn background scheduled tasks
        tokio::spawn(perform_background_tasks(BackgroundTaskData {
            db_cache: db_cache.clone(),
            storage: storage_factory.clone(),
        }));
    }

    // Setup app layers and extension
    let mut app = app
        .layer(Extension(search_index_factory))
        .layer(Extension(storage_factory))
        .layer(Extension(db_cache.clone()))
        .layer(Extension(caching_website_meta_service))
        .layer(Extension(event_publisher_factory))
        .layer(Extension(processing))
        .layer(Extension(tenant_cache))
        .layer(Extension(ServerVersion(VERSION)))
        .layer(Extension(MaxFileSizeBytes(max_file_size_bytes)))
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(max_file_size_bytes as usize))
        .layer(TraceLayer::new_for_http());

    if let Some(api_key) = api_key {
        app = app.layer(ApiKeyLayer::new(api_key));
    } else {
        tracing::warn!(
            "DOCBOX_API_KEY not specified, its recommended you set one for security reasons"
        )
    }

    // Development mode CORS access for local browser testing
    #[cfg(debug_assertions)]
    let app = app.layer(tower_http::cors::CorsLayer::very_permissive());

    let handle = axum_server::Handle::default();

    // Handle graceful shutdown on CTRL+C
    tokio::spawn({
        let handle = handle.clone();
        async move {
            _ = tokio::signal::ctrl_c().await;
            handle.graceful_shutdown(None);

            db_cache.close_all().await;
        }
    });

    // Determine whether to use https
    let use_https = match std::env::var("DOCBOX_USE_HTTPS") {
        Ok(value) => value.parse::<bool>()?,
        // Default max file size in bytes (100MB)
        Err(_) => false,
    };

    // Determine the socket address to bind against
    let server_address = std::env::var("DOCBOX_SERVER_ADDRESS")
        .or(std::env::var("SERVER_ADDRESS"))
        .ok()
        .and_then(|value| value.parse::<SocketAddr>().ok())
        .unwrap_or(if use_https {
            DEFAULT_SERVER_ADDRESS_HTTPS
        } else {
            DEFAULT_SERVER_ADDRESS_HTTP
        });

    // Log the startup message
    debug!("server started on {server_address}");

    if use_https {
        // Determine whether to use https
        let certificate_path = match std::env::var("DOCBOX_HTTPS_CERTIFICATE_PATH") {
            Ok(value) => value,
            Err(_) => "docbox.cert.pem".to_string(),
        };

        let private_key_path = match std::env::var("DOCBOX_HTTPS_PRIVATE_KEY_PATH") {
            Ok(value) => value,
            Err(_) => "docbox.key.pem".to_string(),
        };

        if rustls::crypto::aws_lc_rs::default_provider()
            .install_default()
            .is_err()
        {
            tracing::error!("failed install default crypto provider");
            return Err(std::io::Error::other("failed to install default crypto provider").into());
        }

        let config = match RustlsConfig::from_pem_file(certificate_path, private_key_path).await {
            Ok(value) => value,
            Err(error) => {
                tracing::error!(?error, "failed to initialize https config");
                return Err(error.into());
            }
        };

        // Serve the app over HTTPS
        axum_server::bind_rustls(server_address, config)
            .handle(handle)
            .serve(app.into_make_service())
            .await?;
    } else {
        // Serve the app over HTTP
        axum_server::bind(server_address)
            .handle(handle)
            .serve(app.into_make_service())
            .await?;
    }

    Ok(())
}
