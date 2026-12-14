//! The parts of symfony/console that profile a command: `CliRequest` and
//! `CommandDataCollector`. They extend http-foundation's `Request` and
//! http-kernel's `DataCollector`, and http-kernel depends on the console
//! crate, so they live here (a cargo cycle otherwise).
//!
//! Upstream: none

pub mod cli_request;
pub mod command_data_collector;

pub use cli_request::CliRequest;
pub use command_data_collector::CommandDataCollector;
