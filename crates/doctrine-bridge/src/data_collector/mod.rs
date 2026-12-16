//! Port of the `DataCollector` namespace: the profiler collector of the
//! Doctrine queries.
//!
//! Upstream: none

pub mod doctrine_data_collector;
pub mod object_parameter;

pub use doctrine_data_collector::DoctrineDataCollector;
pub use object_parameter::ObjectParameter;
