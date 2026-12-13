//! Data collectors: what the profiler keeps of a request.
//!
//! Upstream: none

#[expect(
    clippy::module_inception,
    reason = "DataCollector.php in the DataCollector directory"
)]
pub mod data_collector;
pub mod data_collector_interface;
pub mod late_data_collector_interface;
pub mod router_data_collector;

pub use data_collector::DataCollector;
pub use data_collector_interface::DataCollectorInterface;
pub use late_data_collector_interface::LateDataCollectorInterface;
pub use router_data_collector::RouterDataCollector;
