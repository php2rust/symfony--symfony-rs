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

pub mod app_variable;
pub mod extension;
mod php;
pub mod service;
pub mod undefined_callable_handler;

pub use app_variable::AppVariable;
pub use undefined_callable_handler::{Install, UndefinedCallableHandler};
