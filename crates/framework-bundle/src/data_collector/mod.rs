//! The data collector base of `FrameworkBundle`.
//!
//! Upstream: none

pub mod abstract_data_collector;
pub mod template_aware_data_collector_interface;

pub use abstract_data_collector::AbstractDataCollector;
pub use template_aware_data_collector_interface::TemplateAwareDataCollectorInterface;
