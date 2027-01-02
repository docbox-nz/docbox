//! Search index abstraction with multiple supported backends
//!
//! ## Environment Variables
//!
//! * `DOCBOX_SEARCH_INDEX_FACTORY` - Which search index to use ("opensearch", "typesense", or "database")

use std::sync::Arc;

use aws_config::SdkConfig;
use docbox_database::DatabasePoolCache;
use docbox_search::SearchIndexFactory;
use docbox_search_database::{DatabaseSearchConfig, DatabaseSearchIndexFactory};
use docbox_search_opensearch::{OpenSearchConfig, OpenSearchIndexFactory};
use docbox_search_typesense::{TypesenseIndexFactory, TypesenseSearchConfig};
use docbox_secrets::SecretsManager;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum SearchIndexFactoryConfig {
    Typesense(TypesenseSearchConfig),
    OpenSearch(OpenSearchConfig),
    Database(DatabaseSearchConfig),
}

impl Default for SearchIndexFactoryConfig {
    fn default() -> Self {
        Self::Database(Default::default())
    }
}

impl SearchIndexFactoryConfig {
    pub fn from_env() -> eyre::Result<Self> {
        let variant = std::env::var("DOCBOX_SEARCH_INDEX_FACTORY")
            .unwrap_or_else(|_| "database".to_string())
            .to_lowercase();
        match variant.as_str() {
            "open_search" | "opensearch" => OpenSearchConfig::from_env().map(Self::OpenSearch),

            "typesense" => TypesenseSearchConfig::from_env().map(Self::Typesense),

            "database" => DatabaseSearchConfig::from_env().map(Self::Database),

            // Unknown type requested
            _ => eyre::bail!("unknown search index factory type requested"),
        }
    }
}

/// Create the [SecretsManager] from the provided `config`
///
/// The `aws_config` is required to provide aws specific settings when the AWS secret
/// manager is used
pub fn create_search_index_factory_from_config(
    aws_config: &SdkConfig,
    secrets: Box<dyn SecretsManager>,
    db: Arc<DatabasePoolCache>,
    config: SearchIndexFactoryConfig,
) -> eyre::Result<Box<dyn SearchIndexFactory>> {
    match config {
        SearchIndexFactoryConfig::Typesense(config) => {
            tracing::debug!("using typesense search index");
            let factory = TypesenseIndexFactory::from_config(secrets, config)?;
            Ok(Box::new(factory))
        }

        SearchIndexFactoryConfig::OpenSearch(config) => {
            tracing::debug!("using opensearch search index");
            let factory = OpenSearchIndexFactory::from_config(aws_config, config)?;
            Ok(Box::new(factory))
        }

        SearchIndexFactoryConfig::Database(config) => {
            tracing::debug!("using opensearch search index");
            let factory = DatabaseSearchIndexFactory::from_config(db, config)?;
            Ok(Box::new(factory))
        }
    }
}
