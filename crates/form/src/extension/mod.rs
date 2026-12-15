//! The form extensions.
//!
//! Upstream: none

pub mod core;
pub mod csrf;
#[cfg(feature = "data-collector")]
pub mod data_collector;
pub mod dependency_injection;
pub mod html_sanitizer;
pub mod http_foundation;
pub mod password_hasher;
pub mod validator;
