//! The `MarkingStore` namespace of symfony/workflow.
//!
//! Upstream: none

pub mod marking_store_interface;
pub mod method_marking_store;

pub use marking_store_interface::MarkingStoreInterface;
pub use method_marking_store::MethodMarkingStore;
