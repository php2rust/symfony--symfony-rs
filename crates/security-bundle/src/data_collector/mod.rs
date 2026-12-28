//! The bundle's data collector.
//!
//! Upstream: none

pub mod event_listener;
pub mod security_data_collector;

pub use security_data_collector::{LinkMatcher, SecurityDataCollector, TraceableAccessDecisions};
