//! The component's profiler collector
//! (`Symfony\Component\HttpClient\DataCollector`), behind the
//! `data-collector` feature.
//!
//! Upstream: none

pub mod http_client_data_collector;

pub use http_client_data_collector::{HttpClientDataCollector, TracedClient};
