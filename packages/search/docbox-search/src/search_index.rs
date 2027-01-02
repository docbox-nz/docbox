use std::ops::DerefMut;

use async_trait::async_trait;
use chrono::Utc;
use docbox_database::{
    DbTransaction,
    models::{
        document_box::{DocumentBoxScopeRaw, DocumentBoxScopeRawRef},
        file::FileId,
        folder::FolderId,
        tenant::Tenant,
        tenant_migration::{CreateTenantMigration, TenantMigration},
    },
};
use uuid::Uuid;

use crate::models::{
    FileSearchRequest, FileSearchResults, SearchIndexData, SearchRequest, SearchResults,
    UpdateSearchIndexData,
};

#[async_trait]
pub trait SearchIndex: Send + Sync + 'static {
    /// Creates a search index for the tenant
    async fn create_index(&self) -> eyre::Result<()>;

    /// Checks if the tenant search index exists
    async fn index_exists(&self) -> eyre::Result<bool>;

    /// Deletes the search index for the tenant
    async fn delete_index(&self) -> eyre::Result<()>;

    /// Searches the search index with the provided query
    async fn search_index(
        &self,
        scope: &[DocumentBoxScopeRaw],
        query: SearchRequest,
        folder_children: Option<Vec<FolderId>>,
    ) -> eyre::Result<SearchResults>;

    /// Searches the index for matches scoped to a specific file
    async fn search_index_file(
        &self,
        scope: &DocumentBoxScopeRaw,
        file_id: FileId,
        query: FileSearchRequest,
    ) -> eyre::Result<FileSearchResults>;

    /// Adds the provided data to the search index
    async fn add_data(&self, data: Vec<SearchIndexData>) -> eyre::Result<()>;

    /// Updates the provided data in the search index
    async fn update_data(&self, item_id: Uuid, data: UpdateSearchIndexData) -> eyre::Result<()>;

    /// Deletes the provided data from the search index by `id`
    async fn delete_data(&self, id: Uuid) -> eyre::Result<()>;

    /// Deletes all data contained within the specified `scope`
    async fn delete_by_scope(&self, scope: DocumentBoxScopeRawRef<'_>) -> eyre::Result<()>;

    /// Get all pending migrations based on the `applied_names` list of applied migrations
    async fn get_pending_migrations(&self, applied_names: Vec<String>)
    -> eyre::Result<Vec<String>>;

    /// Apply a specific migration for a `tenant` by `name`
    async fn internal_apply_migration(
        &self,
        tenant: &Tenant,
        root_t: &mut DbTransaction<'_>,
        t: &mut DbTransaction<'_>,
        name: &str,
    ) -> eyre::Result<()>;

    /// Internal function for end-to-end tests which refreshes the index
    /// and waits for it to complete
    async fn tests_refresh_and_wait(&self) -> eyre::Result<()> {
        Ok(())
    }

    /// Internal function to allow closing any active connections or pools
    ///
    /// Uses during deletion to ensure the search does not have an active
    /// connection before attempting deletion (on database search indexes)
    async fn close(&self) -> eyre::Result<()> {
        Ok(())
    }

    /// Create a boxed clone of the index
    fn boxed_clone(&self) -> Box<dyn SearchIndex>;
}

/// Apply a specific migration for a `tenant` by `name`
#[tracing::instrument(skip(index))]
pub async fn apply_migration(
    index: &dyn SearchIndex,
    tenant: &Tenant,
    root_t: &mut DbTransaction<'_>,
    tenant_t: &mut DbTransaction<'_>,
    name: &str,
) -> eyre::Result<()> {
    // Apply migration logic
    index
        .internal_apply_migration(tenant, root_t, tenant_t, name)
        .await?;

    // Store the applied migration
    TenantMigration::create(
        root_t.deref_mut(),
        CreateTenantMigration {
            tenant_id: tenant.id,
            env: tenant.env.clone(),
            name: name.to_string(),
            applied_at: Utc::now(),
        },
    )
    .await
    .inspect_err(|error| tracing::error!(?error, "failed to create tenant migration"))?;

    Ok(())
}

/// Apply all pending migrations for a `tenant`
///
/// When `target_migration_name` is specified only that target migration will
/// be run
#[tracing::instrument(skip_all, fields(?tenant, ?target_migration_name))]
pub async fn apply_migrations(
    index: &dyn SearchIndex,
    tenant: &Tenant,
    root_t: &mut DbTransaction<'_>,
    tenant_t: &mut DbTransaction<'_>,
    target_migration_name: Option<&str>,
) -> eyre::Result<()> {
    let applied_migrations =
        TenantMigration::find_by_tenant(root_t.deref_mut(), tenant.id, &tenant.env)
            .await
            .inspect_err(|error| tracing::error!(?error, "failed to query tenant migrations"))?;
    let pending_migrations = index
        .get_pending_migrations(
            applied_migrations
                .into_iter()
                .map(|value| value.name)
                .collect(),
        )
        .await?;

    for migration_name in pending_migrations {
        // If targeting a specific migration only apply the target one
        if target_migration_name
            .is_some_and(|target_migration_name| target_migration_name.ne(&migration_name))
        {
            continue;
        }

        // Apply the migration
        if let Err(error) = apply_migration(index, tenant, root_t, tenant_t, &migration_name).await
        {
            tracing::error!(%migration_name, ?error, "failed to apply migration");
            return Err(error);
        }
    }

    Ok(())
}
