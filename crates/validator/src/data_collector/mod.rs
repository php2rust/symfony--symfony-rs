//! DataCollector/: the profiler's view of the validator.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod services;
pub mod validator_data_collector;

pub use validator_data_collector::ValidatorDataCollector;
