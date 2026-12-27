//! symfony/process's `ProcessBundle`: it registers the handler of the
//! messages that run a process.
//!
//! It is a crate of its own, not a feature of symfony-process as upstream
//! ships it: symfony-dependency-injection depends on symfony-config, which
//! depends on symfony-yaml, whose `lint:yaml` command depends on
//! symfony-console and so on symfony-process, and Cargo refuses that cycle
//! even through optional dependencies.
//!
//! Upstream: none

#![forbid(unsafe_code)]

mod process_bundle;
mod process_config;
pub mod services;

pub use process_bundle::{PROCESS_BUNDLE, ProcessBundle};
