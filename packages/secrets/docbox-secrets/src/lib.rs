//! # Secrets
//!
//! Secrets manager trait and core structures that secrets managers use

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use async_trait::async_trait;
use eyre::WrapErr;
use serde::de::DeserializeOwned;
use serde_json::{Error as JsonError, from_slice as json_from_slice, from_str as json_from_str};

/// Outcome from setting a secret
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetSecretOutcome {
    /// Fresh secret was created
    Created,
    /// Secret with the same name was updated
    Updated,
}

/// Secret stored in a secrets manager
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Secret {
    /// Secret stored as a [String]
    String(String),

    /// Secret stored as bytes
    Binary(Vec<u8>),
}

/// Core functionality that each secrets manager must implement
#[async_trait]
pub trait SecretsManager: Send + Sync + 'static {
    /// Get a secret by `name`
    ///
    /// When using the memory secret manager this may return a default value, other secret
    /// managers will only return the actual secret
    async fn get_secret(&self, name: &str) -> eyre::Result<Option<Secret>>;

    /// Check if a secret exists by `name`
    ///
    /// For the in-memory secret manager this will not return true unless the secret
    /// actually exists (Unlike [SecretManager::get_secret] which can return the default)
    async fn has_secret(&self, name: &str) -> eyre::Result<bool>;

    /// Set the value of `name` secret to `value`
    ///
    /// Will create a new secret if the secret does not already exist
    async fn set_secret(&self, name: &str, value: &str) -> eyre::Result<SetSecretOutcome>;

    /// Delete a secret by `name`
    async fn delete_secret(&self, name: &str, force: bool) -> eyre::Result<()>;

    /// Create a boxed clone of the manager
    fn boxed_clone(&self) -> Box<dyn SecretsManager>;
}

/// Helper to get a secret by `name` parsed as type [D] from JSON
#[tracing::instrument(skip(secrets))]
pub async fn parsed_secret<D: DeserializeOwned>(
    secrets: &dyn SecretsManager,
    name: &str,
) -> eyre::Result<Option<D>> {
    let secret = match secrets.get_secret(name).await? {
        Some(value) => value,
        None => return Ok(None),
    };

    let value: Result<D, JsonError> = match secret {
        Secret::String(value) => json_from_str(&value),
        Secret::Binary(value) => json_from_slice(value.as_ref()),
    };

    let value = value
        .inspect_err(|error| tracing::error!(?error, "failed to parse JSON secret"))
        .wrap_err("failed to parse secret")?;

    Ok(Some(value))
}
