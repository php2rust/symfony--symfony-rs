//! symfony/twig-bridge: what Symfony adds to Twig, grown one part at a
//! time. So far: [`AppVariable`], [`UndefinedCallableHandler`] and the
//! Twig extensions in [`extension`].
//!
//! The bridge runs on php2rust's Twig port (php2rust/twigphp--Twig-rs,
//! library `twig`); templates that use its filters and functions are
//! compiled with its extensions, so their generated code calls this crate
//! (`::symfony_twig_bridge::`).
//!
//! Upstream: none

#![forbid(unsafe_code)]

// The compiled form themes (`form::templates`) name this crate's
// functions `::symfony_twig_bridge::`, as other crates' templates do.
extern crate self as symfony_twig_bridge;

pub mod app_variable;
pub mod attribute;
#[cfg(feature = "console")]
pub mod command;
pub mod data_collector;
pub mod error_renderer;
pub mod event_listener;
pub mod extension;
pub mod form;
pub mod mime;
pub mod php;
mod php_strings;
pub mod service;
pub mod translation;
pub mod undefined_callable_handler;
#[cfg(feature = "validator")]
pub mod validator;

pub use app_variable::AppVariable;
pub use undefined_callable_handler::{Install, UndefinedCallableHandler};
