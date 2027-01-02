//! # Search Index Factory
//!
//! Factory trait for any factory that can produce [SearchIndex] types

use docbox_database::models::tenant::Tenant;

use crate::search_index::SearchIndex;

/// Core functionality that each search index factory must implement
pub trait SearchIndexFactory: Send + Sync + 'static {
    /// Create a new search index from the factory
    fn create_search_index(&self, tenant: &Tenant) -> Box<dyn SearchIndex>;

    /// Create a clone of the factory
    fn boxed_clone(&self) -> Box<dyn SearchIndexFactory>;
}
