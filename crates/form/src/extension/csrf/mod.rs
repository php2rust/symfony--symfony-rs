//! The CSRF extension (`Extension/Csrf`): a hidden CSRF token field in
//! root forms, checked on submit.
//!
//! Upstream: none

pub mod csrf_extension;
pub mod event_listener;
pub mod types;

pub use csrf_extension::{CsrfExtension, CsrfLoader, csrf_extension};
