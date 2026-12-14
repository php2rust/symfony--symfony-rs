//! The data collector extension (`Extension/DataCollector`): what the
//! profiler shows of the forms of a request.
//!
//! Upstream: none

pub mod data_collector_extension;
pub mod event_listener;
pub mod form_data_collector;
pub mod form_data_collector_interface;
pub mod form_data_extractor;
pub mod form_data_extractor_interface;
pub mod proxy;
pub mod types;

pub use data_collector_extension::{DataCollectorExtension, data_collector_extension};
pub use form_data_collector::FormDataCollector;
pub use form_data_collector_interface::{FormDataCollectorInterface, FormDataCollectorRef};
pub use form_data_extractor::FormDataExtractor;
pub use form_data_extractor_interface::FormDataExtractorInterface;
