//! The Metadata namespace of symfony/workflow.
//!
//! Upstream: none

pub mod in_memory_metadata_store;
pub mod metadata_store_interface;

pub use in_memory_metadata_store::InMemoryMetadataStore;
pub use metadata_store_interface::{MetadataStoreInterface, MetadataSubject};
