//! The profiler: profiles of requests, their storage, and what they keep
//! of the data collectors.
//!
//! Upstream: none

pub mod collector;
mod csv;
pub mod file_profiler_storage;
pub mod profile;
#[expect(
    clippy::module_inception,
    reason = "Profiler.php in the Profiler directory"
)]
pub mod profiler;
pub mod profiler_storage_interface;
pub mod services;

pub use collector::{Collector, ProfiledCollector};
pub use csv::{fputcsv, str_getcsv};
pub use file_profiler_storage::FileProfilerStorage;
pub use profile::{Profile, ProfileRef};
pub use profiler::Profiler;
pub use profiler_storage_interface::{Find, ProfilerStorageInterface};
