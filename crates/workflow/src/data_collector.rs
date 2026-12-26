//! The `DataCollector` namespace (feature `data-collector`):
//! [`WorkflowDataCollector`].
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod services;
pub mod workflow_data_collector;

pub use workflow_data_collector::WorkflowDataCollector;
