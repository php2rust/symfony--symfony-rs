//! The parts of symfony/console that the Yaml and Dotenv commands use
//! (PLAN.md, M1-B). See README.md for the contract.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod application;
pub mod application_container;
pub mod argument_resolver;
pub mod attribute;
pub mod ci;
pub mod color;
pub mod command;
pub mod command_chain;
pub mod command_loader;
pub mod completion;
pub mod console_events;
pub mod cursor;
pub mod descriptor;
pub mod env;
pub mod event;
pub mod event_listener;
pub mod exception;
pub mod formatter;
pub mod helper;
pub mod input;
pub mod interaction;
pub mod logger;
pub mod output;
pub mod pcntl;
pub mod php;
pub mod question;
pub mod signal_registry;
pub mod single_command_application;
pub mod style;
pub mod terminal;
pub mod tester;
#[cfg(feature = "var-dumper")]
pub mod var_dumper;

pub use exception::{ConsoleError, Result};
