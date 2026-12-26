//! Data collectors: what the profiler keeps of a request.
//!
//! Upstream: none

pub mod ajax_data_collector;
pub mod config_data_collector;
#[expect(
    clippy::module_inception,
    reason = "DataCollector.php in the DataCollector directory"
)]
pub mod data_collector;
pub mod data_collector_interface;
pub mod dump_data_collector;
pub mod event_data_collector;
pub mod exception_data_collector;
pub mod late_data_collector_interface;
pub mod logger_data_collector;
pub mod memory_data_collector;
pub mod parameter_bag_object;
pub mod request_data_collector;
pub mod router_data_collector;
mod stopwatch_event_object;
pub mod time_data_collector;

pub use ajax_data_collector::AjaxDataCollector;
pub use config_data_collector::ConfigDataCollector;
pub use data_collector::DataCollector;
pub use data_collector_interface::DataCollectorInterface;
pub use dump_data_collector::DumpDataCollector;
pub use event_data_collector::EventDataCollector;
pub use exception_data_collector::ExceptionDataCollector;
pub use late_data_collector_interface::LateDataCollectorInterface;
pub use logger_data_collector::LoggerDataCollector;
pub use memory_data_collector::MemoryDataCollector;
pub use request_data_collector::RequestDataCollector;
pub use router_data_collector::RouterDataCollector;
pub use time_data_collector::TimeDataCollector;
