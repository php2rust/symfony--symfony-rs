//! The proxies of the data collector extension
//! (`Extension/DataCollector/Proxy`).
//!
//! Upstream: none

pub mod resolved_type_data_collector_proxy;
pub mod resolved_type_factory_data_collector_proxy;

pub use resolved_type_data_collector_proxy::ResolvedTypeDataCollectorProxy;
pub use resolved_type_factory_data_collector_proxy::ResolvedTypeFactoryDataCollectorProxy;
