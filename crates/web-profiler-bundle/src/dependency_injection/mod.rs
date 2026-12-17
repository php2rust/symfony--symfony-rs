//! `DependencyInjection/`: the bundle's configuration tree and extension.
//!
//! Upstream: none

mod configuration;
pub mod web_profiler_extension;

pub use configuration::Configuration;
pub use web_profiler_extension::WebProfilerExtension;
