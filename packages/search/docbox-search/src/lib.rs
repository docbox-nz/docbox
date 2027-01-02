#![forbid(unsafe_code)]
#![recursion_limit = "256"]

//! Search index abstraction with multiple supported backends

pub mod models;
pub mod search_index;
pub mod search_index_factory;

pub use search_index::{SearchIndex, apply_migration, apply_migrations};
pub use search_index_factory::SearchIndexFactory;
